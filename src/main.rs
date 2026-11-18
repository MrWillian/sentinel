use clap::{Parser, Subcommand};
use sentinel::config::{Config, Paths};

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
        Command::Install | Command::Uninstall | Command::Status => {}
    }
}
