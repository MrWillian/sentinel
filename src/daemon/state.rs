//! Sessions and pending permission requests in memory (design: daemon::state).

use crate::agent::Agent;
use crate::procinfo::{ProcId, ProcRoot};
use crate::protocol::{PendingInfo, SessionInfo, SessionOrigin, SessionsResponse};
use crate::render::WAITING_TYPES;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{oneshot, watch};

/// Derived session phase. `pede_permissao` is not a phase: it wins while a request is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Esperando,
    Rodando,
    Terminou,
    Dispensada,
}

impl Phase {
    pub fn as_str(self) -> &'static str {
        match self {
            Phase::Esperando => "esperando",
            Phase::Rodando => "rodando",
            Phase::Terminou => "terminou",
            Phase::Dispensada => "dispensada",
        }
    }

    /// `None` leaves the previous phase in place.
    pub fn after_event(hook_event: &str, notification_type: Option<&str>) -> Option<Phase> {
        match hook_event {
            "Stop" | "StopFailure" => Some(Phase::Terminou),
            "UserPromptSubmit" => Some(Phase::Rodando),
            "Notification" if WAITING_TYPES.contains(&notification_type.unwrap_or("")) => {
                Some(Phase::Esperando)
            }
            _ => None,
        }
    }

    /// A permission answer returns to work. Anything else leaves Claude asking in the terminal.
    pub fn after_resolution(resolution: Resolution) -> Phase {
        match resolution {
            Resolution::Approve | Resolution::Deny | Resolution::Always | Resolution::Replied => {
                Phase::Rodando
            }
            Resolution::Cancelled => Phase::Terminou,
            Resolution::Closed
            | Resolution::Timeout
            | Resolution::Disconnect
            | Resolution::NotifyError
            | Resolution::Shutdown => Phase::Esperando,
        }
    }
}

pub type RequestId = u64;

/// Who resolved a pending request. The log writes this as `source`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Notification,
    Widget,
}

/// How a pending request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    Approve,
    Deny,
    Always,
    Closed,
    Timeout,
    Disconnect,
    NotifyError,
    Shutdown,
    /// The agent reports that the request was answered somewhere else.
    Replied,
    /// The turn ended with the request still open.
    Cancelled,
}

#[derive(Debug)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    /// Folder name of `cwd`.
    pub project: String,
    pub last_event: String,
    pub last_event_at: Instant,
    /// The verified process of the session's agent: pid plus the `starttime`
    /// that rules out a reused pid (AD-028, AD-058). Named `claude` for
    /// history; it holds any agent's process. `None` means no resume.
    pub claude: Option<ProcId>,
    pub agent: Agent,
    pub pending: Vec<RequestId>,
    /// Id of the session's visible status notification, for `replaces_id`.
    pub status_notif: Option<u32>,
    pub phase: Phase,
    /// Turns whose end already arrived, newest last, for an agent that names
    /// them ([`ENDED_TURNS`] at most).
    pub ended_turns: VecDeque<String>,
    /// The turn running now, for the Grok only: the next one replaces it.
    pub open_turn: Option<String>,
    pub phase_since: Instant,
    /// Wall clock of `phase_since`, for `state_since` in the snapshot.
    pub phase_since_wall: SystemTime,
    pub snippet: Option<String>,
    /// Last origin received from the hook; kept out of the snapshot (AD-048).
    pub origin: Option<SessionOrigin>,
    /// The Orca worktree already asked about, and its name (AD-068).
    pub workspace: Option<Workspace>,
}

/// One lookup per session and worktree: `name` stays `None` until the Orca CLI
/// answers, and for good when it gives no name.
#[derive(Debug)]
pub struct Workspace {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Debug)]
pub struct PendingRequest {
    pub id: RequestId,
    pub session_id: String,
    pub tool: String,
    pub subject: String,
    pub created_at: Instant,
    pub notif_id: Option<u32>,
    /// Taken by the first resolution; `None` afterwards.
    pub tx: Option<oneshot::Sender<Resolution>>,
    /// Set by the first `resolve_from`. A later call does not replace it.
    pub origin: Option<Origin>,
    pub title: String,
    pub body: String,
    pub can_always: bool,
    /// The rule of "Sempre permitir", for the widget's button hint.
    pub always_rule: Option<String>,
    pub can_approve: bool,
    /// Wall clock of the request's arrival. The `Instant` stays `created_at`.
    pub created_wall: SystemTime,
    /// `false` until the widget confirms the request is on screen. Not a resolution.
    pub seen: watch::Sender<bool>,
    /// The id the agent itself gave the request.
    pub external: Option<String>,
    /// Unanswerable here: no decision reaches the agent (a refused opencode
    /// reply waiting for the terminal). Content requests that lost approval
    /// keep `false`; they still accept Deny.
    pub terminal_only: bool,
    /// Actions offered by the notification shown for this request. `None`
    /// only for requests created without a notification spec (tests and the
    /// agent-reply failure card), which carry no notification actions.
    pub notification_actions: Option<Vec<String>>,
}

/// Rendered permission text stored with a request. Unit tests use the default.
pub struct PendingRender {
    pub title: String,
    pub body: String,
    pub can_always: bool,
    pub always_rule: Option<String>,
    pub can_approve: bool,
    pub created_at: SystemTime,
}

impl Default for PendingRender {
    fn default() -> PendingRender {
        PendingRender {
            title: String::new(),
            body: String::new(),
            can_always: false,
            always_rule: None,
            can_approve: true,
            created_at: SystemTime::UNIX_EPOCH,
        }
    }
}

/// `n` chars of the session id: the ones that differ between sessions.
fn short_id(session: &Session, n: usize) -> String {
    let id = &session.id;
    let skip = match session.agent {
        Agent::Opencode | Agent::Grok => id.chars().count().saturating_sub(n),
        Agent::Claude | Agent::Cursor => 0,
    };
    id.chars().skip(skip).take(n).collect()
}

#[derive(Debug)]
pub struct State {
    ttl: Duration,
    sessions: BTreeMap<String, Session>,
    pending: HashMap<RequestId, PendingRequest>,
    next_id: RequestId,
    /// Clicks on notifications not yet linked to a request: the notifier can
    /// report a click before `set_notif_id` runs. Bounded to the newest few.
    /// Each entry is `(notif_id, resolution, received_at)`.
    early: VecDeque<(u32, Resolution, Instant)>,
    /// Ids of state events already handled, newest last.
    events_seen: VecDeque<String>,
    /// Agent ids of requests already answered or timed out.
    settled: VecDeque<String>,
    /// Bumped on each notifications-name owner change so ids from a
    /// previous server are not closed or used as `replaces_id`.
    notif_gen: u64,
    /// Bumped on every mutation of sessions or requests. Stream clients watch it.
    version: watch::Sender<u64>,
    /// The `/proc` the arrival check reads; tests point it at a fake tree.
    proc_root: ProcRoot,
}

const EARLY_MAX: usize = 32;
/// How many agent ids are remembered to drop repeats.
const REMEMBERED_IDS: usize = 256;
/// Ended turns kept per session: a repeated end comes right after the first.
const ENDED_TURNS: usize = 8;

