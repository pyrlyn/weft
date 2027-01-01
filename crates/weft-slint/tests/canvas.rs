//! Embedded screens in one canvas window: it compiles, draws each frame where the view puts it,
//! and says which screen an event came from.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use i_slint_core::platform::{PointerEventButton, WindowEvent};
use serde_json::json;
use slint_interpreter::{ComponentHandle, ComponentInstance, LogicalPosition, PhysicalSize, Value};
use weft_slint::{
    AssembleError, CANVAS_COMPONENT, CanvasScreen, CanvasTick, CanvasView, GenerateError,
    GenerateOptions, assemble_canvas, generate_embedded, runtime,
};

use common::{document, ensure_backend, screens, setup};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 600;

/// `markup` as the screen `id` with its frame at `(x, y)`, or `None` when it has a menu.
fn screen(
    id: &str,
    markup: &str,
    (x, y): (f64, f64),
    (width, height): (f64, f64),
) -> Option<CanvasScreen> {
    let (catalog, tokens) = setup();
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: Some(id),
    };
    match generate_embedded(&doc, &options) {
        Ok(component) => Some(CanvasScreen {
            component,
            id: id.to_owned(),
            x,
            y,
            width,
            height,
        }),
        Err(GenerateError::Unsupported(problems))
            if problems.iter().all(|p| p.message.contains("MenuBar")) =>
        {
            None
        }
        Err(error) => panic!("{id}: {error}"),
    }
}

/// A screen with nothing but a heading.
fn plain(id: &str, at: (f64, f64), size: (f64, f64)) -> CanvasScreen {
    let markup = format!(
        r#"<screen id="{id}" weft="0.1"><heading id="title" level="1">Hi</heading></screen>"#
    );
    screen(id, &markup, at, size).unwrap()
}

fn open(source: &str) -> ComponentInstance {
    ensure_backend();
    let component =
        runtime::compile(source, "fluent").unwrap_or_else(|e| panic!("{e:#?}\n{source}"));
    assert_eq!(component.name(), CANVAS_COMPONENT);
    let instance = component.create().unwrap();
    instance.window().set_size(PhysicalSize::new(WIDTH, HEIGHT));
    instance
}

type Color = [u8; 4];

struct Picture(Vec<Color>);

impl Picture {
    fn of(instance: &ComponentInstance) -> Picture {
        let buffer = instance.window().take_snapshot().unwrap();
        assert_eq!((buffer.width(), buffer.height()), (WIDTH, HEIGHT));
        Picture(
            buffer
                .as_bytes()
                .chunks(4)
                .map(|p| [p[0], p[1], p[2], p[3]])
                .collect(),
        )
    }

    fn at(&self, x: u32, y: u32) -> Color {
        self.0[(y * WIDTH + x) as usize]
    }
}

/// The bounding box, `(left, top, right, bottom)` inclusive, of the pixels that differ.
fn changed(before: &Picture, after: &Picture) -> Option<(u32, u32, u32, u32)> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            if before.at(x, y) != after.at(x, y) {
                let (left, top, right, bottom) = found.unwrap_or((x, y, x, y));
                found = Some((left.min(x), top.min(y), right.max(x), bottom.max(y)));
            }
        }
    }
    found
}

fn set(instance: &ComponentInstance, name: &str, value: impl Into<Value>) {
    instance.set_property(name, value.into()).unwrap();
}

#[test]
fn every_corpus_screen_without_a_menu_fits_one_canvas() {
    let mut placed = vec![];
    for (name, path) in screens() {
        let markup = std::fs::read_to_string(path).unwrap();
        let at = (placed.len() as f64 * 470.0, 0.0);
        placed.extend(screen(&name, &markup, at, (390.0, 800.0)));
    }
    assert!(placed.len() > 15, "{}", placed.len());
    let source = assemble_canvas(&placed, &CanvasView::default()).unwrap();
    assert_eq!(source.matches("export component ").count(), 1);
    assert_eq!(source.matches("\nimport ").count(), 0, "one import line");
    open(&source);
}

