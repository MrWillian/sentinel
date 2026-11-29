use gtk4::prelude::*;
use libadwaita::prelude::*;

fn main() {
    let app = libadwaita::Application::builder()
        .application_id("com.sentinel.Widget")
        .build();
    app.connect_activate(|app| {
        let window = libadwaita::ApplicationWindow::builder()
            .application(app)
            .decorated(false)
            .default_width(310)
            .default_height(48)
            .build();
        // The whole surface is the drag handle: there is no title bar.
        window.set_content(Some(&gtk4::WindowHandle::new()));
        window.present();
    });
    app.run();
}
