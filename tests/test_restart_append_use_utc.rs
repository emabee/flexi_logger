use flexi_logger::{
    test_utils,
    writers::{FileLogWriter, LogWriter},
    Cleanup, Criterion, DeferredNow, FileSpec, Naming,
};

#[test]
fn test_restart_append_use_utc() {
    // the infix is only misread when local time differs from UTC
    std::env::set_var("TZ", "JST-9");
    let directory = test_utils::dir();

    for (idx, (naming, use_utc)) in [
        (Naming::TimestampsDirect, true),
        (Naming::TimestampsDirect, false),
        (
            Naming::TimestampsCustomFormat {
                current_infix: None,
                format: "r%Y-%m-%d_%H-%M-%S",
            },
            true,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let directory = directory.join(idx.to_string());
        for run in 0..2 {
            let mut flwb = FileLogWriter::builder(
                FileSpec::default()
                    .directory(&directory)
                    .suppress_timestamp(),
            )
            .rotate(Criterion::Size(u64::MAX), naming, Cleanup::Never)
            .append();
            if use_utc {
                flwb = flwb.use_utc();
            }
            let flw = flwb.try_build().unwrap();
            flw.write(
                &mut DeferredNow::new(),
                &log::Record::builder()
                    .args(format_args!("run {run}"))
                    .build(),
            )
            .unwrap();
            flw.shutdown();
        }

        let files: Vec<_> = std::fs::read_dir(&directory)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(
            files.len(),
            1,
            "{naming:?}, use_utc={use_utc}: restart did not append: {files:?}"
        );
    }
}
