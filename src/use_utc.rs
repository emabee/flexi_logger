use jiff::{tz::TimeZone, Timestamp, ZonedDateTime};
use std::sync::{Mutex, OnceLock};

// The setting whether UTC is to be used is false by default;
// setting it to true is only possible by calling `use_utc()` before any call to `utc_demanded()`.
//
// Only test code can change the setting freely, see `reset_use_utc_in_tests()`.
fn setting_mut() -> &'static Mutex<Option<bool>> {
    static UTC_DEMANDED: OnceLock<Mutex<Option<bool>>> = OnceLock::new();
    UTC_DEMANDED.get_or_init(|| Mutex::new(None))
}

/// Enforce the use of UTC rather than local time.
///
/// By default, `flexi_logger` uses or tries to use local time.
/// By calling early in your program either `Logger::use_utc()` or directly this method,
/// you can override this to always use UTC.
///
/// # Panics
///
/// Panics if called too late, i.e., if [`DeferredNow::now`](crate::DeferredNow::now) was already called before on
/// any instance of `DeferredNow`.
pub fn use_utc() {
    let mut o_use_utc = setting_mut().lock().unwrap();
    match *o_use_utc {
        Some(false) => {
            panic!("timezone handling is already initialized not to enforce UTC");
        }
        Some(true) => {
            // UTC is already enforced, nothing to do
        }
        None => {
            // henceforth UTC is enforced
            *o_use_utc = Some(true);
        }
    }
}

pub fn utc_demanded() -> bool {
    let mut setting = setting_mut().lock().unwrap();
    if let Some(true) = *setting {
        true
    } else {
        if setting.is_none() {
            *setting = Some(false);
        }
        false
    }
}

// Timestamps in this crate should be obtained from this method.
pub fn now() -> ZonedDateTime {
    if utc_demanded() {
        Timestamp::now().to_zoned_datetime(TimeZone::UTC)
    } else {
        ZonedDateTime::now(/* OK this is the central place ot use it */)
    }
}

#[allow(clippy::needless_pass_by_value)]
pub fn to_demanded_timezone(zdt: ZonedDateTime) -> ZonedDateTime {
    if utc_demanded() {
        zdt.timestamp().to_zoned_datetime(TimeZone::UTC)
    } else {
        zdt.timestamp().to_zoned_datetime(TimeZone::system())
    }
}

#[cfg(test)]
pub(crate) fn reset_use_utc_in_tests(b: bool) {
    let mut setting = setting_mut().lock().unwrap();
    *setting = Some(b);
}