fn remember(ids: &mut VecDeque<String>, id: &str) {
    if ids.len() == REMEMBERED_IDS {
        ids.pop_front();
    }
    ids.push_back(id.to_string());
}

fn rfc3339_utc(t: SystemTime) -> String {
    let utc = time::OffsetDateTime::from(t).to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second(),
        utc.millisecond()
    )
}

impl State {
    /// `ttl`: how long a session without events or pending requests stays listed.
    pub fn new(ttl: Duration) -> State {
        State {
            ttl,
            sessions: BTreeMap::new(),
            pending: HashMap::new(),
            next_id: 1,
            early: VecDeque::new(),
            events_seen: VecDeque::new(),
            settled: VecDeque::new(),
            notif_gen: 0,
            version: watch::channel(0).0,
            proc_root: ProcRoot::system(),
        }
    }

    /// Same as `new`, reading the arrival check from `proc_root`.
    pub fn with_proc_root(ttl: Duration, proc_root: ProcRoot) -> State {
        State {
            proc_root,
            ..State::new(ttl)
        }
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    fn bump(&mut self) {
        // Drop the borrow before send_replace: the sender lock must not be held twice.
        let next = self.version.borrow().saturating_add(1);
        self.version.send_replace(next);
    }

    pub fn version(&self) -> u64 {
        *self.version.borrow()
    }

    /// The map key of the session: the bare id for Claude, `<agent>:<id>` for
    /// the others so two agents with the same id never collide. A Claude id
    /// that starts with another agent's prefix gets `claude:` in front, which
    /// keeps old ids intact and reserves the prefixes for the other agents.
    pub fn session_key(agent: Agent, session_id: &str) -> String {
        match agent {
            Agent::Claude => {
                let reserved = ["opencode:", "cursor:", "grok:"];
                if reserved.iter().any(|prefix| session_id.starts_with(prefix)) {
                    format!("claude:{session_id}")
                } else {
                    session_id.to_string()
                }
            }
            other => format!("{}:{}", other.wire(), session_id),
        }
    }

    /// Creates or updates the session with its latest event. `hook_pid` and
    /// `hook_starttime` are what the hook claims; see [`State::store_process`].
    pub fn touch_session(
        &mut self,
        session_id: &str,
        cwd: &str,
        event: &str,
        hook_pid: Option<u32>,
        hook_starttime: Option<u64>,
        now: Instant,
    ) {
        self.touch_session_with(session_id, cwd, event, hook_pid, hook_starttime, now, None);
    }

    /// Same as `touch_session`, with the `Notification` type that decides `esperando`.
    #[allow(clippy::too_many_arguments)]
    pub fn touch_session_with(
        &mut self,
        session_id: &str,
        cwd: &str,
        event: &str,
        hook_pid: Option<u32>,
        hook_starttime: Option<u64>,
        now: Instant,
        notification_type: Option<&str>,
    ) {
        self.touch_session_with_agent(
            Agent::Claude,
            session_id,
            cwd,
            event,
            hook_pid,
            hook_starttime,
            now,
            notification_type,
        );
    }

    /// Same as `touch_session_with`, for the session's agent.
    #[allow(clippy::too_many_arguments)]
    pub fn touch_session_with_agent(
        &mut self,
        agent: Agent,
        session_id: &str,
        cwd: &str,
        event: &str,
        hook_pid: Option<u32>,
        hook_starttime: Option<u64>,
        now: Instant,
        notification_type: Option<&str>,
    ) {
        let claude = self.store_process(agent, hook_pid, hook_starttime);
        let key = Self::session_key(agent, session_id);
        let s = self.sessions.entry(key).or_insert_with(|| Session {
            id: session_id.to_string(),
            cwd: String::new(),
            project: String::new(),
            last_event: String::new(),
            last_event_at: now,
            claude: None,
            agent,
            pending: Vec::new(),
            status_notif: None,
            phase: Phase::Esperando,
            phase_since: now,
            phase_since_wall: SystemTime::now(),
            snippet: None,
            origin: None,
            workspace: None,
            ended_turns: VecDeque::new(),
            open_turn: None,
        });
        s.agent = agent;
        s.cwd = cwd.to_string();
        s.project = Path::new(cwd)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| cwd.to_string());
        s.last_event = event.to_string();
        s.last_event_at = now;
        s.claude = claude;
        if let Some(next) = Phase::after_event(event, notification_type) {
            if s.phase != next {
                s.phase = next;
                s.phase_since = now;
                s.phase_since_wall = SystemTime::now();
            }
        }
        self.bump();
    }

    /// Re-reads `/proc` for the pair the hook sent and stores it only when both
    /// match the agent's process and the same `starttime`. A hook that still
    /// sends a shell pid, a reused pid, or no pair at all leaves the session
    /// without a pid, which is the safe side (AD-028).
    fn store_process(
        &self,
        agent: Agent,
        hook_pid: Option<u32>,
        hook_starttime: Option<u64>,
    ) -> Option<ProcId> {
        self.proc_root
            .verified_agent(hook_pid, hook_starttime, agent)
    }

    /// The end of `turn` already arrived for this session.
    pub fn turn_ended(&self, session_id: &str, turn: &str) -> bool {
        self.sessions
            .get(session_id)
            .is_some_and(|s| s.ended_turns.iter().any(|ended| ended == turn))
    }

    /// `turn` starts. One still open is given up as ended: Grok may report its
    /// end late, or never (GRK-03).
    pub fn start_turn(&mut self, session_id: &str, turn: &str) {
        let Some(s) = self.sessions.get_mut(session_id) else {
            return;
        };
        if let Some(replaced) = s.open_turn.replace(turn.to_string()) {
            if replaced != turn {
                self.end_turn(session_id, &replaced);
            }
        }
    }

    pub fn end_turn(&mut self, session_id: &str, turn: &str) {
        if let Some(s) = self.sessions.get_mut(session_id) {
            if s.open_turn.as_deref() == Some(turn) {
                s.open_turn = None;
            }
            if s.ended_turns.len() == ENDED_TURNS {
                s.ended_turns.pop_front();
            }
            s.ended_turns.push_back(turn.to_string());
        }
    }

