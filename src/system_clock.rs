//! Awake-only monotonic time; never substitutes a sleep-inclusive clock on failure.
use std::time::Duration;
pub fn awake_time() -> Result<Duration, String> {
    let mut ticks = 0;
    if unsafe {
        windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut ticks)
    } == 0
    {
        return Err(crate::platform::err("Read awake-time recovery clock"));
    }
    Ok(Duration::from_nanos(ticks.saturating_mul(100)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_awake_clock_is_available_and_nondecreasing() {
        let first = awake_time().unwrap();
        assert!(awake_time().unwrap() >= first);
    }
}
