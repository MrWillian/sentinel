use clap::{Parser, Subcommand, ValueEnum};
use sentinel::agent::Agent;
use sentinel::config::{Config, Paths};
use sentinel::installer::{self, RealSystem};

#[derive(Parser)]
#[command(
    name = "sentinel",
    version,
    about = "Desktop notifier for Claude Code agents"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum HookAgent {
    Claude,
    Cursor,
}

#[derive(Subcommand)]
enum Command {
    /// Run the local daemon
    Daemon,
    /// Bridge an agent hook to the daemon
    Hook {
        /// Agent whose hook payload is on stdin
        #[arg(long, value_enum, default_value = "claude")]
        agent: HookAgent,
    },
    /// Install Sentinel hooks into Claude Code settings
    Install,
    /// Remove Sentinel hooks from Claude Code settings
    Uninstall,
    /// List sessions and pending requests
    Status,
    /// Show the installed version and the latest release
    Version,
    /// Update Sentinel to the latest release, or install a given one
    Update {
        /// Only say whether a newer release exists; change nothing
        #[arg(long)]
        check: bool,
        /// Install this release (vX.Y.Z), older ones included
        #[arg(long, conflicts_with = "check", value_name = "vX.Y.Z")]
        version: Option<String>,
    },
}

fn main() {
    match Cli::parse().command {
        Command::Daemon => std::process::exit(sentinel::daemon::run()),
        Command::Hook { agent } => {
            let paths = Paths::from_env();
            let cfg = Config::load(&paths);
            let agent = match agent {
                HookAgent::Claude => Agent::Claude,
                HookAgent::Cursor => Agent::Cursor,
            };
            std::process::exit(sentinel::hook::run_agent(
                agent,
                std::io::stdin().lock(),
                std::io::stdout().lock(),
                &paths,
                &cfg,
            ))
        }
        Command::Install => {
            let paths = Paths::from_env();
            let cfg = Config::load(&paths);
            let exe = std::env::current_exe()
                .and_then(|p| p.canonicalize())
                .unwrap_or_else(|_| "sentinel".into());
            finish(
                "install",
                installer::install(&paths, &cfg, &exe, &RealSystem),
                "Hooks do Sentinel instalados em",
            )
        }
        Command::Uninstall => finish(
            "uninstall",
            installer::uninstall(&Paths::from_env(), &RealSystem),
            "Hooks do Sentinel removidos de",
        ),
        Command::Version => std::process::exit(sentinel::version::run(
            sentinel::version::API_BASE,
            std::env::var("GITHUB_TOKEN").ok().as_deref(),
            sentinel::version::TIMEOUT,
            std::io::stdout().lock(),
        )),
        Command::Update { check, version } => {
            let interrupted = sentinel::update::signals::install();
            std::process::exit(sentinel::update::run(
                &sentinel::update::Options { check, version },
                &sentinel::update::Env::from_process(),
                &Paths::from_env(),
                &RealSystem,
                interrupted,
                &mut std::io::stdout().lock(),
                &mut std::io::stderr().lock(),
            ))
        }
        Command::Status => {
            let paths = Paths::from_env();
            let cfg = Config::load(&paths);
            std::process::exit(sentinel::status::run(
                &paths,
                &cfg,
                std::io::stdout().lock(),
            ))
        }
    }
}

/// Prints the installer report and exits: 0 on success, 1 on error.
fn finish(cmd: &str, result: Result<installer::Report, String>, done: &str) {
    match result {
        Ok(report) => {
            for w in &report.warnings {
                eprintln!("aviso: {w}");
            }
            if let Some(b) = &report.backup {
                println!("Backup: {}", b.display());
            }
            if let Some(b) = &report.binary {
                println!("Binário: {}", b.display());
            }
            if let Some(w) = &report.widget_started {
                println!("Widget aberto: {}", w.display());
            }
            println!("{done} {}", report.settings.display());
        }
        Err(e) => {
            eprintln!("sentinel {cmd}: {e}");
            std::process::exit(1);
        }
    }
}