    /// `pede_permissao` while a request is open; otherwise the session phase.
    pub fn state_of(session: &Session) -> &'static str {
        if session.pending.is_empty() {
            session.phase.as_str()
        } else {
            "pede_permissao"
        }
    }

    pub fn session(&self, session_id: &str) -> Option<&Session> {
        self.sessions.get(session_id)
    }

    /// How many distinct agents have a listed session. The widget and the
    /// notifications show the agent label only from two on (AGE-01).
    pub fn agents_in_use(&self) -> usize {
        let mut wires: Vec<&'static str> = Vec::new();
        for session in self.sessions.values() {
            let wire = session.agent.wire();
            if !wires.contains(&wire) {
                wires.push(wire);
            }
        }
        wires.len()
    }

    /// Registers a pending request; the receiver gets its single resolution.
    pub fn add_pending(
        &mut self,
        session_id: &str,
        tool: &str,
        subject: &str,
        now: Instant,
    ) -> (RequestId, oneshot::Receiver<Resolution>) {
        self.add_pending_rendered(session_id, tool, subject, now, PendingRender::default())
    }

    /// Same as `add_pending`, keeping the text `render::permission` produced.
    pub fn add_pending_rendered(
        &mut self,
        session_id: &str,
        tool: &str,
        subject: &str,
        now: Instant,
        rendered: PendingRender,
    ) -> (RequestId, oneshot::Receiver<Resolution>) {
        let id = self.next_id;
        self.next_id += 1;
        let (tx, rx) = oneshot::channel();
        let (seen, _seen_rx) = watch::channel(false);
        self.pending.insert(
            id,
            PendingRequest {
                id,
                session_id: session_id.to_string(),
                tool: tool.to_string(),
                subject: subject.to_string(),
                created_at: now,
                notif_id: None,
                tx: Some(tx),
                origin: None,
                title: rendered.title,
                body: rendered.body,
                can_always: rendered.can_always,
                always_rule: rendered.always_rule,
                can_approve: rendered.can_approve,
                created_wall: rendered.created_at,
                seen,
                external: None,
                terminal_only: false,
                notification_actions: None,
            },
        );
        if let Some(s) = self.sessions.get_mut(session_id) {
            s.pending.push(id);
        }
        self.bump();
        (id, rx)
    }

    /// Delivers the first resolution of a request; `false` for any later one
    /// or for an unknown request.
    pub fn resolve(&mut self, id: RequestId, resolution: Resolution) -> bool {
        self.resolve_from(id, resolution, Origin::Notification)
    }

    /// First resolution wins. A later call returns `false` and keeps the original `Origin`.
    pub fn resolve_from(&mut self, id: RequestId, resolution: Resolution, origin: Origin) -> bool {
        let (session_id, tx) = {
            let Some(pending) = self.pending.get_mut(&id) else {
                return false;
            };
            let Some(tx) = pending.tx.take() else {
                return false;
            };
            pending.origin = Some(origin);
            (pending.session_id.clone(), tx)
        };
        // A lost connection leaves the request open in the agent, which may
        // send it again; any other end is final.
        if !matches!(
            resolution,
            Resolution::Disconnect | Resolution::Shutdown | Resolution::NotifyError
        ) {
            if let Some(external) = self.pending.get(&id).and_then(|p| p.external.clone()) {
                remember(&mut self.settled, &external);
            }
        }
        // The waiting handler may be gone already; the request still counts as resolved.
        let _ = tx.send(resolution);
        let next = Phase::after_resolution(resolution);
        if let Some(session) = self.sessions.get_mut(&session_id) {
            if session.phase != next {
                session.phase = next;
                session.phase_since = Instant::now();
                session.phase_since_wall = SystemTime::now();
            }
        }
        self.bump();
        true
    }

    /// `false` when the state event `id` was already handled.
    pub fn first_sight(&mut self, id: &str) -> bool {
        if self.events_seen.iter().any(|seen| seen == id) {
            return false;
        }
        remember(&mut self.events_seen, id);
        true
    }

    fn request_by_external(&self, external: &str) -> Option<RequestId> {
        self.pending
            .values()
            .find(|p| p.external.as_deref() == Some(external))
            .map(|p| p.id)
    }

    /// The agent's request `external` is open or already over.
    pub fn knows_external(&self, external: &str) -> bool {
        self.request_by_external(external).is_some() || self.settled.iter().any(|s| s == external)
    }

    pub fn set_external(&mut self, id: RequestId, external: String) {
        if let Some(pending) = self.pending.get_mut(&id) {
            pending.external = Some(external);
        }
    }

    pub fn has_open_request(&self, external: &str) -> bool {
        self.request_by_external(external).is_some()
    }

    pub fn set_terminal_only(&mut self, id: RequestId) {
        if let Some(pending) = self.pending.get_mut(&id) {
            pending.terminal_only = true;
            self.bump();
        }
    }

    pub fn is_terminal_only(&self, id: RequestId) -> bool {
        self.pending.get(&id).is_some_and(|p| p.terminal_only)
    }

    /// Cancels the requests the agent named that the session still has open.
    pub fn cancel_requests(&mut self, session_id: &str) {
        let open: Vec<RequestId> = self
            .pending
            .values()
            .filter(|p| p.session_id == session_id && p.external.is_some())
            .map(|p| p.id)
            .collect();
        for id in open {
            self.resolve(id, Resolution::Cancelled);
        }
    }

    /// The agent says `external` was answered. An id with no open request is
    /// only remembered, so a late copy of the question opens nothing.
    pub fn reply_external(&mut self, external: &str) {
        match self.request_by_external(external) {
            Some(id) => {
                self.resolve(id, Resolution::Replied);
            }
            None => remember(&mut self.settled, external),
        }
    }

    pub fn origin(&self, id: RequestId) -> Option<Origin> {
        self.pending.get(&id).and_then(|p| p.origin)
    }

    /// Receiver of the widget's on-screen confirmation. `None` for an unknown request.
    pub fn seen_receiver(&self, id: RequestId) -> Option<watch::Receiver<bool>> {
        self.pending.get(&id).map(|p| p.seen.subscribe())
    }

    /// Marks a still-stored request as shown. Does not resolve it or bump the version.
    /// `false` when `public_id` is not a pending request.
    pub fn mark_seen(&mut self, public_id: &str) -> bool {
        let Some(id) = self.find_public(public_id) else {
            return false;
        };
        let Some(pending) = self.pending.get(&id) else {
            return false;
        };
        // `send` drops the value when no receiver is alive yet. `quiet` subscribes
        // after `add_pending` returns, so a `seen` in that window must still stick.
        pending.seen.send_replace(true);
        true
    }

    /// `r-41` form used by `GET /v1/sessions` and the decision route.
    pub fn find_public(&self, public_id: &str) -> Option<RequestId> {
        let id = public_id.strip_prefix("r-")?.parse().ok()?;
        self.pending.contains_key(&id).then_some(id)
    }

    pub fn allows_always(&self, id: RequestId) -> bool {
        self.pending.get(&id).is_some_and(|p| p.can_always)
    }

    pub fn allows_approve(&self, id: RequestId) -> bool {
        self.pending
            .get(&id)
            .is_some_and(|p| p.can_approve && !p.terminal_only)
    }

    /// Whether the request accepts this resolution. The decision route and
    /// the notification actions share this rule.
    pub fn allows_resolution(&self, id: RequestId, resolution: Resolution) -> bool {
        if self.is_terminal_only(id) {
            return false;
        }
        match resolution {
            Resolution::Approve => self.allows_approve(id),
            Resolution::Deny => true,
            Resolution::Always => self.allows_approve(id) && self.allows_always(id),
            _ => false,
        }
    }

    /// Records the action keys the notification shown for `id` offered.
    pub fn set_notification_actions(&mut self, id: RequestId, actions: Vec<String>) {
        if let Some(p) = self.pending.get_mut(&id) {
            p.notification_actions = Some(actions);
        }
    }

    /// Whether `resolution` is both allowed for the request and offered by the
    /// specific notification shown for it. Resolutions that are not actions
    /// (a close or timeout) are not restricted by the action list.
    pub fn allows_notification_action(&self, id: RequestId, resolution: Resolution) -> bool {
        let Some(p) = self.pending.get(&id) else {
            return false;
        };
        match (&p.notification_actions, resolution) {
            (None, _) => true,
            (Some(_), Resolution::Closed | Resolution::Timeout) => true,
            (Some(actions), Resolution::Approve) => {
                self.allows_resolution(id, Resolution::Approve)
                    && actions.iter().any(|k| k == "approve")
            }
            (Some(actions), Resolution::Deny) => {
                self.allows_resolution(id, Resolution::Deny) && actions.iter().any(|k| k == "deny")
            }
            (Some(actions), Resolution::Always) => {
                self.allows_resolution(id, Resolution::Always)
                    && actions.iter().any(|k| k == "always")
            }
            (Some(_), _) => false,
        }
    }

    pub fn remove_pending(&mut self, id: RequestId) {
        if let Some(p) = self.pending.remove(&id) {
            if let Some(s) = self.sessions.get_mut(&p.session_id) {
                s.pending.retain(|r| *r != id);
            }
            self.bump();
        }
    }

    /// Drops sessions idle for at least the TTL that have no pending request.
    pub fn expire(&mut self, now: Instant) {
        let ttl = self.ttl;
        let before = self.sessions.len();
        self.sessions.retain(|_, s| {
            !s.pending.is_empty() || now.saturating_duration_since(s.last_event_at) < ttl
        });
        if self.sessions.len() != before {
            self.bump();
        }
    }

    pub fn set_snippet(&mut self, session_id: &str, snippet: Option<String>) {
        let Some(session) = self.sessions.get_mut(session_id) else {
            return;
        };
        session.snippet = snippet;
        self.bump();
    }

    /// Replaces the stored origin with a valid one; clears it when there is no
    /// origin but the agent was found; keeps it when the agent was not found.
    pub fn set_origin(
        &mut self,
        session_id: &str,
        origin: Option<SessionOrigin>,
        claude_found: bool,
    ) {
        let Some(session) = self.sessions.get_mut(session_id) else {
            return;
        };
        match origin.and_then(SessionOrigin::validated) {
            Some(origin) => session.origin = Some(origin),
            None if claude_found => session.origin = None,
            None => {}
        }
        // A name belongs to one worktree: it leaves with it.
        let id = session.origin.as_ref().and_then(|o| o.id.as_deref());
        if session
            .workspace
            .as_ref()
            .is_some_and(|w| Some(w.id.as_str()) != id)
        {
            session.workspace = None;
        }
    }

    /// The worktree id to ask Orca about, when the session's origin names one
    /// that was not asked yet. It is recorded here, before the answer, so no
    /// later event asks again.
    pub fn claim_workspace_lookup(&mut self, session_id: &str) -> Option<String> {
        let session = self.sessions.get_mut(session_id)?;
        let id = session.origin.as_ref()?.id.clone()?;
        if id.is_empty() {
            return None;
        }
        if session.workspace.as_ref().is_some_and(|w| w.id == id) {
            return None;
        }
        session.workspace = Some(Workspace {
            id: id.clone(),
            name: None,
        });
        Some(id)
    }

    /// Stores Orca's answer for `id`; dropped when the session left the list or
    /// moved to another worktree meanwhile.
    pub fn set_workspace(&mut self, session_id: &str, id: &str, name: Option<String>) {
        let Some(workspace) = self
            .sessions
            .get_mut(session_id)
            .and_then(|s| s.workspace.as_mut())
        else {
            return;
        };
        if workspace.id != id || name.is_none() {
            return;
        }
        workspace.name = name;
        self.bump();
    }

    pub fn origin_of(&self, session_id: &str) -> Option<&SessionOrigin> {
        self.sessions.get(session_id)?.origin.as_ref()
    }

    pub fn snapshot(&self) -> SessionsResponse {
        let sessions = self
            .sessions
            .iter()
            .map(|(key, s)| SessionInfo {
                id: key.clone(),
                name: crate::render::visible(&self.display_name(key)).concat(),
                cwd: s.cwd.clone(),
                last_event: s.last_event.clone(),
                pending: s
                    .pending
                    .iter()
                    .filter_map(|id| self.pending.get(id))
                    .map(|p| PendingInfo {
                        tool: p.tool.clone(),
                        subject: p.subject.clone(),
                        id: format!("r-{}", p.id),
                        created_at: rfc3339_utc(p.created_wall),
                        can_always: p.can_always,
                        always_rule: p.always_rule.clone(),
                        title: p.title.clone(),
                        body: p.body.clone(),
                        can_decide: s.agent.can_decide() && !p.terminal_only,
                        can_approve: p.can_approve && s.agent.can_decide() && !p.terminal_only,
                    })
                    .collect(),
                state: State::state_of(s).to_string(),
                state_since: rfc3339_utc(s.phase_since_wall),
                snippet: s.snippet.clone(),
                agent: s.agent.wire().to_string(),
                observe_only: !s.agent.can_decide(),
                observe_reason: s.agent.observe_reason().map(str::to_string),
                workspace: s.workspace.as_ref().and_then(|w| w.name.clone()),
            })
            .collect();
        SessionsResponse { sessions }
    }

    /// Records the notification shown for a pending request.
    /// A click that arrived before the link resolves the request now, unless
    /// it is older than 5 seconds.
    pub fn set_notif_id(&mut self, id: RequestId, notif: u32, now: Instant) {
        if let Some(p) = self.pending.get_mut(&id) {
            p.notif_id = Some(notif);
        }
        if let Some(i) = self.early.iter().position(|(n, _, _)| *n == notif) {
            let (_, r, at) = self.early.remove(i).expect("index from position");
            if now.saturating_duration_since(at) <= Duration::from_secs(5)
                && self.allows_notification_action(id, r)
            {
                self.resolve(id, r);
            }
        }
    }

    /// Keeps a click on a notification no pending request owns yet.
    pub fn note_early(&mut self, notif: u32, r: Resolution, now: Instant) {
        if self.early.len() == EARLY_MAX {
            self.early.pop_front();
        }
        self.early.push_back((notif, r, now));
    }

    /// The pending request a notification belongs to.
    pub fn request_by_notif(&self, notif: u32) -> Option<RequestId> {
        self.pending
            .values()
            .find(|p| p.notif_id == Some(notif))
            .map(|p| p.id)
    }

    /// The session whose status notification has this id.
    pub fn session_by_status_notif(&self, notif: u32) -> Option<String> {
        self.sessions
            .iter()
            .find(|(_, s)| s.status_notif == Some(notif))
            .map(|(key, _)| key.clone())
    }

    pub fn status_notif(&self, session_id: &str) -> Option<u32> {
        self.sessions.get(session_id)?.status_notif
    }

    /// Forgets the session's status notification and returns its id, if any.
    pub fn take_status_notif(&mut self, session_id: &str) -> Option<u32> {
        self.sessions.get_mut(session_id)?.status_notif.take()
    }

    pub fn set_status_notif(&mut self, session_id: &str, notif: Option<u32>) {
        if let Some(s) = self.sessions.get_mut(session_id) {
            s.status_notif = notif;
        }
    }

    /// Hides a finished or waiting session until its next event and returns its
    /// status notification, if any. A running session is left as it is (WID-41
    /// names only `Terminou` and `Esperando você`). `None` when the session is unknown.
    pub fn dismiss(&mut self, session_id: &str) -> Option<Option<u32>> {
        let session = self.sessions.get_mut(session_id)?;
        if session.phase == Phase::Rodando {
            return Some(None);
        }
        let notif = session.status_notif.take();
        if session.phase != Phase::Dispensada {
            session.phase = Phase::Dispensada;
            session.phase_since = Instant::now();
            session.phase_since_wall = SystemTime::now();
        }
        self.bump();
        Some(notif)
    }

    pub fn notif_generation(&self) -> u64 {
        self.notif_gen
    }

    /// Drops early clicks and status notification ids, and closes every pending
    /// request whose notification was already shown. Requests still waiting for
    /// `Notify` stay pending. Returns the ids that were closed.
    pub fn forget_notifications(&mut self) -> Vec<RequestId> {
        self.notif_gen = self.notif_gen.wrapping_add(1);
        self.early.clear();
        for s in self.sessions.values_mut() {
            s.status_notif = None;
        }
        let shown: Vec<RequestId> = self
            .pending
            .values()
            .filter(|p| p.notif_id.is_some())
            .map(|p| p.id)
            .collect();
        let mut resolved = Vec::new();
        for id in shown {
            if self.resolve(id, Resolution::Closed) {
                resolved.push(id);
            }
        }
        resolved
    }

    /// Folder name of the session, plus 4 chars of its id when another active
    /// session has the same folder name. Unknown sessions show their id.
    ///
    /// They are the first 4, except for opencode, whose ids start with `ses_`
    /// and a timestamp, and for the Grok, which follows it (GRK-01): there the
    /// last 4 tell them apart, or the last 6 when the 4 are still shared.
    pub fn display_name(&self, session_id: &str) -> String {
        let Some(s) = self.sessions.get(session_id) else {
            return session_id.to_string();
        };
        let others: Vec<&Session> = self
            .sessions
            .iter()
            .filter(|(key, o)| key.as_str() != session_id && o.project == s.project)
            .map(|(_, o)| o)
            .collect();
        if others.is_empty() {
            return s.project.clone();
        }
        let mut short = short_id(s, 4);
        if matches!(s.agent, Agent::Opencode | Agent::Grok)
            && others.iter().any(|o| short_id(o, 4) == short)
        {
            short = short_id(s, 6);
        }
        format!("{} ({short})", s.project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn sessions_track_id_cwd_project_last_event_pending() {
        use crate::procinfo::fake::{drop_tree, proc_tree};
        let t0 = Instant::now();
        // A `claude` at pid 10 with starttime 1000, which is what the hook sent.
        let proc_root = proc_tree("state-track", &[(10, "claude", 1, 1000)]);
        let mut st = State::with_proc_root(HOUR, proc_root.clone());
        st.touch_session(
            "s1",
            "/home/u/alpha",
            "PermissionRequest",
            Some(10),
            Some(1000),
            t0,
        );
        st.touch_session("s2", "/home/u/beta", "Stop", None, None, t0);
        let (r1, _rx1) = st.add_pending("s1", "Bash", "npm test", t0);
        let (r2, _rx2) = st.add_pending("s1", "Write", "/tmp/a", t0);
        assert_ne!(r1, r2);

        let s1 = st.session("s1").unwrap();
        assert_eq!(s1.id, "s1");
        assert_eq!(s1.cwd, "/home/u/alpha");
        assert_eq!(s1.project, "alpha");
        assert_eq!(s1.last_event, "PermissionRequest");
        assert_eq!(
            s1.claude,
            Some(ProcId {
                pid: 10,
                starttime: 1000
            })
        );
        assert_eq!(s1.pending, vec![r1, r2]);

        // A later event updates the last event; the hook sends the same pair,
        // so the pid stays.
        let t1 = t0 + Duration::from_secs(5);
        st.touch_session(
            "s1",
            "/home/u/alpha",
            "Notification",
            Some(10),
            Some(1000),
            t1,
        );
        let s1 = st.session("s1").unwrap();
        assert_eq!(s1.last_event, "Notification");
        assert_eq!(s1.last_event_at, t1);
        assert_eq!(
            s1.claude,
            Some(ProcId {
                pid: 10,
                starttime: 1000
            })
        );

        let snap = st.snapshot();
        assert_eq!(snap.sessions[0].id, "s1");
        assert_eq!(snap.sessions[0].name, "alpha");
        assert_eq!(snap.sessions[0].cwd, "/home/u/alpha");
        assert_eq!(snap.sessions[0].last_event, "Notification");
        assert_eq!(snap.sessions[0].state, "pede_permissao");
        assert_eq!(snap.sessions[0].snippet, None);
        assert!(snap.sessions[0].state_since.ends_with('Z'));
        assert_eq!(snap.sessions[0].pending[0].id, format!("r-{r1}"));
        assert_eq!(snap.sessions[0].pending[0].tool, "Bash");
        assert_eq!(snap.sessions[0].pending[0].subject, "npm test");
        assert_eq!(
            snap.sessions[0].pending[0].created_at,
            "1970-01-01T00:00:00.000Z"
        );
        assert!(!snap.sessions[0].pending[0].can_always);
        assert_eq!(snap.sessions[0].pending[1].id, format!("r-{r2}"));
        assert_eq!(snap.sessions[0].pending[1].tool, "Write");
        assert_eq!(snap.sessions[0].pending[1].subject, "/tmp/a");
        assert_eq!(snap.sessions[1].id, "s2");
        assert_eq!(snap.sessions[1].name, "beta");
        assert_eq!(snap.sessions[1].cwd, "/home/u/beta");
        assert_eq!(snap.sessions[1].last_event, "Stop");
        assert_eq!(snap.sessions[1].state, "terminou");
        assert!(snap.sessions[1].pending.is_empty());

        // A removed request leaves its session.
        st.remove_pending(r1);
        assert_eq!(st.session("s1").unwrap().pending, vec![r2]);
        assert_eq!(st.snapshot().sessions[0].pending.len(), 1);
        drop_tree(&proc_root);
    }

    #[test]
    fn a_pid_that_does_not_match_the_recheck_leaves_the_session_without_one() {
        use crate::procinfo::fake::{drop_tree, proc_tree};
        let t0 = Instant::now();
        // pid 11 is `bash`, not `claude`; pid 12 is `claude` but another starttime.
        let proc_root = proc_tree(
            "state-recheck",
            &[(11, "bash", 1, 1100), (12, "claude", 1, 1200)],
        );
        let mut st = State::with_proc_root(HOUR, proc_root.clone());

        // The hook's pid is the shell it still used to send.
        st.touch_session(
            "shell",
            "/p/a",
            "PermissionRequest",
            Some(11),
            Some(1100),
            t0,
        );
        assert_eq!(st.session("shell").unwrap().claude, None);

        // A reused pid: `claude`, but not with the starttime the hook saw.
        st.touch_session(
            "reused",
            "/p/b",
            "PermissionRequest",
            Some(12),
            Some(1201),
            t0,
        );
        assert_eq!(st.session("reused").unwrap().claude, None);

        // Half the pair is not enough.
        st.touch_session("half", "/p/c", "PermissionRequest", Some(12), None, t0);
        assert_eq!(st.session("half").unwrap().claude, None);

        // The pair that matches is stored.
        st.touch_session("ok", "/p/d", "PermissionRequest", Some(12), Some(1200), t0);
        assert_eq!(
            st.session("ok").unwrap().claude,
            Some(ProcId {
                pid: 12,
                starttime: 1200
            })
        );

        // A later event from a hook that no longer names `claude` drops the pid:
        // the session goes back to the safe side instead of keeping a stale one.
        st.touch_session("ok", "/p/d", "Stop", None, None, t0);
        assert_eq!(st.session("ok").unwrap().claude, None);
        drop_tree(&proc_root);
    }

    #[test]
    fn second_resolution_is_ignored() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, mut rx) = st.add_pending("s1", "Bash", "ls", t0);
        assert!(st.resolve(id, Resolution::Deny));
        assert!(!st.resolve(id, Resolution::Approve));
        assert!(!st.resolve(id, Resolution::Always));
        assert_eq!(rx.try_recv().unwrap(), Resolution::Deny);

        // Unknown or removed requests are ignored too.
        assert!(!st.resolve(999, Resolution::Approve));
        let (other, _rx) = st.add_pending("s1", "Bash", "pwd", t0);
        st.remove_pending(other);
        assert!(!st.resolve(other, Resolution::Approve));
    }

    #[test]
    fn duplicate_folder_names_get_session_id_suffix() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("1234abcd", "/a/app", "Stop", None, None, t0);
        st.touch_session("9876wxyz", "/b/app", "Stop", None, None, t0);
        st.touch_session("5555", "/c/other", "Stop", None, None, t0);
        assert_eq!(st.display_name("1234abcd"), "app (1234)");
        assert_eq!(st.display_name("9876wxyz"), "app (9876)");
        assert_eq!(st.display_name("5555"), "other");
        assert_eq!(st.snapshot().sessions[0].name, "app (1234)");

        // Once the other session is gone, the name stands alone again.
        st.touch_session("1234abcd", "/a/app", "Stop", None, None, t0 + 2 * HOUR);
        st.expire(t0 + 2 * HOUR);
        assert_eq!(st.display_name("1234abcd"), "app");
        assert_eq!(st.display_name("unknown"), "unknown");
    }

    #[test]
    fn expire_drops_idle_sessions_without_pending() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("idle", "/p/idle", "Stop", None, None, t0);
        st.touch_session("waiting", "/p/waiting", "PermissionRequest", None, None, t0);
        let (req, _rx) = st.add_pending("waiting", "Bash", "ls", t0);
        st.touch_session(
            "recent",
            "/p/recent",
            "Stop",
            None,
            None,
            t0 + Duration::from_secs(30 * 60),
        );

        let now = t0 + Duration::from_secs(61 * 60);
        st.expire(now);
        let ids: Vec<String> = st.snapshot().sessions.into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["recent", "waiting"]);

        // Without its pending request, the idle session expires.
        st.remove_pending(req);
        st.expire(now);
        let ids: Vec<String> = st.snapshot().sessions.into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["recent"]);
    }

    #[test]
    fn status_notification_id_is_kept_per_session() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        st.touch_session("s2", "/p/b", "Stop", None, None, t0);
        assert_eq!(st.status_notif("s1"), None);
        st.set_status_notif("s1", Some(41));
        st.set_status_notif("s2", Some(42));
        assert_eq!(st.status_notif("s1"), Some(41));
        assert_eq!(st.status_notif("s2"), Some(42));
        st.set_status_notif("s1", None);
        assert_eq!(st.status_notif("s1"), None);
        assert_eq!(st.status_notif("missing"), None);
    }

    #[test]
    fn notification_ids_map_to_requests_and_sessions() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (r1, _rx1) = st.add_pending("s1", "Bash", "ls", t0);
        let (r2, _rx2) = st.add_pending("s1", "Bash", "pwd", t0);
        st.set_notif_id(r1, 7, t0);
        st.set_notif_id(r2, 8, t0);
        st.set_status_notif("s1", Some(9));
        assert_eq!(st.request_by_notif(7), Some(r1));
        assert_eq!(st.request_by_notif(8), Some(r2));
        assert_eq!(st.request_by_notif(9), None);
        assert_eq!(st.session_by_status_notif(9).as_deref(), Some("s1"));
        assert_eq!(st.session_by_status_notif(7), None);
        st.remove_pending(r1);
        assert_eq!(st.request_by_notif(7), None);
    }

    #[test]
    fn click_before_notif_id_is_linked_still_resolves() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, mut rx) = st.add_pending("s1", "Bash", "ls", t0);
        let (other, mut other_rx) = st.add_pending("s1", "Bash", "pwd", t0);
        // The click on notification 7 arrives before 7 is linked to `id`.
        st.note_early(7, Resolution::Always, t0);
        st.set_notif_id(other, 8, t0);
        assert!(
            other_rx.try_recv().is_err(),
            "a click on 7 must not resolve 8"
        );
        st.set_notif_id(id, 7, t0);
        assert_eq!(rx.try_recv().unwrap(), Resolution::Always);
        // Used once: a later link to the same id resolves nothing.
        let (again, mut again_rx) = st.add_pending("s1", "Bash", "id", t0);
        st.set_notif_id(again, 7, t0);
        assert!(again_rx.try_recv().is_err());
    }

    #[test]
    fn early_click_older_than_5s_is_dropped() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, mut rx) = st.add_pending("s1", "Bash", "ls", t0);
        st.note_early(7, Resolution::Approve, t0);
        st.set_notif_id(id, 7, t0 + Duration::from_millis(5001));
        assert!(
            rx.try_recv().is_err(),
            "a click older than 5s must not resolve the request"
        );
        assert!(st.resolve(id, Resolution::Deny));
        assert_eq!(rx.try_recv().unwrap(), Resolution::Deny);
    }

    #[test]
    fn early_click_within_5s_still_resolves() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, mut rx) = st.add_pending("s1", "Bash", "ls", t0);
        st.note_early(7, Resolution::Approve, t0);
        st.set_notif_id(id, 7, t0 + Duration::from_secs(5));
        assert_eq!(rx.try_recv().unwrap(), Resolution::Approve);
    }

    #[test]
    fn forget_notifications_clears_early_status_and_shown_requests() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        st.set_status_notif("s1", Some(41));

        let (shown, mut shown_rx) = st.add_pending("s1", "Bash", "ls", t0);
        st.set_notif_id(shown, 7, t0);

        let (waiting, mut waiting_rx) = st.add_pending("s1", "Bash", "pwd", t0);

        st.note_early(9, Resolution::Approve, t0);

        let resolved = st.forget_notifications();
        assert_eq!(resolved, vec![shown]);
        assert_eq!(st.notif_generation(), 1);
        assert_eq!(shown_rx.try_recv().unwrap(), Resolution::Closed);
        assert!(
            waiting_rx.try_recv().is_err(),
            "a request still waiting for Notify must stay pending"
        );
        assert_eq!(st.status_notif("s1"), None);

        let (later, mut later_rx) = st.add_pending("s1", "Bash", "id", t0);
        st.set_notif_id(later, 9, t0);
        assert!(
            later_rx.try_recv().is_err(),
            "an early click stored before forget_notifications must not resolve"
        );
        assert!(waiting_rx.try_recv().is_err());
        assert!(st.resolve(waiting, Resolution::Deny));
        assert_eq!(waiting_rx.try_recv().unwrap(), Resolution::Deny);
    }

    #[test]
    fn stop_sets_terminou_and_moves_phase_since() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        let session = st.session("s1").unwrap();
        assert_eq!(session.phase, Phase::Terminou);
        assert_eq!(session.phase_since, t0);
        assert_eq!(State::state_of(session), "terminou");
        assert!(session.snippet.is_none());

        let t1 = t0 + Duration::from_secs(5);
        st.touch_session("s1", "/p/a", "Stop", None, None, t1);
        let session = st.session("s1").unwrap();
        assert_eq!(session.phase_since, t0, "the same phase keeps its start");
    }

    #[test]
    fn user_prompt_submit_sets_rodando() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "UserPromptSubmit", None, None, t0);
        let session = st.session("s1").unwrap();
        assert_eq!(session.phase, Phase::Rodando);
        let version = st.version();
        assert_eq!(st.dismiss("s1"), Some(None));
        let session = st.session("s1").unwrap();
        assert_eq!(
            session.phase,
            Phase::Rodando,
            "dismiss hides a running session"
        );
        assert_eq!(st.version(), version);
        assert_eq!(State::state_of(session), "rodando");
    }

    #[test]
    fn waiting_notification_sets_esperando() {
        for kind in [
            "idle_prompt",
            "elicitation_dialog",
            "elicitation_url_dialog",
            "agent_needs_input",
        ] {
            let t0 = Instant::now();
            let mut st = State::new(HOUR);
            st.touch_session("s1", "/p/a", "UserPromptSubmit", None, None, t0);
            let t1 = t0 + Duration::from_secs(2);
            st.touch_session_with("s1", "/p/a", "Notification", None, None, t1, Some(kind));
            let session = st.session("s1").unwrap();
            assert_eq!(session.phase, Phase::Esperando, "{kind}");
            assert_eq!(session.phase_since, t1, "{kind}");
            assert_eq!(State::state_of(session), "esperando", "{kind}");
        }
    }

    #[test]
    fn notification_outside_waiting_types_keeps_the_phase() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "UserPromptSubmit", None, None, t0);
        let t1 = t0 + Duration::from_secs(2);
        st.touch_session_with(
            "s1",
            "/p/a",
            "Notification",
            None,
            None,
            t1,
            Some("permission_prompt"),
        );
        let session = st.session("s1").unwrap();
        assert_eq!(session.phase, Phase::Rodando);
        assert_eq!(session.phase_since, t0);
        assert_eq!(Phase::after_event("PermissionRequest", None), None);
    }

    #[test]
    fn pending_request_without_a_decision_is_pede_permissao() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        let (id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        let session = st.session("s1").unwrap();
        assert_eq!(State::state_of(session), "pede_permissao");
        assert_eq!(session.phase, Phase::Terminou);
        assert!(st.pending.contains_key(&id));
    }

    #[test]
    fn approve_deny_and_always_set_rodando() {
        for resolution in [Resolution::Approve, Resolution::Deny, Resolution::Always] {
            let t0 = Instant::now();
            let mut st = State::new(HOUR);
            st.touch_session("s1", "/p/a", "Stop", None, None, t0);
            let (id, rx) = st.add_pending("s1", "Bash", "ls", t0);
            assert!(st.resolve(id, resolution));
            drop(rx);
            st.remove_pending(id);
            let session = st.session("s1").unwrap();
            assert_eq!(session.phase, Phase::Rodando, "{resolution:?}");
            assert_eq!(State::state_of(session), "rodando", "{resolution:?}");
        }
    }

    #[test]
    fn other_resolutions_set_esperando() {
        for resolution in [
            Resolution::Closed,
            Resolution::Timeout,
            Resolution::Disconnect,
            Resolution::NotifyError,
            Resolution::Shutdown,
        ] {
            assert_eq!(
                Phase::after_resolution(resolution),
                Phase::Esperando,
                "{resolution:?}"
            );
        }
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "UserPromptSubmit", None, None, t0);
        let (id, rx) = st.add_pending("s1", "Bash", "ls", t0);
        assert!(st.resolve(id, Resolution::Timeout));
        drop(rx);
        st.remove_pending(id);
        assert_eq!(State::state_of(st.session("s1").unwrap()), "esperando");
    }

    fn assert_bumps(before: u64, after: u64) {
        assert!(after > before, "version {before} did not rise to {after}");
    }

    #[test]
    fn touch_session_bumps_the_version() {
        let mut st = State::new(HOUR);
        let before = st.version();
        st.touch_session("s1", "/p/a", "Stop", None, None, Instant::now());
        assert_bumps(before, st.version());
        assert_eq!(*st.subscribe().borrow(), st.version());
    }

    #[test]
    fn add_pending_bumps_the_version() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let before = st.version();
        let (_id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        assert_bumps(before, st.version());
    }

    #[test]
    fn resolve_from_bumps_the_version() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        let before = st.version();
        assert!(st.resolve_from(id, Resolution::Approve, Origin::Widget));
        assert_bumps(before, st.version());
    }

    #[test]
    fn remove_pending_bumps_the_version() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        let before = st.version();
        st.remove_pending(id);
        assert_bumps(before, st.version());
    }

    #[test]
    fn expire_bumps_the_version() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        let before = st.version();
        st.expire(t0 + 2 * HOUR);
        assert!(st.session("s1").is_none());
        assert_bumps(before, st.version());
    }

    #[test]
    fn set_snippet_bumps_the_version() {
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, Instant::now());
        let before = st.version();
        st.set_snippet("s1", Some("fim".into()));
        assert_eq!(st.session("s1").unwrap().snippet.as_deref(), Some("fim"));
        assert_bumps(before, st.version());
    }

    #[test]
    fn mark_seen_before_subscribe_sticks() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        assert!(st.mark_seen(&format!("r-{id}")));
        let seen = st
            .seen_receiver(id)
            .expect("pending request has a seen receiver");
        assert!(*seen.borrow(), "a seen posted before subscribe was dropped");
    }

    #[test]
    fn mark_seen_keeps_request_pending() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, rx) = st.add_pending("s1", "Bash", "ls", t0);
        let seen = st
            .seen_receiver(id)
            .expect("pending request has a seen receiver");
        assert!(!*seen.borrow());

        let version = st.version();
        assert!(st.mark_seen(&format!("r-{id}")));
        assert!(*seen.borrow());
        assert!(st.pending.contains_key(&id));
        assert!(st.session("s1").unwrap().pending.contains(&id));
        assert_eq!(st.version(), version, "seen is not a state change");
        assert!(st.origin(id).is_none());

        assert!(!st.mark_seen("r-999"));
        assert!(st.pending.contains_key(&id));

        assert!(st.resolve(id, Resolution::Approve));
        drop(rx);
        assert_eq!(st.origin(id), Some(Origin::Notification));
        assert!(st.pending.contains_key(&id));
    }

    #[test]
    fn second_resolve_from_keeps_the_origin() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, _rx) = st.add_pending("s1", "Bash", "ls", t0);
        assert!(st.resolve_from(id, Resolution::Deny, Origin::Widget));
        let version = st.version();
        assert!(!st.resolve_from(id, Resolution::Approve, Origin::Notification));
        assert_eq!(st.origin(id), Some(Origin::Widget));
        assert_eq!(
            st.version(),
            version,
            "a rejected resolution is not a change"
        );
    }

    #[test]
    fn set_origin_replaces_the_stored_origin() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        let first = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/one".into()),
            target: Some("1:2".into()),
        };
        let second = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/two".into()),
            target: None,
        };
        st.set_origin("s1", Some(first.clone()), false);
        assert_eq!(st.origin_of("s1"), Some(&first));
        st.set_origin("s1", Some(second.clone()), false);
        assert_eq!(st.origin_of("s1"), Some(&second));

        st.set_origin("s1", None, false);
        assert_eq!(st.origin_of("s1"), Some(&second));
        st.set_origin("s1", None, true);
        assert_eq!(st.origin_of("s1"), None);
    }

    #[test]
    fn a_cleared_origin_takes_the_workspace_name_with_it() {
        let mut st = State::new(Duration::from_secs(60));
        st.touch_session("s1", "/p", "UserPromptSubmit", None, None, Instant::now());
        let origin = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: None,
        };
        st.set_origin("s1", Some(origin), true);
        let id = st.claim_workspace_lookup("s1").unwrap();
        st.set_workspace("s1", &id, Some("danio".into()));
        assert_eq!(
            st.snapshot().sessions[0].workspace.as_deref(),
            Some("danio")
        );

        // The agent was not found: origin and name stay.
        st.set_origin("s1", None, false);
        assert_eq!(
            st.snapshot().sessions[0].workspace.as_deref(),
            Some("danio")
        );
        assert_eq!(st.claim_workspace_lookup("s1"), None);

        st.set_origin("s1", None, true);
        assert_eq!(st.snapshot().sessions[0].workspace, None);
    }

    #[test]
    fn set_origin_drops_an_invalid_origin() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        st.set_origin(
            "s1",
            Some(SessionOrigin {
                kind: "vscode".into(),
                id: Some("repo::/p".into()),
                target: None,
            }),
            false,
        );
        assert_eq!(st.origin_of("s1"), None);

        let valid = SessionOrigin {
            kind: "orca".into(),
            id: Some("repo::/p".into()),
            target: Some("ab:cd".into()),
        };
        st.set_origin("s1", Some(valid.clone()), false);
        assert_eq!(st.origin_of("s1"), Some(&valid));
        st.set_origin(
            "s1",
            Some(SessionOrigin {
                kind: "orca".into(),
                id: None,
                target: Some("Z".into()),
            }),
            false,
        );
        assert_eq!(st.origin_of("s1"), Some(&valid));
        st.set_origin(
            "s1",
            Some(SessionOrigin {
                kind: "orca".into(),
                id: Some("a\nb".into()),
                target: None,
            }),
            true,
        );
        assert_eq!(st.origin_of("s1"), None);
    }

    #[test]
    fn origin_never_reaches_the_snapshot() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, t0);
        let before = st.snapshot();
        st.set_origin(
            "s1",
            Some(SessionOrigin {
                kind: "orca".into(),
                id: Some("secret-repo::/home/owner/path".into()),
                target: Some("ab:cd".into()),
            }),
            false,
        );
        assert!(st.origin_of("s1").is_some());
        let snapshot = st.snapshot();
        assert_eq!(snapshot, before);
        let text = serde_json::to_string(&snapshot).unwrap();
        assert!(!text.contains("origin"), "{text}");
        assert!(!text.contains("secret-repo"), "{text}");
        assert!(!text.contains("/home/owner/path"), "{text}");
        assert!(!text.contains("ab:cd"), "{text}");
    }

    /// Ids as opencode makes them: `ses_`, a shared timestamp and a random tail.
    #[test]
    fn opencode_names_differ_by_the_end_of_the_id() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        let add = |st: &mut State, id: &str| {
            st.touch_session_with_agent(
                Agent::Opencode,
                id,
                "/home/u/proj",
                "Stop",
                None,
                None,
                t0,
                None,
            );
        };
        let name = |st: &State, id: &str| st.display_name(&format!("opencode:{id}"));
        let first = "ses_d59fee778ffeC2kashf2c5CGnB";
        let second = "ses_d59febd32ffeK3mtBkm7OCNSFu";
        add(&mut st, first);
        assert_eq!(name(&st, first), "proj", "no collision, no suffix");
        add(&mut st, second);
        assert_eq!(name(&st, first), "proj (CGnB)");
        assert_eq!(name(&st, second), "proj (NSFu)");

        // A third one ending like the first: those two show 6.
        let third = "ses_d59fa804cffe5LJsNzDwWz7CGnB";
        add(&mut st, third);
        assert_eq!(name(&st, first), "proj (c5CGnB)");
        assert_eq!(name(&st, third), "proj (z7CGnB)");
        assert_eq!(name(&st, second), "proj (NSFu)");
    }

    #[test]
    fn only_the_last_ended_turns_of_a_session_are_kept() {
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "Stop", None, None, Instant::now());
        for turn in 0..=ENDED_TURNS {
            st.end_turn("s1", &turn.to_string());
        }
        assert!(!st.turn_ended("s1", "0"));
        assert!(st.turn_ended("s1", "1"));
        assert!(st.turn_ended("s1", &ENDED_TURNS.to_string()));
        assert!(!st.turn_ended("s2", "1"));
        assert_eq!(st.session("s1").unwrap().ended_turns.len(), ENDED_TURNS);
    }

    #[test]
    fn early_click_for_an_action_not_offered_is_dropped_when_linked() {
        let t0 = Instant::now();
        let mut st = State::new(HOUR);
        st.touch_session("s1", "/p/a", "PermissionRequest", None, None, t0);
        let (id, mut rx) = st.add_pending("s1", "Bash", "ls", t0);
        st.set_notification_actions(id, vec!["deny".to_string()]);
        // A click on Approve arrives before notification 7 is linked to `id`.
        st.note_early(7, Resolution::Approve, t0);
        st.set_notif_id(id, 7, t0);
        assert!(
            rx.try_recv().is_err(),
            "an early action the notification did not offer must not resolve"
        );
        assert!(st.resolve(id, Resolution::Deny));
        assert_eq!(rx.try_recv().unwrap(), Resolution::Deny);
    }
}
