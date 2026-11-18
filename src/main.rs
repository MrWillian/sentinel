use clap::{Parser, Subcommand};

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
        Command::Hook | Command::Install | Command::Uninstall | Command::Status => {}
    }
}
