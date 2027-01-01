//! What changes from one agent to the next (design: agent).

/// The agent a session belongs to. A body without the field is `claude`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Agent {
    #[default]
    Claude,
    Opencode,
    Cursor,
    Grok,
}

/// An argument of `/proc/<pid>/cmdline` that identifies the Cursor CLI: the
/// install folder and the script, with the version folder between (AD-065).
const CURSOR_MARKER: (&str, &str) = ("/cursor-agent/versions/", "/index.js");

impl Agent {
    pub const ALL: [Agent; 4] = [Agent::Claude, Agent::Opencode, Agent::Cursor, Agent::Grok];

    /// `None` for any other name. `opencode2` is not one: it is a `comm` of opencode.
    pub fn from_wire(name: &str) -> Option<Agent> {
        Agent::ALL.into_iter().find(|agent| agent.wire() == name)
    }

    pub fn wire(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Opencode => "opencode",
            Agent::Cursor => "cursor",
            Agent::Grok => "grok",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Agent::Claude => "Claude",
            Agent::Opencode => "opencode",
            Agent::Cursor => "Cursor",
            Agent::Grok => "Grok",
        }
    }

    /// The `/proc/<pid>/comm` names of the agent's process, measured in the spike.
    /// Empty for the Cursor, whose `comm` is `MainThread` like any Node program,
    /// and for the Grok, whose `comm` is the name of the link that started it.
    pub fn comms(self) -> &'static [&'static str] {
        match self {
            Agent::Claude => &["claude"],
            Agent::Opencode => &["opencode", "opencode2", "opencode.exe"],
            Agent::Cursor | Agent::Grok => &[],
        }
    }

    /// For an agent `comm` cannot identify: the start and the end that one
    /// argument of its command line has, around the version folder.
    pub fn cmdline_marker(self) -> Option<(&'static str, &'static str)> {
        match self {
            Agent::Cursor => Some(CURSOR_MARKER),
            Agent::Claude | Agent::Opencode | Agent::Grok => None,
        }
    }

    /// The command that resumes the conversation `session_id`.
    pub fn resume_command(self, session_id: &str) -> [String; 3] {
        let (program, flag) = match self {
            Agent::Claude => ("claude", "--resume"),
            Agent::Opencode => ("opencode", "-s"),
            Agent::Cursor => ("agent", "--resume"),
            Agent::Grok => ("grok", "--resume"),
        };
        [program.into(), flag.into(), session_id.into()]
    }

    /// Whether a decision taken outside the agent's terminal reaches it.
    pub fn can_decide(self) -> bool {
        !matches!(self, Agent::Cursor | Agent::Grok)
    }

    /// Why the agent is only observed, in plain words.
    pub fn observe_reason(self) -> Option<&'static str> {
        match self {
            Agent::Claude | Agent::Opencode => None,
            Agent::Cursor => Some("o Cursor não avisa o Sentinel quando pede permissão"),
            Agent::Grok => {
                Some("o Sentinel só observa o Grok; a permissão é respondida no terminal")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_round_trip() {
        for (agent, wire, label) in [
            (Agent::Claude, "claude", "Claude"),
            (Agent::Opencode, "opencode", "opencode"),
            (Agent::Cursor, "cursor", "Cursor"),
        ] {
            assert_eq!(agent.wire(), wire);
            assert_eq!(agent.label(), label);
            assert_eq!(Agent::from_wire(wire), Some(agent));
        }
        for unknown in ["opencode2", "Claude", "outro-agente", ""] {
            assert_eq!(Agent::from_wire(unknown), None, "{unknown:?}");
        }
        assert_eq!(Agent::default(), Agent::Claude);
    }

    #[test]
    fn only_cursor_cannot_decide() {
        assert!(Agent::Claude.can_decide());
        assert!(Agent::Opencode.can_decide());
        assert!(!Agent::Cursor.can_decide());
        assert_eq!(Agent::Claude.observe_reason(), None);
        assert_eq!(Agent::Opencode.observe_reason(), None);
        assert_eq!(
            Agent::Cursor.observe_reason(),
            Some("o Cursor não avisa o Sentinel quando pede permissão")
        );
    }

    #[test]
    fn grok_has_its_own_wire_and_label() {
        assert_eq!(Agent::from_wire("grok"), Some(Agent::Grok));
        assert_eq!(Agent::Grok.wire(), "grok");
        assert_eq!(Agent::Grok.label(), "Grok");
        assert!(!Agent::Grok.can_decide());
        assert_eq!(
            Agent::Grok.observe_reason(),
            Some("o Sentinel só observa o Grok; a permissão é respondida no terminal")
        );
        assert_eq!(Agent::Grok.resume_command("d"), ["grok", "--resume", "d"]);
    }

    #[test]
    fn comm_names_follow_the_spike() {
        assert_eq!(Agent::Claude.comms(), ["claude"]);
        assert_eq!(
            Agent::Opencode.comms(),
            ["opencode", "opencode2", "opencode.exe"]
        );
        assert!(Agent::Cursor.comms().is_empty());
        assert_eq!(
            Agent::Cursor.cmdline_marker(),
            Some(("/cursor-agent/versions/", "/index.js"))
        );
        assert_eq!(Agent::Opencode.cmdline_marker(), None);
        assert_eq!(
            Agent::Claude.resume_command("a"),
            ["claude", "--resume", "a"]
        );
        assert_eq!(Agent::Opencode.resume_command("b"), ["opencode", "-s", "b"]);
        assert_eq!(
            Agent::Cursor.resume_command("c"),
            ["agent", "--resume", "c"]
        );
    }
}
