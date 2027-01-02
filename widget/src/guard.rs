//! Delay for approval actions after a permission card appears or moves.
//!
//! The card can land under the pointer or change height while the owner is
//! clicking or pressing Enter. Approve and always-allow wait a short settle
//! period after the card appears or its rectangle changes; deny is never held
//! back. The guard works on the card's rectangle in the list's own coordinates,
//! so scrolling the list does not count as moving the card.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Time an approval waits after the card appears or changes rectangle.
pub const APPROVAL_DELAY: Duration = Duration::from_millis(500);

/// The card rectangle in logical pixels, relative to the list content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl CardRect {
    /// A settled card has a real allocation. GTK can hand out a provisional
    /// 4x4 at (-2, -2) before the first layout pass.
    pub fn is_settled(&self) -> bool {
        self.width > 4 && self.height > 4 && self.x >= 0 && self.y >= 0
    }
}

#[derive(Debug, Clone, Copy)]
struct Tracked {
    rect: Option<CardRect>,
    changed_at: Instant,
    version: u64,
}

/// Tracks the last rectangle and settle deadline of each request card.
#[derive(Debug, Default)]
pub struct RequestGuard {
    cards: HashMap<String, Tracked>,
    next_version: u64,
}

impl RequestGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the cards of a paint. A card that was not present before starts
    /// its settle window now; a card that stayed keeps its deadline until its
    /// rectangle is measured and compared in [`Self::observe`].
    pub fn begin_paint<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, now: Instant) {
        let present: HashSet<&str> = ids.into_iter().collect();
        self.cards.retain(|id, _| present.contains(id.as_str()));
        for id in present {
            if !self.cards.contains_key(id) {
                let version = self.fresh_version();
                self.cards.insert(
                    id.to_string(),
                    Tracked {
                        rect: None,
                        changed_at: now,
                        version,
                    },
                );
            }
        }
    }

    /// Records the current settled rectangle of a card. Provisional/degenerate
    /// rectangles are ignored. The settle window starts at the first real
    /// measurement and restarts when any part of the rectangle changes,
    /// including height when the whole command takes more lines.
    pub fn observe(&mut self, id: &str, rect: CardRect, now: Instant) {
        if !rect.is_settled() {
            return;
        }
        let previous = self.cards.get(id).map(|tracked| tracked.rect);
        let Some(previous) = previous else {
            let version = self.fresh_version();
            self.cards.insert(
                id.to_string(),
                Tracked {
                    rect: Some(rect),
                    changed_at: now,
                    version,
                },
            );
            return;
        };
        if previous == Some(rect) {
            return;
        }
        let version = self.fresh_version();
        if let Some(tracked) = self.cards.get_mut(id) {
            tracked.rect = Some(rect);
            // The 500 ms count starts at the first real measurement, when the
            // layout is settled; a later change restarts it.
            tracked.changed_at = now;
            tracked.version = version;
        }
    }

    fn fresh_version(&mut self) -> u64 {
        self.next_version = self.next_version.wrapping_add(1);
        self.next_version
    }

    /// Identifies the current rectangle generation of a card. A card that moved
    /// and returned to the same place still has a newer version.
    pub fn version(&self, id: &str) -> Option<u64> {
        self.cards.get(id).map(|tracked| tracked.version)
    }

    /// Restarts the wait of every measured card, used when the list moves on
    /// screen without any rectangle changing inside its content.
    pub fn restart(&mut self, now: Instant) {
        let ids: Vec<String> = self.cards.keys().cloned().collect();
        for id in ids {
            let version = self.fresh_version();
            if let Some(tracked) = self.cards.get_mut(&id) {
                tracked.changed_at = now;
                tracked.version = version;
            }
        }
    }

    /// Forgets every card, used while the widget shows only the pill and when a
    /// new snapshot replaces the list.
    pub fn clear(&mut self) {
        self.cards.clear();
    }

    /// Whether an approval on `id` has settled long enough to be accepted.
    /// A card not known to the guard is never approved.
    pub fn approval_allowed(&self, id: &str, now: Instant) -> bool {
        self.cards.get(id).is_some_and(|tracked| {
            tracked.rect.is_some()
                && now.saturating_duration_since(tracked.changed_at) >= APPROVAL_DELAY
        })
    }
}

/// Whether the X server's answer about held keys can be trusted: only in a
/// session that says it is X11 and has no Wayland display. Under XWayland the
/// server does not know about keys pressed in native Wayland windows, so it
/// answers "nothing held" while a key is down. Anything else counts as doubt.
pub fn may_query_keyboard(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    session_type == Some("x11") && wayland_display.is_none_or(str::is_empty)
}

