//! Window size rules (AJU-06, AJU-07, AJU-10). Pure, so the limits are provable
//! without a display: the widget asks these what to use and draws it.

/// A window size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// The expanded size the widget opens with when nothing is saved (AD-042).
pub const INITIAL: Size = Size {
    width: 340,
    height: 620,
};

/// What the window's own CSS inset takes from the size it is given: 5 px on each
/// side, so `width()`/`height()` and the content child are 10 px smaller than
/// `set_default_size`/`set_size_request`. The expanded capture adds it back to
/// draw the child at its real size (`capture.rs`); `ui.rs` saves the default size
/// for the same reason.
pub const WINDOW_INSET: i32 = 10;

/// The smallest the owner can drag it to: 340 px keeps the header and the card
/// buttons uncut (AD-042; AD-024 had the width).
pub const MIN: Size = Size {
    width: 340,
    height: 360,
};

/// A rectangle in logical pixels, as GDK reports monitors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A monitor as the widget sees it: its work area and its scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub workarea: Rect,
    /// GDK's scale: 2 on a HiDPI screen. The saved `x`/`y` are X11 pixels, so
    /// they have to be divided by this before they are compared to a work area.
    pub scale: f64,
}

/// The size to open or expand with: the saved one, kept inside the minimum and
/// the work area. No saved size, or one that cannot be read, gives [`INITIAL`].
///
/// A work area smaller than the minimum gives the minimum: the window may then
/// hang off the screen, which is better than a card whose buttons are cut.
pub fn clamp_size(saved: Option<Size>, workarea: Rect) -> Size {
    let wanted = saved.unwrap_or(INITIAL);
    Size {
        width: wanted.width.clamp(MIN.width, workarea.width.max(MIN.width)),
        height: wanted
            .height
            .clamp(MIN.height, workarea.height.max(MIN.height)),
    }
}

/// The work area to keep the window inside: the monitor holding the saved
/// point, or the primary one when no monitor holds it.
///
/// `origin` is the saved `x`/`y` in X11 pixels; each monitor's work area is in
/// logical pixels, so the point is divided by the monitor's scale before the
/// comparison. A point outside every monitor (a screen unplugged since the last
/// run) falls back to the primary.
pub fn pick_workarea(origin: (i32, i32), monitors: &[Monitor], primary: Rect) -> Rect {
    let (x, y) = origin;
    monitors
        .iter()
        .find(|monitor| holds(monitor, x, y))
        .map(|monitor| monitor.workarea)
        .unwrap_or(primary)
}

fn holds(monitor: &Monitor, x: i32, y: i32) -> bool {
    let scale = if monitor.scale > 0.0 {
        monitor.scale
    } else {
        1.0
    };
    let logical_x = (f64::from(x) / scale).floor() as i32;
    let logical_y = (f64::from(y) / scale).floor() as i32;
    let area = monitor.workarea;
    logical_x >= area.x
        && logical_x < area.x + area.width
        && logical_y >= area.y
        && logical_y < area.y + area.height
}

/// Where a window of `size` has to sit to be whole inside `workarea`, as close
/// to `origin` as that allows (AD-075). `origin` and the result are X11 pixels;
/// `size` and `workarea` are logical, so `scale` converts them. A window larger
/// than the work area starts at its top left.
pub fn keep_inside(origin: (i32, i32), size: Size, workarea: Rect, scale: i32) -> (i32, i32) {
    let axis = |at: i32, start: i32, room: i32, length: i32| {
        let low = start * scale;
        at.min((start + room - length) * scale).max(low)
    };
    (
        axis(origin.0, workarea.x, workarea.width, size.width),
        axis(origin.1, workarea.y, workarea.height, size.height),
    )
}

/// The position to save and to ask for: `(0, 0)` means "nothing saved"
/// (`x11::position_needs_restore`, `X11::place`), so a window at that corner is
/// kept one pixel below it.
pub fn remembered(at: (i32, i32)) -> (i32, i32) {
    if at == (0, 0) {
        (0, 1)
    } else {
        at
    }
}