/// Selecting a frame changes its border only, so the changed pixels are the frame's rectangle.
#[test]
fn a_frame_is_where_the_canvas_model_says() {
    let screens = [
        plain("one", (0.0, 0.0), (120.0, 100.0)),
        plain("two", (160.0, 40.0), (120.0, 100.0)),
    ];
    let instance = open(&assemble_canvas(&screens, &CanvasView::default()).unwrap());
    for (pan, zoom) in [
        ((48.0, 60.0), 1.0),
        ((-100.0, 30.0), 2.0),
        ((200.0, 200.0), 0.5),
    ] {
        set(&instance, "pan-x", pan.0);
        set(&instance, "pan-y", pan.1);
        set(&instance, "zoom", zoom);
        set(&instance, "selected-frame", -1.0);
        let before = Picture::of(&instance);
        set(&instance, "selected-frame", 1.0);
        let box_ = changed(&before, &Picture::of(&instance)).unwrap();
        // `screen = canvas * zoom + pan`, as in `weft_studio::Canvas`.
        let left = 160.0 * zoom + pan.0;
        let top = 40.0 * zoom + pan.1;
        let right = left + 120.0 * zoom - 1.0;
        let bottom = top + 100.0 * zoom - 1.0;
        let expected = (left as u32, top as u32, right as u32, bottom as u32);
        assert_eq!(box_, expected, "pan {pan:?}, zoom {zoom}");
    }
}

#[test]
fn the_grid_moves_and_scales_with_the_view() {
    let instance = open(&assemble_canvas(&[], &CanvasView::default()).unwrap());
    // Below the top ruler and between two lines at every view here.
    let row = |picture: &Picture| -> Vec<u32> {
        let blank = picture.at(WIDTH - 1, 46);
        (24..WIDTH - 1)
            .filter(|x| picture.at(*x, 46) != blank)
            .collect()
    };
    for (pan, zoom, first, step) in [
        (0.0, 1.0, 48, 48),
        (10.0, 1.0, 58, 48),
        (-10.0, 1.0, 38, 48),
        (-10.0, 2.0, 86, 96),
    ] {
        set(&instance, "pan-x", pan);
        set(&instance, "zoom", zoom);
        let lines = row(&Picture::of(&instance));
        let expected: Vec<u32> = (first..WIDTH - 1).step_by(step).collect();
        assert_eq!(lines, expected, "pan {pan}, zoom {zoom}");
    }
}

#[test]
fn the_rulers_draw_the_ticks_they_are_given() {
    let without = open(&assemble_canvas(&[], &CanvasView::default()).unwrap());
    let tick = |screen: f64| CanvasTick {
        screen,
        label: String::new(),
    };
    let view = CanvasView {
        ruler_x: vec![tick(100.0), tick(300.0)],
        ruler_y: vec![tick(200.0)],
        ..CanvasView::default()
    };
    let with = open(&assemble_canvas(&[], &view).unwrap());
    let (before, after) = (Picture::of(&without), Picture::of(&with));
    for (x, y) in [(100, 20), (300, 20), (20, 200)] {
        assert_ne!(before.at(x, y), after.at(x, y), "no tick at {x}, {y}");
    }
    assert_eq!(changed(&before, &after), Some((16, 16, 300, 200)));
}

/// Clicks a grid of points and returns what `perform` got, each call once, in order.
fn click_all(instance: &ComponentInstance) -> Vec<[String; 3]> {
    let heard = Rc::new(RefCell::new(vec![]));
    let sink = Rc::clone(&heard);
    instance
        .set_callback("perform", move |args| {
            let text = |value: &Value| match value {
                Value::String(text) => text.to_string(),
                other => panic!("{other:?}"),
            };
            let call = [text(&args[0]), text(&args[1]), text(&args[2])];
            let mut heard = sink.borrow_mut();
            if !heard.contains(&call) {
                heard.push(call);
            }
            Value::Void
        })
        .unwrap();
    for y in (4..HEIGHT).step_by(12) {
        for x in (4..WIDTH).step_by(40) {
            let position = LogicalPosition::new(x as f32, y as f32);
            let button = PointerEventButton::Left;
            let window = instance.window();
            window.dispatch_event(WindowEvent::PointerMoved { position });
            window.dispatch_event(WindowEvent::PointerPressed { position, button });
            window.dispatch_event(WindowEvent::PointerReleased { position, button });
        }
    }
    let mut heard = heard.take();
    heard.sort();
    heard
}

