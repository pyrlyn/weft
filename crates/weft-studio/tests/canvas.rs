//! Frames, the view, rulers and keyboard selection over the element tree. No Slint: a point hits
//! a frame, focus walks diagnostic paths, and a ruler is ticks from the pan and zoom.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use weft_studio::{Axis, Canvas, CanvasError, EditorError, Focus, FrameGeom, Tick};

const LOGIN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../corpus/login/screen.weft"
);
const MENU: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/menu/screen.weft");

fn near(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-9, "{left} != {right}");
}

fn assert_ticks(ticks: &[Tick], expected: &[(f64, &str)]) {
    assert_eq!(ticks.len(), expected.len());
    for (tick, (screen, label)) in ticks.iter().zip(expected) {
        near(tick.screen, *screen);
        assert_eq!(tick.label, *label);
    }
}

fn login_paths() -> Vec<&'static str> {
    vec![
        "/screen#login",
        "/screen#login/form#form",
        "/screen#login/form#form/heading#title",
        "/screen#login/form#form/stack#fields",
        "/screen#login/form#form/stack#fields/field#email",
        "/screen#login/form#form/stack#fields/field#password",
        "/screen#login/form#form/button#submit",
        "/screen#login/form#form/slot[footer]/link#reset",
        "/screen#login/form#form/slot[footer]/link#signup",
    ]
}

#[test]
fn frames_open_to_the_right_and_a_refused_file_adds_nothing() {
    let mut canvas = Canvas::new();
    assert!(canvas.is_empty());
    let first = canvas.open_frame(LOGIN.as_ref()).unwrap();
    let second = canvas.open_frame(MENU.as_ref()).unwrap();
    assert_eq!((first, second, canvas.len()), (0, 1, 2));
    let (_, geom) = canvas.frame(0).unwrap();
    assert_eq!(
        geom,
        FrameGeom {
            x: 0.0,
            y: 0.0,
            width: 390.0,
            height: 800.0,
        }
    );
    let (path, geom) = canvas.frame(1).unwrap();
    assert_eq!(path, PathBuf::from(MENU));
    assert_eq!(geom.x, 470.0);
    let missing = canvas.open_frame("/no/such/screen.weft".as_ref());
    assert!(matches!(missing, Err(EditorError::Read(_, _))));
    assert_eq!(canvas.len(), 2);
}

#[test]
fn zoom_keeps_the_point_under_the_cursor_and_stays_in_range() {
    let mut canvas = Canvas::new();
    assert!(canvas.zoom_at(2.0, 100.0, 40.0));
    near(canvas.zoom(), 2.0);
    near(canvas.pan().0, 100.0 - 100.0 * 2.0);
    near(canvas.pan().1, 40.0 - 40.0 * 2.0);
    assert!(canvas.zoom_at(100.0, 100.0, 40.0));
    near(canvas.zoom(), 8.0);
    assert!(!canvas.zoom_at(0.0, 0.0, 0.0));
    assert!(!canvas.zoom_at(f64::NAN, 0.0, 0.0));
    near(canvas.zoom(), 8.0);
    assert!(canvas.pan_by(10.0, -4.0));
    near(canvas.pan().0, 100.0 - 100.0 * 8.0 + 10.0);
    assert!(!canvas.pan_by(f64::INFINITY, 0.0));
}

#[test]
fn a_point_hits_the_frontmost_frame_and_misses_the_gap() {
    let mut canvas = Canvas::new();
    canvas.open_frame(LOGIN.as_ref()).unwrap();
    canvas.open_frame(MENU.as_ref()).unwrap();
    assert_eq!(canvas.frame_at(10.0, 10.0), Some(0));
    assert_eq!(canvas.frame_at(400.0, 10.0), None);
    assert_eq!(canvas.frame_at(470.0, 0.0), Some(1));
    assert_eq!(canvas.frame_at(470.0 + 390.0, 0.0), None);
    assert!(canvas.move_frame(1, 100.0, 0.0));
    assert_eq!(canvas.frame_at(150.0, 20.0), Some(1));
    assert!(canvas.pan_by(20.0, 0.0));
    assert_eq!(canvas.frame_at(30.0, 10.0), Some(0));
    assert_eq!(canvas.frame_at(f64::NAN, 0.0), None);
    assert!(!canvas.move_frame(1, f64::NAN, 0.0));
    assert!(!canvas.move_frame(4, 0.0, 0.0));
}