/// What a press of an activation key is. Only [`Press::New`] may decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    New,
    /// First press of a key counted as down since the window gained focus,
    /// because the display could not tell whether it was.
    Presumed,
    /// The key is already down: auto-repeat, or a key the display reported as
    /// held when the window gained focus.
    Repeat,
}

/// Activation keys that are down, by hardware key code, and how long the
/// window has had focus. Auto-repeat sends more presses with no release
/// between them, so only the first one is new.
#[derive(Debug, Default)]
pub struct HeldKeys {
    down: HashSet<u32>,
    /// Keys counted as down without being known to be, not yet pressed here.
    presumed: HashSet<u32>,
    focused_at: Option<Instant>,
}

impl HeldKeys {
    /// Records a press and says what it is.
    pub fn press(&mut self, code: u32) -> Press {
        let presumed = self.presumed.remove(&code);
        let added = self.down.insert(code);
        if presumed {
            Press::Presumed
        } else if added {
            Press::New
        } else {
            Press::Repeat
        }
    }

    pub fn release(&mut self, code: u32) {
        self.down.remove(&code);
        self.presumed.remove(&code);
    }

    /// Starts over when the window gains focus: releases that happened
    /// elsewhere were never seen. `candidates` are the activation key codes and
    /// `down` those the display reports as physically down, `None` when it
    /// cannot tell, in which case all of them count as down until released.
    /// The keyboard wait also restarts; the cards' own wait is not touched.
    pub fn gain_focus(&mut self, candidates: &[u32], down: Option<Vec<u32>>, now: Instant) {
        self.presumed.clear();
        if down.is_none() {
            self.presumed.extend(candidates);
        }
        self.down = down.unwrap_or_default().into_iter().collect();
        self.focused_at = Some(now);
    }

    /// Whether the window has had focus long enough for a key to approve.
    pub fn settled(&self, now: Instant) -> bool {
        self.focused_at
            .is_none_or(|at| now.saturating_duration_since(at) >= APPROVAL_DELAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(y: i32, height: i32) -> CardRect {
        CardRect {
            x: 0,
            y,
            width: 300,
            height,
        }
    }

    #[test]
    fn a_new_card_waits_five_hundred_milliseconds() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        assert!(!guard.approval_allowed("r1", t0));
        assert!(!guard.approval_allowed("r1", t0 + Duration::from_millis(499)));
        assert!(guard.approval_allowed("r1", t0 + Duration::from_millis(500)));
    }

    #[test]
    fn moving_a_card_restarts_the_wait() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        let moved = t0 + Duration::from_millis(400);
        guard.observe("r1", rect(30, 100), moved);
        assert!(!guard.approval_allowed("r1", moved + Duration::from_millis(499)));
        assert!(guard.approval_allowed("r1", moved + Duration::from_millis(500)));
    }

