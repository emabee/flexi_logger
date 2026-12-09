use super::InfixFilter;
use std::path::PathBuf;

pub(crate) fn filter_files(
    files: &[PathBuf],
    fixed_name_part: &str,
    infix_filter: &InfixFilter,
    o_suffix: Option<&str>,
) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| {
            // if suffix is specified, it must match
            if let Some(suffix) = o_suffix {
                path.extension().is_some_and(|ext| {
                    let s = ext.to_string_lossy();
                    s == suffix
                })
            } else {
                true
            }
        })
        .filter(|path| {
            // infix filter must pass
            let stem = path.file_stem().unwrap(/* CANNOT FAIL*/).to_string_lossy();
            let infix_start = if fixed_name_part.is_empty() {
                0
            } else {
                fixed_name_part.len() + 1 // underscore at the end
            };
            if stem.len() <= infix_start {
                return false;
            }
            let maybe_infix = &stem[infix_start..];
            let end = maybe_infix.find('.').unwrap_or(maybe_infix.len());
            infix_filter.accepts(&maybe_infix[..end])
        })
        .map(PathBuf::clone)
        .collect::<Vec<PathBuf>>()
}

#[cfg(test)]
mod test {
    use crate::writers::file_log_writer::{filter_files, state::InfixTimestampFormat, InfixFilter};

    #[test]
    fn test_filter_files() {
        let files = [
            "hallo_r123.suff".into(),
            "hallo_r456.suff".into(),
            "hallo_r2026-12-06_12-13-14.suff".into(),
            "hallo_r2026-12-06_12-13-15.suff".into(),
            "hallo_r2026-12-06_12-13-16.suff".into(),
            "hallo_r2026-12-02.suff".into(),
            "hallo_r2026-12-03.suff".into(),
            "hallo_r2026-12-04.suff".into(),
            "hallo_r2026-12-05.suff".into(),
        ];

        assert_eq!(
            filter_files(
                &files,
                "hallo",
                &InfixFilter::Timestamps(InfixTimestampFormat::Std),
                Some("suff")
            )
            .len(),
            3
        );

        assert_eq!(
            filter_files(
                &files,
                "hallo",
                &InfixFilter::Timestamps(InfixTimestampFormat::Custom("r%Y-%m-%d".to_string())),
                Some("suff")
            )
            .len(),
            4
        );

        assert_eq!(
            filter_files(&files, "hallo", &InfixFilter::Numbers, Some("suff")).len(),
            2
        );

        assert_eq!(
            filter_files(
                &files,
                "hallo",
                &InfixFilter::StartsWith("r20".to_string()),
                Some("suff")
            )
            .len(),
            7
        );

        assert_eq!(
            filter_files(
                &files,
                "hallo",
                &InfixFilter::Equals("r2026-12-06_12-13-16".to_string()),
                Some("suff")
            )
            .len(),
            1
        );

        assert_eq!(
            filter_files(&files, "hallo", &InfixFilter::None, Some("suff")).len(),
            0
        );
    }
}
