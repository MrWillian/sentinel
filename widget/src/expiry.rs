//! How long a finished session has been on screen while the widget was expanded
//! (AJU-03, AJU-04).
//!
//! Only the widget knows whether it is expanded, so the count lives here and
//! nothing is sent to the daemon (AD-043). A session is counted while it is in
//! `Terminou`; collapsing pauses the count, expanding resumes it, and a new
//! `state_since` starts over.
//!
//! `Instant` is `CLOCK_MONOTONIC` on Linux, so time the machine spent suspended
//! does not count (AJU-04 AC 10).

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a finished session stays visible while expanded.
pub const LIFETIME: Duration = Duration::from_secs(120);

/// The key a count belongs to: a new `state_since` is a new session state.
type Key = (String, String);

#[derive(Debug, Default)]
pub struct Expiry {
    /// Time already counted, per session state.
    counted: HashMap<Key, Duration>,
    /// When the current expanded stretch began, while expanded.
    open_since: Option<Instant>,
    /// Sessions already reported as expired, so the caller is told once and a
    /// later `advance` does not ask for the same redraw again.
    reported: Vec<Key>,
}

impl Expiry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Closes the open stretch, opens a new one when `expanded`, and reports
    /// whether a session crossed [`LIFETIME`] **since the previous call**.
    ///
    /// `finished` is every session currently in `Terminou`, as `(id, state_since)`.
    /// A session no longer in that list (it changed state, or the daemon forgot
    /// it) loses its count.
    pub fn advance(&mut self, now: Instant, expanded: bool, finished: &[(String, String)]) -> bool {
        self.close(now);
        let live: Vec<Key> = finished
            .iter()
            .map(|(id, since)| (id.clone(), since.clone()))
            .collect();
        self.counted.retain(|key, _| live.contains(key));
        self.reported.retain(|key| live.contains(key));
        // Every live session needs an entry, so the next `close` has somewhere
        // to add the stretch it is about to account for.
        for key in &live {
            self.counted.entry(key.clone()).or_default();
        }
        if expanded {
            self.open_since = Some(now);
        }
        let now_expired: Vec<Key> = live
            .into_iter()
            .filter(|key| self.elapsed(key, now) >= LIFETIME)
            .collect();
        let newly = now_expired.iter().any(|key| !self.reported.contains(key));
        self.reported = now_expired;
        newly
    }

    /// Whether this session state has already used up its time.
    pub fn is_expired(&self, id: &str, state_since: &str) -> bool {
        let key = (id.to_string(), state_since.to_string());
        self.counted.get(&key).copied().unwrap_or_default() >= LIFETIME
    }

    /// Time left until the nearest session **still counting** expires. `None`
    /// while collapsed, when nothing is counting, or when every session has
    /// already expired: an expired entry stays in the map so `is_expired` keeps
    /// hiding it, and it must not produce a deadline of zero, which would make
    /// the caller re-arm a timeout for a moment already past, forever.
    pub fn next_deadline(&self, now: Instant) -> Option<Duration> {
        self.open_since?;
        self.counted
            .values()
            .map(|counted| LIFETIME.saturating_sub(*counted + self.open_elapsed(now)))
            .filter(|left| !left.is_zero())
            .min()
    }

    fn close(&mut self, now: Instant) {
        if let Some(start) = self.open_since.take() {
            let stretch = now.saturating_duration_since(start);
            for counted in self.counted.values_mut() {
                *counted += stretch;
            }
        }
    }

    fn open_elapsed(&self, now: Instant) -> Duration {
        self.open_since
            .map(|start| now.saturating_duration_since(start))
            .unwrap_or_default()
    }

    fn elapsed(&self, key: &Key, now: Instant) -> Duration {
        self.counted.get(key).copied().unwrap_or_default() + self.open_elapsed(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: &str, since: &str) -> (String, String) {
        (id.to_string(), since.to_string())
    }

    #[test]
    fn expires_at_120_seconds_expanded() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00")];
        assert!(!expiry.advance(t0, true, &live));
        assert!(!expiry.is_expired("s1", "12:00"));
        assert!(!expiry.advance(t0 + Duration::from_secs(119), true, &live));
        assert!(!expiry.is_expired("s1", "12:00"), "119 s is not yet 120");
        assert!(
            expiry.advance(t0 + Duration::from_secs(120), true, &live),
            "the call that crosses 120 s reports it"
        );
        assert!(expiry.is_expired("s1", "12:00"));
        assert!(
            !expiry.advance(t0 + Duration::from_secs(121), true, &live),
            "and it is reported once, not on every later call"
        );
    }

    #[test]
    fn collapsed_time_does_not_count() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00")];
        expiry.advance(t0, true, &live);
        // Three minutes collapsed: nothing is counted.
        expiry.advance(t0 + Duration::from_secs(30), false, &live);
        assert!(!expiry.advance(t0 + Duration::from_secs(180), false, &live));
        assert!(
            !expiry.is_expired("s1", "12:00"),
            "collapsed does not count"
        );
        assert_eq!(expiry.next_deadline(t0 + Duration::from_secs(180)), None);
    }

    #[test]
    fn expanding_resumes_the_count() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00")];
        // 60 s expanded, then 10 min collapsed, then expanded again.
        expiry.advance(t0, true, &live);
        expiry.advance(t0 + Duration::from_secs(60), false, &live);
        let back = t0 + Duration::from_secs(660);
        assert!(!expiry.advance(back, true, &live));
        assert!(!expiry.is_expired("s1", "12:00"), "60 s counted so far");
        assert!(
            !expiry.advance(back + Duration::from_secs(59), true, &live),
            "119 s counted in total"
        );
        assert!(
            expiry.advance(back + Duration::from_secs(60), true, &live),
            "120 s counted in total"
        );
    }

    #[test]
    fn a_new_state_since_starts_over() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        expiry.advance(t0, true, &[session("s1", "12:00")]);
        assert!(expiry.advance(
            t0 + Duration::from_secs(120),
            true,
            &[session("s1", "12:00")]
        ));
        // The session ran again: new state_since, so a fresh count.
        assert!(!expiry.advance(
            t0 + Duration::from_secs(130),
            true,
            &[session("s1", "12:02")]
        ));
        assert!(!expiry.is_expired("s1", "12:02"));
        assert!(
            !expiry.is_expired("s1", "12:00"),
            "the old count is dropped, not kept"
        );
    }

    #[test]
    fn the_same_state_since_keeps_the_count() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00")];
        expiry.advance(t0, true, &live);
        expiry.advance(t0 + Duration::from_secs(80), true, &live);
        // A reconnect sends the same session again: the count continues.
        assert!(!expiry.advance(
            t0 + Duration::from_secs(100),
            true,
            &[session("s1", "12:00")]
        ));
        assert!(expiry.advance(
            t0 + Duration::from_secs(120),
            true,
            &[session("s1", "12:00")]
        ));
    }

    #[test]
    fn an_expired_session_is_not_a_deadline() {
        // An expired session stays in the map on purpose: `is_expired` keeps
        // hiding it. But it must not be a deadline any more, or the widget
        // re-arms a timeout for a moment that already passed, over and over.
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00")];
        expiry.advance(t0, true, &live);
        expiry.advance(t0 + Duration::from_secs(120), true, &live);
        assert!(expiry.is_expired("s1", "12:00"));
        assert_eq!(
            expiry.next_deadline(t0 + Duration::from_secs(121)),
            None,
            "nothing left to wait for"
        );

        // With a second, still-counting session, the deadline is that one.
        let with_new = vec![session("s1", "12:00"), session("s2", "12:05")];
        expiry.advance(t0 + Duration::from_secs(121), true, &with_new);
        let deadline = expiry.next_deadline(t0 + Duration::from_secs(121));
        assert!(
            deadline.is_some_and(|left| left > Duration::from_secs(1)),
            "the fresh session gives a real wait, not zero: {deadline:?}"
        );
    }

    #[test]
    fn next_deadline_is_the_nearest_and_none_when_collapsed() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        let live = vec![session("s1", "12:00"), session("s2", "12:01")];
        expiry.advance(t0, true, &live);
        assert_eq!(
            expiry.next_deadline(t0),
            Some(Duration::from_secs(120)),
            "both start together"
        );
        expiry.advance(t0 + Duration::from_secs(100), true, &live);
        assert_eq!(
            expiry.next_deadline(t0 + Duration::from_secs(100)),
            Some(Duration::from_secs(20))
        );
        expiry.advance(t0 + Duration::from_secs(101), false, &live);
        assert_eq!(expiry.next_deadline(t0 + Duration::from_secs(101)), None);
    }

    #[test]
    fn a_session_that_leaves_the_finished_list_loses_its_count() {
        let t0 = Instant::now();
        let mut expiry = Expiry::new();
        expiry.advance(t0, true, &[session("s1", "12:00")]);
        // A permission request moved it out of `Terminou`.
        expiry.advance(t0 + Duration::from_secs(60), true, &[]);
        assert!(!expiry.is_expired("s1", "12:00"));
        // And it does not come back expired if the state returns.
        assert!(!expiry.advance(
            t0 + Duration::from_secs(61),
            true,
            &[session("s1", "12:00")]
        ));
    }
}