/// An expand that had to move the window to fit (AD-075): where the pill was,
/// and where and how large the window was then put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    pub pill: (i32, i32),
    pub window: (i32, i32),
    pub size: Size,
}

impl Shift {
    /// Where the collapsing pill returns to, or `None` when the owner moved or
    /// resized the expanded window, which then decides where the pill goes.
    pub fn back(self, at: (i32, i32), size: Size) -> Option<(i32, i32)> {
        (at == self.window && size == self.size).then_some(self.pill)
    }
}

/// Whether the owner can drag the window's edges: only unpinned and expanded
/// (AJU-06 AC 3). Pinned locks the size with the position (AD-029), and the pill
/// takes its own size from its text (AD-036).
pub fn resizable(pinned: bool, collapsed: bool) -> bool {
    !pinned && !collapsed
}

/// Whether the window has to be resized for this paint.
///
/// The window is resized when the mode flips (recolhido ↔ expandido), and when
/// the pill's own size changes (AD-036: the pill follows its text). A redraw
/// that changes neither must not touch the window: `resize` unlocks it for
/// 50 ms each time, and the window manager can widen it in that gap.
///
/// `last_pill` is what the window was last sized for, and it is only
/// meaningful while collapsed: coming back from the expanded mode there is no
/// pill size to compare with, and the window has to be sized again even when
/// the pill text is the same as last time.
pub fn needs_resize(mode_changed: bool, last_pill: Option<(i32, i32)>, pill: (i32, i32)) -> bool {
    mode_changed || last_pill != Some(pill)
}

/// The margin, in logical pixels, that belongs to the resize gesture rather
/// than to whatever is under it. The content keeps this much clear on all four
/// sides (see `style.css`), so no button sits inside it (C36).
pub const EDGE: f64 = 8.0;

