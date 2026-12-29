//! Foot pedal support: the devices, the config and the input events pedals send.

pub mod config;
pub mod device;
pub mod engine;
pub mod keys;
pub mod output;

/// Prints `message` with milliseconds since start when `FULLPEDAL_DEBUG` is set.
pub fn trace(message: std::fmt::Arguments<'_>) {
    use std::sync::OnceLock;
    use std::time::Instant;
    static START: OnceLock<Option<Instant>> = OnceLock::new();
    if let Some(start) =
        START.get_or_init(|| std::env::var_os("FULLPEDAL_DEBUG").map(|_| Instant::now()))
    {
        eprintln!(
            "fullpedal: {:>8.1} ms {message}",
            start.elapsed().as_secs_f64() * 1000.
        );
    }
}
