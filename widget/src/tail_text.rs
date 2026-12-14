//! Two-line session excerpt (AJU-02).
//!
//! `GtkLabel` cannot do this: with several lines Pango only ellipsizes the last
//! one, so a label would show the start of the text and cut the end. The owner
//! reads what the session answered last (AD-041), so this widget measures with a
//! `PangoLayout` on the width it is given, asks [`crate::tail::fit`] for the end
//! that fits and draws that.
//!
//! The quotes stay outside the cut, as the card always drew them and the mockup
//! shows (`"…final."`): they are part of what the layout measures, so a quote
//! never pushes the text past the card.

use crate::tail;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use std::cell::RefCell;

/// The excerpt shown, at most this many lines.
const MAX_LINES: i32 = 2;

/// Wraps `text` in the card's quotes.
fn quoted(fitted: &str) -> String {
    format!("\"{fitted}\"")
}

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
            // Two lines whatever the width (AD-045), so the height no longer
            // varies with it and `ConstantSize` would say the same. It stays
            // `HeightForWidth` because `design.md` names that mode.
            gtk4::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk4::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            // Never widens the window: the width comes from the card.
            if orientation == gtk4::Orientation::Horizontal {
                return (0, 0, -1, -1);
            }
            let widget = self.obj();
            let text = self.text.borrow().clone();
            let layout = widget.create_pango_layout(None);
            prepare(&layout, &quoted(&text), for_size);
            let line = line_height(&layout);
            // Always two lines, even for a short text (AD-045): a card with one
            // line of output came out 19 px shorter than its neighbours, which
            // left the list ragged. The viewport allocates its child by the
            // minimum, so this is also what keeps a second line from painting
            // over the next widget.
            let needed = line * MAX_LINES;
            (needed, needed, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            let widget = self.obj();
            let text = self.text.borrow().clone();
            let layout = widget.create_pango_layout(None);
            let width = widget.width();
            // The cut is on the text, and the quotes wrap the result: `"…final."`
            // The quotes are measured too, so they never push past the card.
            let fitted = tail::fit(&text, |candidate| {
                prepare(&layout, &quoted(candidate), width);
                layout.line_count() <= MAX_LINES
            });
            prepare(&layout, &quoted(&fitted), width);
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

/// Lays `text` out at `width`, wrapping between characters when a single word
/// does not fit. The default (`Word`) left a long path or URL on one line, past
/// the card edge (AJU-02 AC 6 and 10).
fn prepare(layout: &pango::Layout, text: &str, width: i32) {
    layout.set_text(text);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_width(width.max(0) * pango::SCALE);
}

/// One line of this text in pixels, from the layout's own font. Pango reports
/// in device units scaled by `PANGO_SCALE`; GTK measures in pixels.
fn line_height(layout: &pango::Layout) -> i32 {
    let metrics = layout.context().metrics(None, None);
    (metrics.height() / pango::SCALE).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quotes_wrap_the_text() {
        assert_eq!(quoted("…final."), "\"…final.\"");
        assert_eq!(quoted(""), "\"\"");
    }

    /// Host test: needs a display, like the other `--ignored` tests here.
    ///
    /// A viewport allocates its child by the minimum, so a minimum of one line
    /// made the second line paint over the next widget. This measures the
    /// minimum at a narrow width and demands the two lines it draws.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn the_minimum_height_is_the_two_lines_it_draws() {
        // Runs on the shared GTK thread: two GTK tests in one binary would
        // otherwise collide (see `crate::gtk_test`).
        crate::gtk_test::with_gtk(move || {
            let text = "Atualizei o guia de instalação e revisei os links quebrados do site";
            let widget = TailText::new(text, "dim-label");
            let (min, natural, _, _) = widget.measure(gtk4::Orientation::Vertical, 200);
            assert!(min > 0, "the minimum is a real height: {min}");
            assert_eq!(
                min, natural,
                "the minimum is what it draws: {min} vs {natural}"
            );

            let layout = widget.create_pango_layout(None);
            prepare(&layout, &quoted(text), 200);
            let line = line_height(&layout);
            assert_eq!(
                min,
                line * 2,
                "at 200 px this text needs two lines, and both are allocated"
            );
        });
    }

    /// Host test: a short text still reserves the two lines, so a card with one
    /// line of output is the same height as its neighbours (AD-045). Before
    /// this, the card came out 19 px shorter, which left the list ragged.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn a_short_text_still_reserves_two_lines() {
        crate::gtk_test::with_gtk(move || {
            let text = "NO_REPLY";
            let widget = TailText::new(text, "dim-label");
            let (min, natural, _, _) = widget.measure(gtk4::Orientation::Vertical, 200);
            assert!(min > 0, "the minimum is a real height: {min}");
            assert_eq!(min, natural, "the minimum is what it allocates");

            let layout = widget.create_pango_layout(None);
            prepare(&layout, &quoted(text), 200);
            let line = line_height(&layout);
            assert_eq!(
                layout.line_count(),
                1,
                "the text itself fits one line: {text}"
            );
            assert_eq!(
                min,
                line * 2,
                "and the card still reserves two, so the height does not change"
            );

            // The same text at a wide width does not grow either.
            let (wide_min, _, _, _) = widget.measure(gtk4::Orientation::Vertical, 600);
            assert_eq!(
                wide_min, min,
                "the reserved height does not depend on width"
            );
        });
    }

    /// Host test: a 200-character run with no space must wrap inside the width
    /// and stay within two lines (AJU-02 AC 6 and 10). With the default `Word`
    /// wrap it stayed on one line and drew past the card edge.
    #[test]
    #[ignore = "needs a display; run with --ignored on the host"]
    fn a_long_word_wraps_inside_the_width() {
        crate::gtk_test::with_gtk(move || {
            let width = 200;
            let text = "a".repeat(200);
            let widget = TailText::new(&text, "dim-label");
            let (min, _, _, _) = widget.measure(gtk4::Orientation::Vertical, width);

            let layout = widget.create_pango_layout(None);
            prepare(&layout, &quoted(&text), width);
            assert!(
                layout.line_count() > 1,
                "a 200-character word wraps instead of overflowing: {}",
                layout.line_count()
            );

            // What the snapshot draws: at most two lines, inside the width.
            let fitted = tail::fit(&text, |candidate| {
                prepare(&layout, &quoted(candidate), width);
                layout.line_count() <= MAX_LINES
            });
            prepare(&layout, &quoted(&fitted), width);
            assert!(
                layout.line_count() <= MAX_LINES,
                "the drawn text stays within two lines: {}",
                layout.line_count()
            );
            let (ink, _) = layout.pixel_size();
            assert!(
                ink <= width,
                "the drawn text stays inside {width} px, not {ink}"
            );
            assert!(min > 0, "the minimum covers the first line: {min}");
        });
    }
}