/// The edge or corner a press at `(x, y)` grabs, or `None` when it starts
/// inside the content and belongs to a widget there.
///
/// The corners win over the edges: a press in the bottom-right 8 px square
/// resizes both axes, which is what the pointer expects.
pub fn edge_at(width: f64, height: f64, x: f64, y: f64) -> Option<gtk4::gdk::SurfaceEdge> {
    use gtk4::gdk::SurfaceEdge;
    let left = x < EDGE;
    let right = x > width - EDGE;
    let top = y < EDGE;
    let bottom = y > height - EDGE;
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(SurfaceEdge::NorthWest),
        (_, true, true, _) => Some(SurfaceEdge::NorthEast),
        (true, _, _, true) => Some(SurfaceEdge::SouthWest),
        (_, true, _, true) => Some(SurfaceEdge::SouthEast),
        (true, _, _, _) => Some(SurfaceEdge::West),
        (_, true, _, _) => Some(SurfaceEdge::East),
        (_, _, true, _) => Some(SurfaceEdge::North),
        (_, _, _, true) => Some(SurfaceEdge::South),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: i32, height: i32) -> Rect {
        Rect {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    fn size(width: i32, height: i32) -> Size {
        Size { width, height }
    }

    #[test]
    fn no_saved_size_is_the_initial_size() {
        assert_eq!(clamp_size(None, area(1920, 1080)), INITIAL);
        assert_eq!(INITIAL, size(340, 620), "AD-042 keeps 340 x 620");
    }

    #[test]
    fn a_saved_size_inside_the_limits_is_kept() {
        assert_eq!(
            clamp_size(Some(size(500, 800)), area(1920, 1080)),
            size(500, 800)
        );
    }

    #[test]
    fn below_the_minimum_stops_at_the_minimum() {
        assert_eq!(
            clamp_size(Some(size(100, 50)), area(1920, 1080)),
            MIN,
            "AJU-10: never narrower than 340 x 360"
        );
    }

    #[test]
    fn above_the_work_area_stops_at_the_work_area() {
        assert_eq!(
            clamp_size(Some(size(5000, 5000)), area(1920, 1040)),
            size(1920, 1040)
        );
    }

    #[test]
    fn a_work_area_smaller_than_the_minimum_gives_the_minimum() {
        // Better to hang off a tiny screen than to cut the buttons (AJU-10).
        assert_eq!(clamp_size(Some(size(200, 200)), area(300, 300)), MIN);
        // Even the initial size cannot fit a 300 x 300 screen: the height has
        // nowhere to go, so it stops at the minimum too.
        assert_eq!(clamp_size(None, area(300, 300)), MIN);
        // Room for the width but not the height keeps each axis on its own.
        assert_eq!(clamp_size(None, area(1920, 300)), size(340, 360));
    }

    #[test]
    fn saved_size_is_clamped_to_the_work_area() {
        // The case AJU-07 AC 11 names: a size saved on a big screen, opened on
        // a smaller one, is cut to the smaller work area.
        let small = Rect {
            x: 0,
            y: 0,
            width: 1366,
            height: 728,
        };
        assert_eq!(clamp_size(Some(size(1920, 1040)), small), size(1366, 728));
    }

    #[test]
    fn the_work_area_is_the_monitor_of_the_point() {
        let left = Monitor {
            workarea: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            scale: 1.0,
        };
        let right = Monitor {
            workarea: Rect {
                x: 1920,
                y: 0,
                width: 1280,
                height: 1000,
            },
            scale: 1.0,
        };
        let primary = left.workarea;
        assert_eq!(
            pick_workarea((2500, 300), &[left, right], primary),
            right.workarea,
            "the second monitor holds the point"
        );
        assert_eq!(
            pick_workarea((100, 100), &[left, right], primary),
            left.workarea
        );
    }

    #[test]
    fn a_point_outside_every_monitor_uses_the_primary() {
        let monitor = Monitor {
            workarea: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            scale: 1.0,
        };
        let primary = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 720,
        };
        assert_eq!(
            pick_workarea((9000, 9000), &[monitor], primary),
            primary,
            "a screen unplugged since the last run"
        );
    }

    #[test]
    fn the_point_is_divided_by_the_monitor_scale() {
        // A 2x screen: X11 pixel 3000 is logical pixel 1500, which the same
        // logical work area holds, so the monitor matches.
        let hidpi = Monitor {
            workarea: Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1040,
            },
            scale: 2.0,
        };
        let primary = Rect {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        assert_eq!(
            pick_workarea((3000, 800), &[hidpi], primary),
            hidpi.workarea
        );
        // The same X11 point would be outside a 1x monitor of the same size.
        let plain = Monitor {
            workarea: hidpi.workarea,
            scale: 1.0,
        };
        assert_eq!(pick_workarea((3000, 800), &[plain], primary), primary);
    }

    #[test]
    fn the_window_is_resized_on_a_mode_change_or_a_pill_change() {
        let pill = (150, 40);
        // Collapse -> expand -> collapse with the same pill: the mode changed,
        // so the window must be sized back to the pill. This is the case that
        // broke: `last_pill` still held the same size and nothing resized.
        assert!(needs_resize(true, Some(pill), pill));
        // A redraw with neither change leaves the window alone.
        assert!(!needs_resize(false, Some(pill), pill));
        // The pill text changed while collapsed: resize.
        assert!(needs_resize(false, Some(pill), (200, 40)));
        // First collapse, nothing sized for a pill yet: resize.
        assert!(needs_resize(false, None, pill));
    }

    #[test]
    fn an_expanding_window_is_kept_whole_inside_the_work_area() {
        let area = Rect {
            x: 0,
            y: 32,
            width: 1280,
            height: 944,
        };
        let at = |origin| keep_inside(origin, INITIAL, area, 1);
        assert_eq!(at((500, 200)), (500, 200), "already inside");
        assert_eq!(at((-20, 0)), (0, 32), "past the top left");
        assert_eq!(at((1233, 200)), (940, 200), "past the right");
        assert_eq!(at((500, 965)), (500, 356), "past the bottom");
        assert_eq!(at((1233, 965)), (940, 356), "past the corner");
    }

    #[test]
    fn keeping_inside_follows_the_scale_and_a_second_monitor() {
        let area = Rect {
            x: 960,
            y: 0,
            width: 960,
            height: 1080,
        };
        assert_eq!(keep_inside((3800, 2000), INITIAL, area, 2), (3160, 920));
        let small = Rect {
            height: 500,
            ..area
        };
        assert_eq!(keep_inside((1000, 300), INITIAL, small, 1), (1000, 0));
    }

    #[test]
    fn a_pill_at_any_corner_returns_to_it_after_each_of_two_cycles() {
        let area = Rect {
            x: 0,
            y: 32,
            width: 1280,
            height: 944,
        };
        for corner in [(0, 32), (1233, 32), (0, 965), (1233, 965)] {
            let mut pill = corner;
            for _ in 0..2 {
                let window = remembered(keep_inside(pill, INITIAL, area, 1));
                let shift = Shift {
                    pill,
                    window,
                    size: INITIAL,
                };
                pill = shift.back(window, INITIAL).expect("nothing was touched");
                assert_eq!(pill, corner);
            }
        }
    }

    #[test]
    fn a_window_moved_or_resized_while_expanded_does_not_send_the_pill_back() {
        let shift = Shift {
            pill: (1233, 965),
            window: (940, 356),
            size: INITIAL,
        };
        assert_eq!(shift.back((940, 356), INITIAL), Some((1233, 965)));
        assert_eq!(shift.back((941, 356), INITIAL), None, "moved");
        assert_eq!(shift.back((940, 356), MIN), None, "resized");
    }

    #[test]
    fn a_window_kept_at_the_screen_corner_is_not_nothing_saved() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 1280,
            height: 1024,
        };
        let target = keep_inside((-20, -5), INITIAL, area, 1);
        assert_eq!(target, (0, 0));
        assert_eq!(remembered(target), (0, 1));
        assert_eq!(remembered((0, 300)), (0, 300));
    }

    #[test]
    fn resizable_only_when_unpinned_and_expanded() {
        // AJU-06 AC 3: the four combinations.
        assert!(resizable(false, false), "unpinned and expanded");
        assert!(!resizable(true, false), "pinned locks the size");
        assert!(!resizable(false, true), "the pill sizes itself (AD-036)");
        assert!(!resizable(true, true));
    }

    #[test]
    fn the_edges_and_corners_are_the_outer_margin() {
        use gtk4::gdk::SurfaceEdge;
        let (w, h) = (400.0, 600.0);
        // Inside the content: no resize, the widget under the pointer keeps it.
        assert_eq!(edge_at(w, h, 200.0, 300.0), None);
        assert_eq!(edge_at(w, h, 20.0, 20.0), None);
        // Just outside it, the four edges.
        assert_eq!(edge_at(w, h, 3.0, 300.0), Some(SurfaceEdge::West));
        assert_eq!(edge_at(w, h, 397.0, 300.0), Some(SurfaceEdge::East));
        assert_eq!(edge_at(w, h, 200.0, 3.0), Some(SurfaceEdge::North));
        assert_eq!(edge_at(w, h, 200.0, 597.0), Some(SurfaceEdge::South));
        // The corners win over the edges.
        assert_eq!(edge_at(w, h, 3.0, 3.0), Some(SurfaceEdge::NorthWest));
        assert_eq!(edge_at(w, h, 397.0, 3.0), Some(SurfaceEdge::NorthEast));
        assert_eq!(edge_at(w, h, 3.0, 597.0), Some(SurfaceEdge::SouthWest));
        assert_eq!(edge_at(w, h, 397.0, 597.0), Some(SurfaceEdge::SouthEast));
    }
}