fn call(screen: &str, action: &str, id: &str) -> [String; 3] {
    [screen.to_owned(), action.to_owned(), id.to_owned()]
}

#[test]
fn perform_names_the_screen_and_data_goes_to_one_screen() {
    let markup = r#"<screen id="s" weft="0.1">
  <button id="open" on-press="nav.open">Open</button>
  <button id="send" disabled="{!$.ready}" on-press="mail.send">Send</button>
</screen>"#;
    let size = (340.0, 200.0);
    let screens = [
        screen("first", markup, (0.0, 0.0), size).unwrap(),
        screen("second", markup, (380.0, 0.0), size).unwrap(),
    ];
    let view = CanvasView {
        pan_x: 30.0,
        pan_y: 30.0,
        ..CanvasView::default()
    };
    let instance = open(&assemble_canvas(&screens, &view).unwrap());
    // The second button is off until `$.ready`, so only the second screen sends.
    let data = json!({ "ready": true });
    let source = &screens[1].component.source;
    assert_eq!(
        runtime::apply_canvas_data(&instance, 1, source, &data),
        Vec::<String>::new()
    );
    let expected = vec![
        call("first", "nav.open", "open"),
        call("second", "mail.send", "send"),
        call("second", "nav.open", "open"),
    ];
    assert_eq!(click_all(&instance), expected);
}

#[test]
fn a_screen_under_a_ruler_gets_no_clicks() {
    let markup =
        r#"<screen id="s" weft="0.1"><button id="go" on-press="go.now">Go</button></screen>"#;
    let screens = [screen("s", markup, (0.0, 0.0), (400.0, 60.0)).unwrap()];
    let heard = |pan_y: f64| {
        let view = CanvasView {
            pan_y,
            ..CanvasView::default()
        };
        click_all(&open(&assemble_canvas(&screens, &view).unwrap()))
    };
    assert_eq!(heard(100.0), [call("s", "go.now", "go")]);
    // The whole button is above the lower edge of the ruler now.
    assert_eq!(heard(-30.0), Vec::<[String; 3]>::new());
}

#[test]
fn a_screen_id_cannot_leave_its_string() {
    let mut one = plain("one", (0.0, 0.0), (100.0, 100.0));
    one.id = r#"a", "b"); \{root.zoom}"#.to_owned();
    let source = assemble_canvas(&[one], &CanvasView::default()).unwrap();
    assert!(source.contains(r#"root.perform("a\", \"b\"); \\{root.zoom}", action, id);"#));
    open(&source);
}

#[test]
fn what_slint_cannot_hold_is_refused() {
    let one = plain("one", (0.0, 0.0), (100.0, 100.0));
    assert_eq!(
        assemble_canvas(&[one.clone(), one.clone()], &CanvasView::default()),
        Err(AssembleError::Duplicate("OneScreen".to_owned()))
    );
    for bad in [f64::NAN, f64::INFINITY, 1e300] {
        let moved = CanvasScreen {
            x: bad,
            ..one.clone()
        };
        let error = assemble_canvas(&[moved], &CanvasView::default()).unwrap_err();
        assert_eq!(error, AssembleError::Number("a frame's position"));
    }
    for zoom in [0.0, -1.0, f64::NAN] {
        let view = CanvasView {
            zoom,
            ..CanvasView::default()
        };
        let error = assemble_canvas(&[], &view).unwrap_err();
        assert_eq!(error, AssembleError::Number("the zoom"));
    }
}
