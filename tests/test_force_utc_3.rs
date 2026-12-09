use flexi_logger::{use_utc, Logger};
use log::*;

#[test]
fn test_force_utc_3() {
    use_utc();
    let _ = Logger::try_with_str("info")
        .unwrap()
        .start()
        .unwrap_or_else(|e| panic!("Logger initialization failed with {e}"));
    use_utc();
    info!("must be printed");
}
