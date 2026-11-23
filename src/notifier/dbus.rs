//! freedesktop notifications over the session D-Bus (zbus, pure Rust).

use super::{BoxFuture, Notifier, NotifierEvent, NotifyError};
use crate::protocol::{NotificationSpec, Urgency};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;
use zbus::zvariant::Value;
use zbus::{Connection, MatchRule, MessageStream};

const DEST: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const IFACE: &str = "org.freedesktop.Notifications";
const APP_NAME: &str = "Sentinel";

pub struct DbusNotifier {
    /// `None`: no session bus; every `show` fails so requests fall back at once.
    conn: Option<Connection>,
    events: broadcast::Sender<NotifierEvent>,
}

impl DbusNotifier {
    /// Connects to the session bus of the user.
    pub async fn connect() -> zbus::Result<DbusNotifier> {
        DbusNotifier::listen(Connection::session().await?).await
    }

    /// Connects to the bus at `address` (e.g. `unix:path=/run/user/1000/bus`).
    pub async fn connect_to(address: &str) -> zbus::Result<DbusNotifier> {
        let conn = zbus::connection::Builder::address(address)?.build().await?;
        DbusNotifier::listen(conn).await
    }

    /// A notifier without a bus: `show` always fails.
    pub fn unavailable() -> DbusNotifier {
        DbusNotifier {
            conn: None,
            events: broadcast::channel(64).0,
        }
    }

    /// Subscribes to `ActionInvoked`/`NotificationClosed` before anything is shown.
    async fn listen(conn: Connection) -> zbus::Result<DbusNotifier> {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface(IFACE)?
            .path(PATH)?
            .build();
        let mut stream = MessageStream::for_match_rule(rule, &conn, None).await?;
        let names_rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender("org.freedesktop.DBus")?
            .interface("org.freedesktop.DBus")?
            .member("NameOwnerChanged")?
            .add_arg(DEST)?
            .build();
        let mut names = MessageStream::for_match_rule(names_rule, &conn, None).await?;
        let owner = Arc::new(Mutex::new(
            zbus::fdo::DBusProxy::new(&conn)
                .await?
                .get_name_owner(DEST.try_into()?)
                .await
                .ok()
                .map(|n| n.as_str().to_string()),
        ));
        let (events, _) = broadcast::channel(64);
        let tx = events.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    Some(Ok(msg)) = stream.next() => {
                        let header = msg.header();
                        let from_owner = {
                            let owner = owner.lock().unwrap();
                            match (owner.as_deref(), header.sender()) {
                                (Some(o), Some(s)) => o == s.as_str(),
                                _ => false,
                            }
                        };
                        if !from_owner {
                            continue;
                        }
                        let event = match header.member().map(|m| m.as_str()) {
                            Some("ActionInvoked") => msg
                                .body()
                                .deserialize::<(u32, String)>()
                                .ok()
                                .map(|(id, key)| NotifierEvent::Action { id, key }),
                            Some("NotificationClosed") => msg
                                .body()
                                .deserialize::<(u32, u32)>()
                                .ok()
                                .map(|(id, reason)| NotifierEvent::Closed { id, reason }),
                            _ => None,
                        };
                        if let Some(e) = event {
                            let _ = tx.send(e);
                        }
                    }
                    Some(Ok(msg)) = names.next() => {
                        if let Ok((_name, _old, new)) =
                            msg.body().deserialize::<(String, String, String)>()
                        {
                            *owner.lock().unwrap() = if new.is_empty() {
                                None
                            } else {
                                Some(new)
                            };
                            let _ = tx.send(NotifierEvent::OwnerChanged);
                        }
                    }
                    else => break,
                }
            }
        });
        Ok(DbusNotifier {
            conn: Some(conn),
            events,
        })
    }
}

fn urgency_byte(u: Urgency) -> u8 {
    match u {
        Urgency::Low => 0,
        Urgency::Normal => 1,
        Urgency::Critical => 2,
    }
}

impl Notifier for DbusNotifier {
    fn show(&self, spec: NotificationSpec) -> BoxFuture<'_, Result<u32, NotifyError>> {
        Box::pin(async move {
            let conn = self
                .conn
                .as_ref()
                .ok_or_else(|| NotifyError("no session bus".into()))?;
            let actions: Vec<&str> = spec
                .actions
                .iter()
                .flat_map(|(key, label)| [key.as_str(), label.as_str()])
                .collect();
            let hints: HashMap<&str, Value> =
                HashMap::from([("urgency", Value::from(urgency_byte(spec.urgency)))]);
            let body = (
                APP_NAME,
                spec.replaces_id.unwrap_or(0),
                "",
                spec.title.as_str(),
                spec.body.as_str(),
                actions,
                hints,
                -1i32,
            );
            let reply = conn
                .call_method(Some(DEST), PATH, Some(IFACE), "Notify", &body)
                .await
                .map_err(|e| NotifyError(e.to_string()))?;
            reply
                .body()
                .deserialize::<u32>()
                .map_err(|e| NotifyError(e.to_string()))
        })
    }

    fn close(&self, id: u32) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            if let Some(conn) = &self.conn {
                let _ = conn
                    .call_method(Some(DEST), PATH, Some(IFACE), "CloseNotification", &(id,))
                    .await;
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
    use std::time::Duration;

    fn spec() -> NotificationSpec {
        NotificationSpec {
            title: "sentinel (teste)".into(),
            body: "Bash: rm -rf build/".into(),
            actions: vec![
                ("approve".into(), "Aprovar".into()),
                ("deny".into(), "Negar".into()),
                ("always".into(), "Sempre permitir".into()),
            ],
            urgency: Urgency::Critical,
            replaces_id: None,
        }
    }

    #[tokio::test]
    async fn connect_without_session_bus_yields_error_not_panic() {
        let r = DbusNotifier::connect_to("unix:path=/nonexistent/sentinel-test-bus").await;
        assert!(r.is_err());
        // The daemon's stand-in without a bus fails every show instead of hanging.
        let n = DbusNotifier::unavailable();
        assert!(n.show(spec()).await.is_err());
        n.close(1).await;
    }

    /// Manual: run on the desktop with `--ignored dbus_` and click a button within 60 s.
    #[tokio::test]
    #[ignore]
    async fn dbus_shows_three_actions_and_reports_click() {
        let n = DbusNotifier::connect().await.expect("session bus");
        let mut events = n.subscribe();
        let id = n.show(spec()).await.expect("Notify");
        eprintln!("notification {id}: click Aprovar, Negar or Sempre permitir");
        let key = tokio::time::timeout(Duration::from_secs(60), async {
            loop {
                if let Ok(NotifierEvent::Action { id: got, key }) = events.recv().await {
                    if got == id {
                        return key;
                    }
                }
            }
        })
        .await
        .expect("no click within 60 s");
        assert!(
            ["approve", "deny", "always"].contains(&key.as_str()),
            "{key}"
        );
        n.close(id).await;
    }
}