    #[test]
    fn a_height_change_restarts_the_wait() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        let taller = t0 + Duration::from_millis(400);
        guard.observe("r1", rect(0, 240), taller);
        assert!(!guard.approval_allowed("r1", taller + Duration::from_millis(499)));
        assert!(guard.approval_allowed("r1", taller + Duration::from_millis(500)));
    }

    #[test]
    fn redrawing_the_same_rectangle_keeps_the_deadline() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        guard.begin_paint(["r1"], t0 + Duration::from_millis(300));
        guard.observe("r1", rect(0, 100), t0 + Duration::from_millis(300));
        assert!(guard.approval_allowed("r1", t0 + Duration::from_millis(500)));
    }

    #[test]
    fn a_provisional_rectangle_is_ignored_until_the_card_settles() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        let initial_version = guard.version("r1");
        guard.observe(
            "r1",
            CardRect {
                x: -2,
                y: -2,
                width: 4,
                height: 4,
            },
            t0 + Duration::from_millis(10),
        );
        assert_eq!(guard.version("r1"), initial_version);
        guard.observe("r1", rect(20, 180), t0 + Duration::from_millis(400));
        assert_ne!(guard.version("r1"), initial_version);
        assert!(!guard.approval_allowed("r1", t0 + Duration::from_millis(899)));
        assert!(guard.approval_allowed("r1", t0 + Duration::from_millis(900)));
    }

    #[test]
    fn a_card_that_moves_and_returns_still_changes_version() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        let original = guard.version("r1").expect("tracked card");
        guard.observe("r1", rect(40, 100), t0 + Duration::from_millis(100));
        guard.observe("r1", rect(0, 100), t0 + Duration::from_millis(200));
        assert_ne!(guard.version("r1"), Some(original));
        assert!(guard.approval_allowed("r1", t0 + Duration::from_millis(200) + APPROVAL_DELAY));
    }

    #[test]
    fn restarting_makes_every_card_wait_again() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        let version = guard.version("r1");
        let later = t0 + Duration::from_secs(2);
        guard.restart(later);
        assert_ne!(guard.version("r1"), version);
        assert!(!guard.approval_allowed("r1", later + Duration::from_millis(499)));
        assert!(guard.approval_allowed("r1", later + APPROVAL_DELAY));
    }

    #[test]
    fn a_key_is_new_only_until_it_is_released() {
        let mut held = HeldKeys::default();
        assert_eq!(held.press(36), Press::New);
        assert_eq!(held.press(36), Press::Repeat);
        assert_eq!(held.press(65), Press::New);
        held.release(36);
        assert_eq!(held.press(36), Press::New);
    }

    #[test]
    fn a_key_down_when_the_window_gains_focus_is_not_new_until_released() {
        let t0 = Instant::now();
        let mut held = HeldKeys::default();
        held.press(65);
        held.gain_focus(&[36, 65, 104], Some(vec![36]), t0);
        assert_eq!(held.press(36), Press::Repeat);
        assert_eq!(held.press(65), Press::New);
        held.release(36);
        assert_eq!(held.press(36), Press::New);
    }

    #[test]
    fn without_the_display_answer_every_activation_key_counts_as_down() {
        let mut held = HeldKeys::default();
        held.gain_focus(&[36, 65, 104], None, Instant::now());
        for code in [36, 65, 104] {
            assert_eq!(held.press(code), Press::Presumed);
            assert_eq!(held.press(code), Press::Repeat);
            held.release(code);
            assert_eq!(held.press(code), Press::New);
        }
    }

    #[test]
    fn a_presumed_key_released_before_any_press_is_new() {
        let mut held = HeldKeys::default();
        held.gain_focus(&[36, 65], None, Instant::now());
        held.release(36);
        assert_eq!(held.press(36), Press::New);
        assert_eq!(held.press(65), Press::Presumed);
    }

    #[test]
    fn a_new_focus_gain_replaces_what_was_presumed() {
        let t0 = Instant::now();
        let mut held = HeldKeys::default();
        held.gain_focus(&[36, 65], None, t0);
        held.gain_focus(&[36, 65], Some(vec![65]), t0);
        assert_eq!(held.press(36), Press::New);
        assert_eq!(held.press(65), Press::Repeat);
        held.release(65);
        held.press(36);
        held.gain_focus(&[36], None, t0);
        assert_eq!(held.press(36), Press::Presumed);
    }

    #[test]
    fn the_keyboard_is_queried_only_in_a_plain_x11_session() {
        let sessions = [
            None,
            Some(""),
            Some("x11"),
            Some("wayland"),
            Some("tty"),
            Some("X11"),
        ];
        let displays = [None, Some(""), Some("wayland-0")];
        for session in sessions {
            for display in displays {
                let expected = session == Some("x11") && display != Some("wayland-0");
                assert_eq!(
                    may_query_keyboard(session, display),
                    expected,
                    "XDG_SESSION_TYPE={session:?} WAYLAND_DISPLAY={display:?}"
                );
            }
        }
    }

    #[test]
    fn gaining_focus_restarts_the_keyboard_wait_and_not_the_card_wait() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        let later = t0 + Duration::from_secs(2);
        let mut held = HeldKeys::default();
        held.gain_focus(&[36], Some(Vec::new()), later);
        assert!(!held.settled(later + Duration::from_millis(499)));
        assert!(held.settled(later + APPROVAL_DELAY));
        assert!(guard.approval_allowed("r1", later));
    }

    #[test]
    fn an_unknown_or_forgotten_card_is_not_approved() {
        let t0 = Instant::now();
        let mut guard = RequestGuard::new();
        assert!(!guard.approval_allowed("r1", t0 + Duration::from_secs(1)));
        guard.begin_paint(["r1"], t0);
        guard.observe("r1", rect(0, 100), t0);
        assert!(guard.approval_allowed("r1", t0 + Duration::from_secs(1)));
        guard.begin_paint(["r2"], t0 + Duration::from_secs(1));
        assert!(!guard.approval_allowed("r1", t0 + Duration::from_secs(2)));
        guard.clear();
        assert!(!guard.approval_allowed("r2", t0 + Duration::from_secs(2)));
    }
}
