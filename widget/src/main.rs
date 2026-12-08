fn main() -> std::process::ExitCode {
    let mode = sentinel_widget::env::prepare();
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--capture") {
        let name = args.next().unwrap_or_default();
        let path = args.next().unwrap_or_default();
        return sentinel_widget::capture::run(&name, &path, mode);
    }
    sentinel_widget::ui::run(mode);
    std::process::ExitCode::SUCCESS
}
