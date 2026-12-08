//! Baseline for the performance spike: the smallest GTK4 + libadwaita window the
//! widget could be. Same crate features and `GDK_BACKEND=x11` as `sentinel-widget`,
//! one 310x420 window (the size `sentinel-widget` maps at, so the render surfaces match) with one label, no daemon, no timers.
//!
//! The size comes from `SENTINEL_MINIMAL_SIZE=WxH` (default 310x420).
//!
//! Prints `scale=<factor>` and `renderer=<GObject type>` to stderr once the window is
//! mapped, for `dev/perf/measure.sh` (this GTK build has no `GSK_DEBUG=renderer`).

use gtk4::prelude::*;

/// `SENTINEL_MINIMAL_SIZE=WxH` (for example `340x620`, the redesign's size); 310x420 otherwise.
fn window_size() -> (i32, i32) {
    std::env::var("SENTINEL_MINIMAL_SIZE")
        .ok()
        .and_then(|v| {
            let (w, h) = v.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((310, 420))
}

fn main() {
    std::env::set_var("GDK_BACKEND", "x11");
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.WidgetMinimal")
        .build();
    app.connect_activate(|app| {
        let (width, height) = window_size();
        let label = gtk4::Label::new(Some("sentinel minimal"));
        let window = libadwaita::ApplicationWindow::builder()
            .application(app)
            .decorated(false)
            .default_width(width)
            .default_height(height)
            .content(&label)
            .build();
        window.connect_map(|w| {
            eprintln!("scale={}", w.scale_factor());
            if let Some(renderer) = w.renderer() {
                eprintln!("renderer={}", renderer.type_().name());
            }
        });
        window.present();
    });
    app.run();
}