#[test]
fn focus_walks_the_element_tree_and_steps_over_a_slot() {
    let mut canvas = Canvas::new();
    canvas.open_frame(LOGIN.as_ref()).unwrap();
    let paths = canvas.elements(0).unwrap();
    assert_eq!(paths, login_paths());
    assert!(!canvas.select(0, "/screen#login/nope"));
    assert!(canvas.selection().is_none());
    assert!(canvas.focus(Focus::Next));
    assert_eq!(canvas.selection(), Some((0, "/screen#login")));
    assert!(canvas.focus(Focus::Child));
    assert_eq!(canvas.selection(), Some((0, "/screen#login/form#form")));
    assert!(canvas.focus(Focus::Child));
    assert_eq!(
        canvas.selection(),
        Some((0, "/screen#login/form#form/heading#title"))
    );
    assert!(!canvas.focus(Focus::Child));
    assert!(canvas.select(0, "/screen#login/form#form/button#submit"));
    assert!(canvas.focus(Focus::Next));
    assert_eq!(
        canvas.selection(),
        Some((0, "/screen#login/form#form/slot[footer]/link#reset"))
    );
    assert!(canvas.focus(Focus::Parent));
    assert_eq!(canvas.selection(), Some((0, "/screen#login/form#form")));
    assert!(canvas.select(0, "/screen#login"));
    assert!(!canvas.focus(Focus::Parent));
    assert!(canvas.select(0, paths.last().unwrap()));
    assert!(!canvas.focus(Focus::Next));
    assert!(canvas.focus(Focus::Previous));
    assert_eq!(
        canvas.selection(),
        Some((0, "/screen#login/form#form/slot[footer]/link#reset"))
    );
}

#[test]
fn focus_crosses_frames_and_hover_names_an_element() {
    let mut canvas = Canvas::new();
    canvas.open_frame(LOGIN.as_ref()).unwrap();
    canvas.open_frame(MENU.as_ref()).unwrap();
    let last_login = canvas.elements(0).unwrap().pop().unwrap();
    assert!(canvas.select(0, &last_login));
    assert!(canvas.focus(Focus::Next));
    assert_eq!(canvas.selection().unwrap().0, 1);
    assert!(canvas.selection().unwrap().1.starts_with("/screen#"));
    let mut bare = Canvas::new();
    assert!(!bare.focus(Focus::Next));
    assert!(!canvas.hover_at(1, Some("/nope")));
    let menu_root = canvas.elements(1).unwrap().into_iter().next().unwrap();
    assert!(canvas.hover_at(1, Some(&menu_root)));
    assert_eq!(canvas.hover(), Some((1, menu_root.as_str())));
    assert!(canvas.hover_at(1, None));
    assert!(canvas.hover().is_none());
}

#[test]
fn a_ruler_steps_by_fifty_at_zoom_one() {
    let canvas = Canvas::new();
    assert_ticks(
        &canvas.ruler(Axis::Horizontal, 200.0),
        &[
            (0.0, "0"),
            (50.0, "50"),
            (100.0, "100"),
            (150.0, "150"),
            (200.0, "200"),
        ],
    );
}

#[test]
fn a_pan_drops_ruler_ticks_that_leave_the_span() {
    let mut canvas = Canvas::new();
    assert!(canvas.pan_by(25.0, 0.0));
    assert_ticks(
        &canvas.ruler(Axis::Horizontal, 200.0),
        &[(25.0, "0"), (75.0, "50"), (125.0, "100"), (175.0, "150")],
    );
}

#[test]
fn a_ruler_steps_by_twenty_when_zoomed_to_four() {
    let mut canvas = Canvas::new();
    assert!(canvas.zoom_at(4.0, 0.0, 0.0));
    near(canvas.zoom(), 4.0);
    near(canvas.pan().0, 0.0);
    assert_ticks(
        &canvas.ruler(Axis::Horizontal, 200.0),
        &[(0.0, "0"), (80.0, "20"), (160.0, "40")],
    );
}

