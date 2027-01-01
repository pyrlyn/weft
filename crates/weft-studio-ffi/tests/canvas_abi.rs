//! The canvas through the C ABI a shell calls.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]
// It drives the C ABI, as a shell does.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::ptr;

use serde_json::{Value as Json, json};
use weft_studio_ffi::abi::{
    ws_canvas_free, ws_canvas_hover, ws_canvas_move, ws_canvas_open_dir, ws_canvas_reload,
    ws_canvas_save, ws_canvas_select, ws_canvas_set_view, ws_canvas_state_json, ws_last_error,
    ws_string_free,
};
use weft_studio_ffi::{
    WS_CANVAS_CHILD, WS_CANVAS_NEXT, WS_CANVAS_NEXT_FRAME, WS_CANVAS_PARENT, WS_CANVAS_PREVIOUS,
    WS_CANVAS_PREVIOUS_FRAME, WsCanvas,
};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus");

/// A directory of its own per test, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("weft-studio-canvas-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// The corpus screens `login` and `account`, written in this order.
    fn pair(name: &str) -> Scratch {
        let scratch = Scratch::new(name);
        for screen in ["login", "account"] {
            let markup = std::fs::read(Path::new(CORPUS).join(screen).join("screen.weft"));
            scratch.write(&format!("{screen}.weft"), &markup.unwrap());
        }
        scratch
    }

    fn write(&self, name: &str, content: &[u8]) {
        std::fs::write(self.0.join(name), content).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn c(text: impl AsRef<Path>) -> CString {
    CString::new(text.as_ref().to_str().unwrap()).unwrap()
}

/// The message of the call that just failed.
fn last_error() -> String {
    let text = ws_last_error();
    assert!(!text.is_null(), "a failed call left no message");
    // SAFETY: a non-null `ws_last_error` is NUL-terminated until the next call.
    unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned()
}

/// What the shell's callback keeps: each event, and the canvas state read inside the callback.
struct Shell {
    canvas: *mut WsCanvas,
    seen: Vec<(Json, Json)>,
}

extern "C" fn record(user_data: *mut c_void, event: *const c_char) {
    // SAFETY: `user_data` is the test's `Shell`, live while its canvas is.
    let shell = unsafe { &mut *user_data.cast::<Shell>() };
    // SAFETY: the event is NUL-terminated for the length of the call.
    let event = unsafe { CStr::from_ptr(event) }.to_str().unwrap();
    let state = state(shell.canvas);
    shell
        .seen
        .push((serde_json::from_str(event).unwrap(), state));
}

fn state(canvas: *mut WsCanvas) -> Json {
    // SAFETY: a live canvas.
    let text = unsafe { ws_canvas_state_json(canvas) };
    assert!(!text.is_null(), "{}", last_error());
    // SAFETY: a string from `ws_canvas_state_json`, freed once below.
    let json = serde_json::from_str(unsafe { CStr::from_ptr(text) }.to_str().unwrap()).unwrap();
    // SAFETY: as above.
    unsafe { ws_string_free(text) };
    json
}

/// A canvas over `dir` whose events land in the returned shell.
fn open(dir: &Path) -> (Box<Shell>, *mut WsCanvas) {
    let mut shell = Box::new(Shell {
        canvas: ptr::null_mut(),
        seen: Vec::new(),
    });
    let user_data = ptr::from_mut(&mut *shell).cast();
    // SAFETY: a NUL-terminated path, and a shell that outlives the canvas.
    let canvas = unsafe { ws_canvas_open_dir(c(dir).as_ptr(), Some(record), user_data) };
    assert!(!canvas.is_null(), "{}", last_error());
    shell.canvas = canvas;
    (shell, canvas)
}

fn selected(canvas: *mut WsCanvas) -> Json {
    state(canvas)["selection"].clone()
}

#[test]
fn a_directory_opens_as_frames_and_the_view_is_set_whole() {
    let scratch = Scratch::pair("view");
    scratch.write("notes.txt", b"not a screen");
    let (shell, canvas) = open(&scratch.0);
    let first = state(canvas);
    assert_eq!(first["v"], 0);
    assert_eq!(first["frames"].as_array().unwrap().len(), 2);
    assert_eq!(first["frames"][0]["screen"], "account");
    assert_eq!(first["frames"][0]["x"], 0.0);
    assert_eq!(first["frames"][1]["screen"], "login");
    assert_eq!(first["frames"][1]["x"], 470.0);
    assert_eq!(first["frames"][1]["dirty"], false);
    assert_eq!(
        [&first["zoom"], &first["selection"], &first["hover"]],
        [&json!(1.0), &Json::Null, &Json::Null]
    );
    assert!(shell.seen.is_empty(), "opening sent an event");

    // SAFETY: a live canvas.
    unsafe {
        assert!(ws_canvas_set_view(canvas, -80.0, 12.5, 9.0));
        for (x, y, zoom) in [
            (f64::NAN, 0.0, 1.0),
            (0.0, f64::INFINITY, 1.0),
            (0.0, 0.0, 0.0),
        ] {
            assert!(!ws_canvas_set_view(canvas, x, y, zoom));
            assert!(last_error().contains("not a view"), "{}", last_error());
        }
    }
    let view = state(canvas);
    assert_eq!(
        [&view["pan_x"], &view["pan_y"], &view["zoom"]],
        [&json!(-80.0), &json!(12.5), &json!(8.0)]
    );
    // The callback read the state that the call had just set.
    assert_eq!(shell.seen, [(json!({ "v": 0, "type": "changed" }), view)]);
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}

#[test]
fn the_selection_moves_over_elements_and_frames() {
    let scratch = Scratch::pair("move");
    let (shell, canvas) = open(&scratch.0);
    let account = json!({ "frame": 0, "path": "/screen#account" });
    let login = json!({ "frame": 1, "path": "/screen#login" });
    let form = json!({ "frame": 1, "path": "/screen#login/form#form" });
    for (direction, expected) in [
        (WS_CANVAS_NEXT, &account),
        (WS_CANVAS_NEXT_FRAME, &login),
        (WS_CANVAS_CHILD, &form),
        (WS_CANVAS_PARENT, &login),
        (WS_CANVAS_NEXT, &form),
        (WS_CANVAS_PREVIOUS, &login),
        (WS_CANVAS_PREVIOUS_FRAME, &account),
    ] {
        // SAFETY: a live canvas.
        assert!(unsafe { ws_canvas_move(canvas, direction) });
        assert_eq!(&selected(canvas), expected, "direction {direction}");
    }
    assert_eq!(shell.seen.len(), 7);
    // SAFETY: a live canvas.
    unsafe {
        assert!(!ws_canvas_move(canvas, WS_CANVAS_PREVIOUS_FRAME));
        assert!(ws_last_error().is_null(), "the first frame is not an error");
        assert!(!ws_canvas_move(canvas, 6));
        assert!(
            last_error().contains("unknown canvas direction 6"),
            "{}",
            last_error()
        );
    }
    assert_eq!(selected(canvas), account);
    assert_eq!(shell.seen.len(), 7, "a move to nowhere sent an event");
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}

#[test]
fn selection_and_hover_name_an_element_or_clear() {
    let scratch = Scratch::pair("aim");
    let (shell, canvas) = open(&scratch.0);
    let (account, login) = (c("/screen#account"), c("/screen#login"));
    let not_utf8 = CString::new(vec![b'/', 0xff]).unwrap();
    // SAFETY: a live canvas and NUL-terminated strings.
    unsafe {
        assert!(ws_canvas_select(canvas, 0, account.as_ptr()));
        assert!(ws_canvas_hover(canvas, 1, login.as_ptr()));
        for call in [ws_canvas_select, ws_canvas_hover] {
            assert!(!call(canvas, 0, login.as_ptr()));
            let message = last_error();
            assert!(
                message.contains("no element /screen#login on frame 0"),
                "{message}"
            );
            assert!(!call(canvas, 2, account.as_ptr()));
            assert!(last_error().contains("on frame 2"), "{}", last_error());
            assert!(!call(canvas, 0, not_utf8.as_ptr()));
            assert!(last_error().contains("UTF-8"), "{}", last_error());
        }
    }
    let aimed = state(canvas);
    assert_eq!(
        aimed["selection"],
        json!({ "frame": 0, "path": "/screen#account" })
    );
    assert_eq!(
        aimed["hover"],
        json!({ "frame": 1, "path": "/screen#login" })
    );
    assert_eq!(shell.seen.len(), 2, "a failed call sent an event");
    // SAFETY: a live canvas.
    unsafe {
        assert!(ws_canvas_select(canvas, 0, ptr::null()));
        assert!(ws_canvas_hover(canvas, 0, ptr::null()));
    }
    let cleared = state(canvas);
    assert_eq!(
        [&cleared["selection"], &cleared["hover"]],
        [&Json::Null, &Json::Null]
    );
    assert_eq!(shell.seen.len(), 4);
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}

#[test]
fn a_frame_saves_to_its_own_file_or_to_another() {
    let scratch = Scratch::pair("save");
    let account = scratch.0.join("account.weft");
    let canonical = std::fs::read(&account).unwrap();
    // A blank line that the canonical form does not have.
    let mut loose = canonical.clone();
    loose.push(b'\n');
    std::fs::write(&account, &loose).unwrap();
    let login = std::fs::read(scratch.0.join("login.weft")).unwrap();
    let copy = scratch.0.join("copy.weft");
    let (shell, canvas) = open(&scratch.0);
    // SAFETY: a live canvas and NUL-terminated strings.
    unsafe {
        assert!(ws_canvas_save(canvas, 0, c(&copy).as_ptr()));
        assert_eq!(std::fs::read(&copy).unwrap(), canonical);
        assert_eq!(std::fs::read(&account).unwrap(), loose);
        assert_eq!(state(canvas)["frames"][0]["title"], "copy.weft");

        std::fs::write(&copy, b"overwritten").unwrap();
        assert!(ws_canvas_save(canvas, 0, ptr::null()));
        assert_eq!(std::fs::read(&copy).unwrap(), canonical);

        assert!(!ws_canvas_save(canvas, 2, ptr::null()));
        assert!(last_error().contains("no frame 2"), "{}", last_error());
    }
    assert_eq!(std::fs::read(scratch.0.join("login.weft")).unwrap(), login);
    assert_eq!(shell.seen.len(), 2);
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}

#[test]
fn a_frame_reloads_and_keeps_its_selection() {
    let scratch = Scratch::pair("reload");
    let (shell, canvas) = open(&scratch.0);
    let login = std::fs::read_to_string(scratch.0.join("login.weft")).unwrap();
    // SAFETY: a live canvas and NUL-terminated strings.
    unsafe {
        let submit = c"/screen#login/form#form/button#submit";
        assert!(ws_canvas_select(canvas, 1, submit.as_ptr()));
        scratch.write("login.weft", login.replace("\"form\"", "\"f\"").as_bytes());
        assert!(ws_canvas_reload(canvas, 1), "{}", last_error());
        assert_eq!(
            selected(canvas),
            json!({ "frame": 1, "path": "/screen#login/form#f/button#submit" })
        );

        scratch.write("login.weft", b"<screen");
        assert!(!ws_canvas_reload(canvas, 1));
        assert!(last_error().contains("syntax errors"), "{}", last_error());
        assert!(!ws_canvas_reload(canvas, 2));
        assert!(last_error().contains("no frame 2"), "{}", last_error());
    }
    assert_eq!(shell.seen.len(), 2, "the selection and the reload");
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}

#[test]
fn bad_input_fails_with_a_message() {
    let empty = Scratch::new("empty");
    empty.write("notes.txt", b"not a screen");
    let broken = Scratch::pair("broken");
    broken.write("broken.weft", b"<screen id=\"s\" weft=\"0.1\"><heading");
    // SAFETY: each pointer is null or a NUL-terminated string.
    unsafe {
        for (path, message) in [
            (None, "null path"),
            (Some(c(empty.0.join("missing"))), "cannot read"),
            (Some(c(&empty.0)), "no .weft file"),
            (Some(c(&broken.0)), "broken.weft has syntax errors"),
        ] {
            let path = path.as_ref().map_or(ptr::null(), |path| path.as_ptr());
            assert!(ws_canvas_open_dir(path, None, ptr::null_mut()).is_null());
            assert!(last_error().contains(message), "{}", last_error());
        }
        let none = ptr::null_mut();
        assert!(ws_canvas_state_json(none).is_null());
        assert!(last_error().contains("null canvas"), "{}", last_error());
        assert!(!ws_canvas_set_view(none, 0.0, 0.0, 1.0));
        assert!(!ws_canvas_move(none, WS_CANVAS_NEXT));
        assert!(!ws_canvas_select(none, 0, ptr::null()));
        assert!(!ws_canvas_hover(none, 0, ptr::null()));
        assert!(!ws_canvas_save(none, 0, ptr::null()));
        assert!(!ws_canvas_reload(none, 0));
        ws_canvas_free(none);
    }
}

#[test]
fn a_call_from_another_thread_fails() {
    let scratch = Scratch::pair("thread");
    let (_shell, canvas) = open(&scratch.0);
    let address = canvas as usize;
    let message = std::thread::spawn(move || {
        // SAFETY: a live canvas, used from the wrong thread on purpose; nothing else uses it now.
        assert!(!unsafe { ws_canvas_move(address as *mut WsCanvas, WS_CANVAS_NEXT) });
        last_error()
    })
    .join()
    .unwrap();
    assert!(
        message.contains("the canvas was called from a thread"),
        "{message}"
    );
    assert_eq!(selected(canvas), Json::Null);
    // SAFETY: freed once.
    unsafe { ws_canvas_free(canvas) };
}
