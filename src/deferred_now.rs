use crate::use_utc::now;
use jiff::{fmt::strtime::Display, ZonedDateTime};

const FMT_RFC3339: &str = "%Y-%m-%dT%H:%M:%S%.3f%:z";

/// Deferred timestamp creation.
///
/// Is used to ensure that a log record that is sent to multiple outputs
/// (in maybe different formats) always uses the same timestamp.
#[derive(Debug, Default)]
pub struct DeferredNow(Option<ZonedDateTime>);
impl<'a> DeferredNow {
    /// Constructs a new instance, but does not generate the timestamp.
    #[must_use]
    pub fn new() -> Self {
        Self(None)
    }

    /// Retrieve the timestamp.
    ///
    /// Note that the result will use timezone UTC
    /// if and only if `Logger::use_utc()` (or `use_utc()` directly)
    /// was called at least once beforehand.
    /// Otherwise the system's timezone is used.
    ///
    /// Requires mutability because the first caller will generate the timestamp.
    pub fn now(&'a mut self) -> &'a ZonedDateTime {
        self.0.get_or_insert_with(now)
    }

    /// Retrieve the UTC timestamp.
    ///
    /// Requires mutability because the first caller will generate the timestamp.
    #[deprecated(
        note = "method will be removed with an upcoming version",
        since = "0.32.1"
    )]
    pub fn now_utc_owned(&mut self) -> ZonedDateTime {
        self.now().with_time_zone(jiff::tz::TimeZone::UTC)
    }

    /// Produces a preformatted object suitable for printing.
    pub fn format<'b>(&mut self, fmt: &'b str) -> Display<'b> {
        self.now().strftime(fmt)
    }

    /// Prints itself in a format compliant with RFC 3339.
    ///
    /// Example: 2021-04-29T13:14:15.678+01:00
    ///
    /// We do not use the Z variant of RFC 3339, because it is often misinterpreted.
    pub fn format_rfc3339(&mut self) -> String {
        self.format(FMT_RFC3339).to_string()
    }

    // format_rfc3164: Mmm dd hh:mm:ss, where
    // mmm = one of "Jan, Feb, Mar, Apr, May, Jun, Jul, Aug, Sep, Oct, Nov, Dec",
    // dd = "xy" where x = " " or "1" or "2" or "3"
    // hh = "00" ... "23"
    // mm, ss= "00" ... "59"
    #[cfg(feature = "syslog_writer")]
    pub(crate) fn format_rfc3164(&mut self) -> String {
        let zdt = self.now();

        format!(
            "{mmm} {dd:>2} {hh:02}:{mm:02}:{ss:02}",
            mmm = match zdt.month() {
                1 => "Jan",
                2 => "Feb",
                3 => "Mar",
                4 => "Apr",
                5 => "May",
                6 => "Jun",
                7 => "Jul",
                8 => "Aug",
                9 => "Sep",
                10 => "Oct",
                11 => "Nov",
                12 => "Dec",
                _ => unreachable!(),
            },
            dd = zdt.day(),
            hh = zdt.hour(),
            mm = zdt.minute(),
            ss = zdt.second()
        )
    }

    #[cfg(test)]
    #[must_use]
    fn new_from_zoned_date_time(zdt: ZonedDateTime) -> Self {
        Self(Some(zdt))
    }

    /// Enforce the use of UTC rather than local time.
    ///
    /// Just calls `flexi_logger::use_utc`.
    ///
    /// # Panics
    ///
    /// Panics if called too late, i.e., if [`DeferredNow::now`](crate::DeferredNow::now) was already called before on
    /// any instance of `DeferredNow`.
    #[deprecated(note = "Call flexi_logger::use_utc() directly", since = "0.32.1")]
    pub fn force_utc() {
        crate::use_utc();
    }
}

#[cfg(test)]
mod test {
    use super::{DeferredNow, FMT_RFC3339};
    use crate::use_utc::reset_use_utc_in_tests;
    use jiff::{civil, tz, ZonedDateTime};

    #[test]
    fn test_timestamp_taken_only_once() {
        let mut deferred_now = super::DeferredNow::new();
        let once = deferred_now.now().clone();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let again = deferred_now.now().clone();
        assert_eq!(once, again);
        println!("Now: {}", deferred_now.format("%Y-%m-%d %H:%M:%S%.6f %:z"));
        println!("Now: {}", once.strftime("%Y-%m-%d %H:%M:%S%.6f %:z"));
        println!("Now: {}", again.strftime("%Y-%m-%d %H:%M:%S%.6f %:z"));
    }

    fn utc_and_offset_datetimes() -> (ZonedDateTime, ZonedDateTime) {
        let dt = civil::date(2021, 4, 29).at(13, 14, 15, 678_000_000);
        (
            dt.to_zoned_datetime(tz::TimeZone::UTC).unwrap(),
            dt.to_zoned_datetime(tz::offset(1).to_time_zone()).unwrap(),
        )
    }

    fn get_deferred_nows() -> (DeferredNow, DeferredNow) {
        let (ts_utc, ts_plus1) = utc_and_offset_datetimes();
        (
            DeferredNow::new_from_zoned_date_time(ts_utc),
            DeferredNow::new_from_zoned_date_time(ts_plus1),
        )
    }

    #[test]
    fn test_rfc3339() {
        let (zdt_utc, zdt_plus1) = utc_and_offset_datetimes();

        assert_eq!(
            zdt_utc.strftime(FMT_RFC3339).to_string(),
            "2021-04-29T13:14:15.678+00:00",
        );
        assert_eq!(
            zdt_plus1.strftime(FMT_RFC3339).to_string(),
            "2021-04-29T13:14:15.678+01:00",
        );
    }

    #[test]
    fn test_formats() {
        #[cfg(feature = "syslog_writer")]
        {
            log::info!("test rfc3164");
            reset_use_utc_in_tests(true);
            let (mut dn1, mut dn2) = get_deferred_nows();
            assert_eq!("Apr 29 13:14:15", &dn1.format_rfc3164());
            assert_eq!("Apr 29 13:14:15", &dn2.format_rfc3164());
        }

        log::info!("test rfc3339");
        {
            // with local timestamps, offsets ≠ 0 are printed (except in Greenwich time zone):
            reset_use_utc_in_tests(false);
            let (mut dn1, mut dn2) = get_deferred_nows();
            log::info!("2021-04-29T15:14:15.678+02:00, {}", dn1.format_rfc3339());
            log::info!("2021-04-29T14:14:15.678+02:00, {}", dn2.format_rfc3339());

            // with utc, the timestamps are normalized to offset 0
            reset_use_utc_in_tests(true);
            let (mut dn1, mut dn2) = get_deferred_nows();
            assert_eq!("2021-04-29T13:14:15.678+00:00", dn1.format_rfc3339());
            assert_eq!("2021-04-29T13:14:15.678+01:00", dn2.format_rfc3339());
        }
    }
}