#[test]
fn a_vertical_ruler_reads_pan_y_and_ignores_pan_x() {
    let unpanned = [
        (0.0, "0"),
        (50.0, "50"),
        (100.0, "100"),
        (150.0, "150"),
        (200.0, "200"),
    ];
    let panned = [(25.0, "0"), (75.0, "50"), (125.0, "100"), (175.0, "150")];
    let mut canvas = Canvas::new();
    assert!(canvas.pan_by(25.0, 0.0));
    assert_ticks(&canvas.ruler(Axis::Vertical, 200.0), &unpanned);
    let mut canvas = Canvas::new();
    assert!(canvas.pan_by(0.0, 25.0));
    assert_ticks(&canvas.ruler(Axis::Vertical, 200.0), &panned);
    assert_ticks(&canvas.ruler(Axis::Horizontal, 200.0), &unpanned);
}

#[test]
fn a_ruler_is_empty_when_the_span_is_not_a_positive_length() {
    let canvas = Canvas::new();
    for span in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -1.0] {
        assert!(canvas.ruler(Axis::Horizontal, span).is_empty());
        assert!(canvas.ruler(Axis::Vertical, span).is_empty());
    }
}

#[test]
fn a_directory_opens_its_screens_in_file_name_order() {
    let dir = std::env::temp_dir().join(format!("weft-studio-open-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("nested.weft")).unwrap();
    assert!(matches!(Canvas::open_dir(&dir), Err(CanvasError::Empty(path)) if path == dir));
    std::fs::copy(MENU, dir.join("b.weft")).unwrap();
    std::fs::copy(LOGIN, dir.join("a.weft")).unwrap();
    std::fs::write(dir.join("notes.txt"), "not a screen").unwrap();
    let opened = Canvas::open_dir(&dir).unwrap().state();
    std::fs::remove_dir_all(&dir).unwrap();
    let titles: Vec<_> = opened
        .frames
        .iter()
        .map(|frame| frame.document.title.as_str())
        .collect();
    assert_eq!(titles, ["a.weft", "b.weft"]);
    assert!(matches!(
        Canvas::open_dir(&dir),
        Err(CanvasError::Editor(EditorError::Read(..)))
    ));
}

#[test]
fn frame_focus_starts_at_an_end_and_stops_at_the_other() {
    let mut canvas = Canvas::new();
    assert!(!canvas.focus(Focus::NextFrame));
    assert!(!canvas.focus(Focus::PreviousFrame));
    canvas.open_frame(LOGIN.as_ref()).unwrap();
    canvas.open_frame(MENU.as_ref()).unwrap();
    assert!(canvas.focus(Focus::PreviousFrame));
    assert_eq!(canvas.selection().unwrap().0, 1);
    assert!(!canvas.focus(Focus::NextFrame));
    canvas.clear_selection();
    assert!(canvas.focus(Focus::NextFrame));
    assert_eq!(canvas.selection(), Some((0, "/screen#login")));
    assert!(canvas.select(0, "/screen#login/form#form"));
    assert!(!canvas.focus(Focus::PreviousFrame));
    assert_eq!(canvas.selection(), Some((0, "/screen#login/form#form")));
}

/// Two frames over the same file, so a reload of one must leave the other alone.
const BEFORE: &str = r#"<screen id="s" weft="0.1" label="S">
  <stack id="top"><text id="a">A</text><text>loose</text></stack>
  <stack id="end"></stack>
</screen>"#;

fn reloading(name: &str, test: impl FnOnce(&std::path::Path, &mut Canvas)) {
    let dir = std::env::temp_dir().join(format!("weft-studio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.weft");
    std::fs::write(&file, BEFORE).unwrap();
    let mut canvas = Canvas::new();
    canvas.open_frame(&file).unwrap();
    canvas.open_frame(&file).unwrap();
    test(&file, &mut canvas);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_reload_finds_the_selected_element_by_its_id() {
    reloading("reload-id", |file, canvas| {
        assert!(canvas.move_frame(0, 7.0, 9.0));
        assert!(canvas.select(0, "/screen#s/stack#top/text#a"));
        assert!(canvas.hover_at(0, Some("/screen#s/stack#end")));
        // The text moves into the other stack, and that stack becomes a section.
        std::fs::write(
            file,
            r#"<screen id="s" weft="0.1" label="S">
  <stack id="top"><text>loose</text></stack>
  <section id="end" label="End"><text id="a">A</text></section>
</screen>"#,
        )
        .unwrap();
        canvas.reload(0).unwrap();
        assert_eq!(
            canvas.selection(),
            Some((0, "/screen#s/section#end/text#a"))
        );
        assert_eq!(canvas.hover(), Some((0, "/screen#s/section#end")));
        let (_, geom) = canvas.frame(0).unwrap();
        assert_eq!((geom.x, geom.y), (7.0, 9.0));
    });
}

#[test]
fn a_reload_clears_a_selection_whose_element_is_gone() {
    reloading("reload-gone", |file, canvas| {
        assert!(canvas.select(0, "/screen#s/stack#top/text#a"));
        assert!(canvas.hover_at(0, Some("/screen#s/stack#top/text[1]")));
        std::fs::write(file, BEFORE.replace(r#"<text id="a">A</text>"#, "<text/>")).unwrap();
        canvas.reload(0).unwrap();
        assert_eq!(canvas.selection(), None);
        // No id to look for, but the path still names a text.
        assert_eq!(canvas.hover(), Some((0, "/screen#s/stack#top/text[1]")));

        // Another element without an id is not the one that is gone.
        std::fs::write(
            file,
            r#"<screen id="s" weft="0.1" label="S"><text>other</text></screen>"#,
        )
        .unwrap();
        canvas.reload(0).unwrap();
        assert_eq!(canvas.hover(), None);
    });
}

#[test]
fn a_reload_touches_one_frame_and_a_refused_one_touches_none() {
    reloading("reload-other", |file, canvas| {
        assert!(canvas.select(1, "/screen#s/stack#top/text#a"));
        std::fs::write(file, r#"<screen id="s" weft="0.1" label="S"/>"#).unwrap();
        canvas.reload(0).unwrap();
        assert_eq!(canvas.elements(0).unwrap(), ["/screen#s"]);
        assert_eq!(canvas.selection(), Some((1, "/screen#s/stack#top/text#a")));

        let before = canvas.elements(1);
        std::fs::write(file, "<screen").unwrap();
        assert!(matches!(
            canvas.reload(1),
            Err(CanvasError::Editor(EditorError::Syntax { .. }))
        ));
        assert!(matches!(canvas.reload(2), Err(CanvasError::Frame(2))));
        assert_eq!(canvas.elements(1), before);
        assert_eq!(canvas.selection(), Some((1, "/screen#s/stack#top/text#a")));
    });
}

#[test]
fn snapping_rounds_the_pan_to_the_nearest_48_pixels() {
    for ((x, y), snapped) in [
        ((0.0, 0.0), (0.0, 0.0)),
        ((23.9, -23.9), (0.0, 0.0)),
        // Halfway goes away from zero.
        ((24.0, -24.0), (48.0, -48.0)),
        ((-80.0, 1000.0), (-96.0, 1008.0)),
        ((96.0, -48.0), (96.0, -48.0)),
    ] {
        let mut canvas = Canvas::new();
        assert!(canvas.pan_by(x, y));
        assert_eq!(canvas.pan(), (x, y), "a free pan does not snap");
        canvas.snap_pan();
        assert_eq!(canvas.pan(), snapped, "from ({x}, {y})");
        canvas.snap_pan();
        assert_eq!(canvas.pan(), snapped, "a second snap changes nothing");
    }
}

#[test]
fn a_snapped_pan_has_no_negative_zero() {
    let mut canvas = Canvas::new();
    assert!(canvas.pan_by(-1.0, 0.0));
    canvas.snap_pan();
    assert!(canvas.pan().0.is_sign_positive());
}

#[test]
fn snapping_keeps_the_zoom_and_leaves_an_axis_that_is_not_finite() {
    let mut canvas = Canvas::new();
    assert!(canvas.zoom_at(2.0, 0.0, 0.0));
    // Two finite steps can add up to infinity.
    assert!(canvas.pan_by(f64::MAX, 30.0));
    assert!(canvas.pan_by(f64::MAX, 0.0));
    canvas.snap_pan();
    assert_eq!(canvas.pan(), (f64::INFINITY, 48.0));
    assert_eq!(canvas.zoom(), 2.0);
}
