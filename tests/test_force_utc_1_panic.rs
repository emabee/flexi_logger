use flexi_logger::{use_utc, Logger};
use log::*;

#[test]
#[should_panic(expected = "timezone handling is already initialized not to enforce UTC")]
fn test_force_utc_1_panic() {
    let _ = Logger::try_with_str("info")
        .unwrap()
        .format_for_stderr(flexi_logger::detailed_format)
        .start()
        .unwrap_or_else(|e| panic!("Logger initialization failed with {e}"));
    info!("MUST BE REACHED");
    use_utc();
    panic!("MUST NOT BE REACHED");
}
