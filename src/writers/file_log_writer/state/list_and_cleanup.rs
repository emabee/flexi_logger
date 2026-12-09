use super::{filter_files, InfixFilter};
#[cfg(feature = "affinity")]
use crate::threads::bind_to_core;
use crate::{Cleanup, FileSpec, LogfileSelector};
#[cfg(feature = "compress")]
use std::fs::File;
use std::{
    path::PathBuf,
    thread::{Builder as ThreadBuilder, JoinHandle},
};

pub(super) fn list_of_log_and_compressed_files(
    file_spec: &FileSpec,
    infix_filter: &InfixFilter,
) -> Vec<PathBuf> {
    existing_log_files(
        file_spec,
        true,
        infix_filter,
        &LogfileSelector::default().with_compressed_files(),
    )
}

pub(super) fn existing_log_files(
    file_spec: &FileSpec,
    use_rotation: bool,
    infix_filter: &InfixFilter,
    selector: &LogfileSelector,
) -> Vec<PathBuf> {
    let mut result = Vec::new();
    let related_files = file_spec.read_dir_related_files();
    if use_rotation {
        if selector.with_plain_files {
            result.append(&mut filter_files(
                &related_files,
                &file_spec.fixed_name_part(),
                infix_filter,
                file_spec.get_suffix().as_deref(),
            ));
        }
        if selector.with_compressed_files {
            result.append(&mut filter_files(
                &related_files,
                &file_spec.fixed_name_part(),
                infix_filter,
                Some("gz"),
            ));
        }
        if selector.with_r_current {
            result.append(&mut filter_files(
                &related_files,
                &file_spec.fixed_name_part(),
                &InfixFilter::Equals(super::CURRENT_INFIX.to_string()),
                file_spec.get_suffix().as_deref(),
            ));
        }
        if let Some(ref custom_current) = selector.with_configured_current {
            result.append(&mut filter_files(
                &related_files,
                &file_spec.fixed_name_part(),
                &InfixFilter::Equals(custom_current.clone()),
                file_spec.get_suffix().as_deref(),
            ));
        }
    } else {
        result.push(file_spec.as_pathbuf(None));
    }
    result
}

pub(super) fn remove_or_compress_too_old_logfiles(
    o_cleanup_thread_handle: Option<&CleanupThreadHandle>,
    cleanup_config: &Cleanup,
    file_spec: &FileSpec,
    infix_filter: &InfixFilter,
    writes_direct: bool,
) -> Result<(), std::io::Error> {
    o_cleanup_thread_handle.as_ref().map_or_else(
        || {
            remove_or_compress_too_old_logfiles_impl(
                cleanup_config,
                file_spec,
                infix_filter,
                writes_direct,
            )
        },
        |cleanup_thread_handle| {
            cleanup_thread_handle
                .sender
                .send(MessageToCleanupThread::Act)
                .ok();
            Ok(())
        },
    )
}

pub(crate) fn remove_or_compress_too_old_logfiles_impl(
    cleanup_config: &Cleanup,
    file_spec: &FileSpec,
    infix_filter: &InfixFilter,
    writes_direct: bool,
) -> Result<(), std::io::Error> {
    let (mut log_limit, day_limit, compress_limit): (usize, usize, usize) = match *cleanup_config {
        Cleanup::Never => {
            return Ok(());
        }
        Cleanup::KeepLogFiles(log_limit) => (log_limit, 0, 0),

        Cleanup::KeepForDays(day_limit) => (usize::MAX, day_limit, 0),

        #[cfg(feature = "compress")]
        Cleanup::KeepCompressedFiles(compress_limit) => (0, 0, compress_limit),
        #[cfg(feature = "compress")]
        Cleanup::KeepLogAndCompressedFiles(log_limit, compress_limit) => {
            (log_limit, 0, compress_limit)
        }
    };

    // we must not clean up the current output file
    if writes_direct && log_limit == 0 {
        log_limit = 1;
    }

    for (index, file) in list_of_log_and_compressed_files(file_spec, infix_filter)
        .into_iter()
        .enumerate()
    {
        if index >= log_limit + compress_limit {
            // delete (log or log.gz)
            std::fs::remove_file(file)?;
        } else if index >= log_limit {
            #[cfg(feature = "compress")]
            {
                // compress, if not yet compressed
                if let Some(extension) = file.extension() {
                    if extension != "gz" {
                        let mut compressed_file = file.clone();
                        match compressed_file.extension() {
                            Some(oss) => {
                                let mut oss_gz = oss.to_os_string();
                                oss_gz.push(".gz");
                                compressed_file.set_extension(oss_gz.as_os_str());
                            }
                            None => {
                                compressed_file.set_extension("gz");
                            }
                        }

                        let mut gz_encoder = flate2::write::GzEncoder::new(
                            File::create(compressed_file)?,
                            flate2::Compression::fast(),
                        );
                        let mut old_file = File::open(file.clone())?;
                        std::io::copy(&mut old_file, &mut gz_encoder)?;
                        gz_encoder.finish()?;
                        std::fs::remove_file(&file)?;
                    }
                }
            }
        } else if day_limit > 0 {
            // Remove files older than the configured day limit
            let mod_limit = std::time::SystemTime::now()
                .checked_sub(std::time::Duration::from_secs(
                    u64::try_from(day_limit)
                        .ok()
                        .and_then(|days| days.checked_mul(24 * 3600))
                        .unwrap_or(u64::MAX),
                ))
                .unwrap_or(std::time::UNIX_EPOCH);

            if std::fs::metadata(&file)?.modified()? < mod_limit {
                std::fs::remove_file(&file)?;
            }
        }
    }

    Ok(())
}

const CLEANER: &str = "flexi_logger-file-cleanup";

#[derive(Debug)]
pub(super) struct CleanupThreadHandle {
    sender: std::sync::mpsc::Sender<MessageToCleanupThread>,
    join_handle: JoinHandle<()>,
}

enum MessageToCleanupThread {
    Act,
    Die,
}
impl CleanupThreadHandle {
    pub(super) fn shutdown(self) {
        self.sender.send(MessageToCleanupThread::Die).ok();
        self.join_handle.join().ok();
    }
}

pub(super) fn start_cleanup_thread(
    cleanup: Cleanup,
    file_spec: FileSpec,
    infix_filter: &InfixFilter,
    writes_direct: bool,
    #[cfg(feature = "affinity")] o_core_id: Option<usize>,
) -> Result<CleanupThreadHandle, std::io::Error> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let builder = ThreadBuilder::new().name(CLEANER.to_string());
    #[cfg(not(feature = "dont_minimize_extra_stacks"))]
    let builder = builder.stack_size(512 * 1024);
    let infix_filter_cp = infix_filter.clone();
    Ok(CleanupThreadHandle {
        sender,
        join_handle: builder.spawn(move || {
            #[cfg(feature = "affinity")]
            bind_to_core(o_core_id);
            while let Ok(MessageToCleanupThread::Act) = receiver.recv() {
                remove_or_compress_too_old_logfiles_impl(
                    &cleanup,
                    &file_spec,
                    &infix_filter_cp,
                    writes_direct,
                )
                .ok();
            }
        })?,
    })
}
