//! When a request that just arrived pulses (V3-04, V3NF-03).
//!
//! Three pulses of 0.8 s, then still. No pulse at all when the system has
//! `gtk-enable-animations` off. Pure: the model keeps the arrival time and asks
//! here for the point of the pulse.

use std::time::SystemTime;

/// How many times the glow pulses.
pub const PULSES: u32 = 3;
/// Length of one pulse, in milliseconds.
pub const PULSE_MS: u32 = 800;
/// The whole pulse, in milliseconds (3 × 0.8 s).
pub const TOTAL_MS: u32 = PULSES * PULSE_MS;

/// Milliseconds since `arrived` while the request is still pulsing, `None` once
/// the third pulse is over or when `animations` is off. A clock that went back
/// counts as 0.
pub fn elapsed(arrived: SystemTime, now: SystemTime, animations: bool) -> Option<u32> {
    if !animations {
        return None;
    }
    let ms = now
        .duration_since(arrived)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    (ms < u128::from(TOTAL_MS)).then_some(ms as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_000) + Duration::from_millis(ms)
    }

    #[test]
    fn three_pulses_then_none() {
        assert_eq!(TOTAL_MS, 2400);
        assert_eq!(elapsed(at(0), at(0), true), Some(0));
        assert_eq!(elapsed(at(0), at(799), true), Some(799));
        assert_eq!(elapsed(at(0), at(1600), true), Some(1600));
        assert_eq!(elapsed(at(0), at(2399), true), Some(2399));
    }

    #[test]
    fn elapsed_is_none_after_the_third_pulse() {
        assert_eq!(elapsed(at(0), at(2400), true), None);
        assert_eq!(elapsed(at(0), at(60_000), true), None);
    }

    #[test]
    fn no_pulse_when_animations_are_off() {
        assert_eq!(elapsed(at(0), at(0), false), None);
        assert_eq!(elapsed(at(0), at(1000), false), None);
    }

    #[test]
    fn clock_going_back_counts_as_zero() {
        assert_eq!(elapsed(at(5000), at(1000), true), Some(0));
    }
}
