//! Showing and closing notifications behind a trait, plus a fake for tests (design: notifier).

use crate::protocol::NotificationSpec;

pub mod dbus;
use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;
use tokio::sync::broadcast;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// `NotificationClosed` reasons of the freedesktop spec.
pub const CLOSED_EXPIRED: u32 = 1;
pub const CLOSED_BY_USER: u32 = 2;
pub const CLOSED_BY_CALL: u32 = 3;

/// What the notification server reports back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotifierEvent {
    Action {
        id: u32,
        key: String,
    },
    Closed {
        id: u32,
        reason: u32,
    },
    /// The notifications name on the bus changed owner (or vanished).
    OwnerChanged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyError(pub String);

impl std::fmt::Display for NotifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "notification failed: {}", self.0)
    }
}

impl std::error::Error for NotifyError {}

pub trait Notifier: Send + Sync {
    /// Shows `spec` and returns its id; with `replaces_id` the server reuses that id.
    fn show(&self, spec: NotificationSpec) -> BoxFuture<'_, Result<u32, NotifyError>>;
    fn close(&self, id: u32) -> BoxFuture<'_, ()>;
    fn subscribe(&self) -> broadcast::Receiver<NotifierEvent>;
}

#[derive(Default)]
struct FakeInner {
    next_id: u32,
    shown: Vec<(u32, NotificationSpec)>,
    closed: Vec<u32>,
    open: BTreeSet<u32>,
    fail: bool,
    delay: Duration,
}

/// In-memory notifier for tests: records what was shown and closed, and lets
/// the test click a button or close a notification as the user would.
pub struct FakeNotifier {
    inner: Mutex<FakeInner>,
    events: broadcast::Sender<NotifierEvent>,
}

impl Default for FakeNotifier {
    fn default() -> Self {
        FakeNotifier::new()
    }
}

impl FakeNotifier {
    pub fn new() -> FakeNotifier {
        FakeNotifier {
            inner: Mutex::new(FakeInner {
                next_id: 1,
                ..Default::default()
            }),
            events: broadcast::channel(64).0,
        }
    }

    /// Makes every later `show` fail.
    pub fn set_fail(&self, fail: bool) {
        self.inner.lock().unwrap().fail = fail;
    }

    /// Makes every later `show` wait `delay` before showing.
    pub fn set_delay(&self, delay: Duration) {
        self.inner.lock().unwrap().delay = delay;
    }

    /// Every `show` so far, in order, with the id it got.
    pub fn shown(&self) -> Vec<(u32, NotificationSpec)> {
        self.inner.lock().unwrap().shown.clone()
    }

    /// Ids passed to `close`, in order.
    pub fn closed(&self) -> Vec<u32> {
        self.inner.lock().unwrap().closed.clone()
    }

    /// Ids still on screen.
    pub fn open(&self) -> Vec<u32> {
        self.inner.lock().unwrap().open.iter().copied().collect()
    }

    /// The user clicks the button `key` of notification `id`.
    pub fn click(&self, id: u32, key: &str) {
        let _ = self.events.send(NotifierEvent::Action {
            id,
            key: key.to_string(),
        });
    }

    /// The user closes notification `id` without clicking a button.
    pub fn close_by_user(&self, id: u32) {
        self.inner.lock().unwrap().open.remove(&id);
        let _ = self.events.send(NotifierEvent::Closed {
            id,
            reason: CLOSED_BY_USER,
        });
    }

    /// The notification server's bus name changed owner.
    pub fn change_owner(&self) {
        let _ = self.events.send(NotifierEvent::OwnerChanged);
    }
}

impl Notifier for FakeNotifier {
    fn show(&self, spec: NotificationSpec) -> BoxFuture<'_, Result<u32, NotifyError>> {
        Box::pin(async move {
            let (fail, delay) = {
                let i = self.inner.lock().unwrap();
                (i.fail, i.delay)
            };
            if fail {
                return Err(NotifyError("fake failure".into()));
            }
            tokio::time::sleep(delay).await;
            let mut i = self.inner.lock().unwrap();
            let id = match spec.replaces_id {
                Some(r) if i.open.contains(&r) => r,
                _ => {
                    let id = i.next_id;
                    i.next_id += 1;
                    id
                }
            };
            i.open.insert(id);
            i.shown.push((id, spec));
            Ok(id)
        })
    }

    /// Like a real server, closing an open notification emits `Closed` with reason 3.
    fn close(&self, id: u32) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let was_open = {
                let mut i = self.inner.lock().unwrap();
                i.closed.push(id);
                i.open.remove(&id)
            };
            if was_open {
                let _ = self.events.send(NotifierEvent::Closed {
                    id,
                    reason: CLOSED_BY_CALL,
                });
            }
        })
    }

    fn subscribe(&self) -> broadcast::Receiver<NotifierEvent> {
        self.events.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::Urgency;
    use std::time::Instant;

    fn spec(title: &str, replaces_id: Option<u32>) -> NotificationSpec {
        NotificationSpec {
            title: title.into(),
            body: "b".into(),
            actions: vec![("approve".into(), "Aprovar".into())],
            urgency: Urgency::Critical,
            replaces_id,
        }
    }

    #[tokio::test]
    async fn fake_records_show_and_close() {
        let fake = FakeNotifier::new();
        let a = fake.show(spec("a", None)).await.unwrap();
        let b = fake.show(spec("b", None)).await.unwrap();
        assert_ne!(a, b);
        assert_eq!(
            fake.shown(),
            vec![(a, spec("a", None)), (b, spec("b", None))]
        );
        assert_eq!(fake.open(), vec![a, b]);

        // Replacing an open notification keeps its id.
        let a2 = fake.show(spec("a2", Some(a))).await.unwrap();
        assert_eq!(a2, a);
        assert_eq!(fake.open(), vec![a, b]);

        fake.close(a).await;
        assert_eq!(fake.closed(), vec![a]);
        assert_eq!(fake.open(), vec![b]);

        // Failure: no id, nothing recorded.
        fake.set_fail(true);
        assert!(fake.show(spec("c", None)).await.is_err());
        assert_eq!(fake.shown().len(), 3);
        fake.set_fail(false);

        // Delay: show returns only after the delay.
        fake.set_delay(Duration::from_millis(150));
        let t = Instant::now();
        fake.show(spec("d", None)).await.unwrap();
        assert!(t.elapsed() >= Duration::from_millis(150));
    }

    #[tokio::test]
    async fn fake_emits_action_and_closed_events() {
        let fake = FakeNotifier::new();
        let mut rx = fake.subscribe();
        let id = fake.show(spec("a", None)).await.unwrap();
        let other = fake.show(spec("b", None)).await.unwrap();

        fake.click(id, "deny");
        assert_eq!(
            rx.recv().await.unwrap(),
            NotifierEvent::Action {
                id,
                key: "deny".into()
            }
        );

        fake.close_by_user(id);
        assert_eq!(
            rx.recv().await.unwrap(),
            NotifierEvent::Closed {
                id,
                reason: CLOSED_BY_USER
            }
        );
        assert_eq!(fake.open(), vec![other]);
        // The user closing it is not a `close` call.
        assert!(fake.closed().is_empty());

        fake.close(other).await;
        assert_eq!(
            rx.recv().await.unwrap(),
            NotifierEvent::Closed {
                id: other,
                reason: CLOSED_BY_CALL
            }
        );
    }
}
