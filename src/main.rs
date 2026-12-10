use clap::{Parser, Subcommand};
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

#[derive(Subcommand)]
enum Command {
    /// Run the local daemon
    Daemon,
    /// Bridge a Claude Code hook to the daemon
    Hook,
    /// Install Sentinel hooks into Claude Code settings
    Install,
    /// Remove Sentinel hooks from Claude Code settings
    Uninstall,
    /// List sessions and pending requests
    Status,
}

fn main() {
    match Cli::parse().command {
        Command::Daemon => std::process::exit(sentinel::daemon::run()),
        Command::Hook => {
            let paths = Paths::from_env();
            let cfg = Config::load(&paths);
            std::process::exit(sentinel::hook::run(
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
