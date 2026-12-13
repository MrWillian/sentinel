//! Two-line session excerpt (AJU-02).
//!
//! `GtkLabel` cannot do this: with several lines Pango only ellipsizes the last
//! one, so a label would show the start of the text and cut the end. The owner
//! reads what the session answered last (AD-041), so this widget measures with a
//! `PangoLayout` on the width it is given, asks [`crate::tail::fit`] for the end
//! that fits and draws that.

use crate::tail;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use std::cell::RefCell;

/// The excerpt shown, at most this many lines.
const MAX_LINES: i32 = 2;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct TailText {
        pub text: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TailText {
        const NAME: &'static str = "SentinelTailText";
        type Type = super::TailText;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for TailText {}

    impl WidgetImpl for TailText {
        fn request_mode(&self) -> gtk4::SizeRequestMode {
            // The height depends on the width: two lines here may be one there.
            gtk4::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk4::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            // Never widens the window: the width comes from the card.
            if orientation == gtk4::Orientation::Horizontal {
                return (0, 0, -1, -1);
            }
            let widget = self.obj();
            let text = self.text.borrow().clone();
            let layout = widget.create_pango_layout(Some(&text));
            let line = line_height(&layout);
            let lines = lines_needed(&layout, &text, for_size);
            let needed = line * lines;
            (line, needed, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            let widget = self.obj();
            let text = self.text.borrow().clone();
            let layout = widget.create_pango_layout(Some(&text));
            let width = widget.width();
            let fitted = tail::fit(&text, |candidate| {
                layout.set_text(candidate);
                layout.set_width(width.max(0) * pango::SCALE);
                layout.line_count() <= MAX_LINES
            });
            layout.set_text(&fitted);
            layout.set_width(width.max(0) * pango::SCALE);
            let color = widget.style_context().color();
            snapshot.append_layout(&layout, &color);
        }
    }
}

glib::wrapper! {
    pub struct TailText(ObjectSubclass<imp::TailText>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl TailText {
    /// A plain-text excerpt, never markup (AJU-08), in the given style class
    /// (`dim-label` or `warning`) so the colour follows the card.
    pub fn new(text: &str, class: &str) -> Self {
        let widget: Self = glib::Object::builder().build();
        widget.add_css_class(class);
        widget.set_text(text);
        widget
    }

    /// The full text is the accessible name, not the clipped one: someone using
    /// a screen reader gets the whole excerpt.
    pub fn set_text(&self, text: &str) {
        let mut stored = self.imp().text.borrow_mut();
        if *stored == text {
            return;
        }
        stored.clear();
        stored.push_str(text);
        drop(stored);
        self.update_property(&[gtk4::accessible::Property::Label(text)]);
        self.queue_resize();
        self.queue_draw();
    }

    pub fn text(&self) -> String {
        self.imp().text.borrow().clone()
    }
}

/// One line of this text in pixels, from the layout's own font. Pango reports
/// in device units scaled by `PANGO_SCALE`; GTK measures in pixels.
fn line_height(layout: &pango::Layout) -> i32 {
    let metrics = layout.context().metrics(None, None);
    (metrics.height() / pango::SCALE).max(1)
}

/// How many lines the text takes at `width`, between one and the maximum.
fn lines_needed(layout: &pango::Layout, text: &str, width: i32) -> i32 {
    layout.set_text(text);
    // A width of zero lays out one line per word, so the count there means
    // nothing; one line is the honest answer until there is width.
    if width <= 0 {
        return 1;
    }
    layout.set_width(width * pango::SCALE);
    layout.line_count().clamp(1, MAX_LINES)
}
