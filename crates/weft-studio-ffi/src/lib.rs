//! The C ABI of WeftStudio (T69.1): the `ws_*` editor calls over `weft-studio`, linked together
//! with slint-bindings' `sb_*` surface calls, so a shell loads one Rust library and holds two
//! opaque handles, `WsEditor*` for the document and `SbHost*` for the surface. Two Rust libraries
//! in one app would each carry a copy of Slint, and the screen would not find the platform the
//! host installed.
//!
//! Everything a shell passes in is untrusted: a null pointer, a path that is not UTF-8 or a call
//! from another thread is a failed call with a message for `ws_last_error`, and no panic unwinds
//! into Swift or C#. Only [`abi`] holds unsafe code.

use std::cell::RefCell;
use std::ffi::{CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::thread::ThreadId;

use serde::Serialize;
use serde_json::{Value as Json, json};
use slint_bindings_ffi::SbHost;
use slint_interpreter::Value;
use weft_core::Diagnostic;
use weft_slint::GenerateError;
use weft_studio::{Canvas, CanvasError, Editor, EditorError, Focus, Session};

#[allow(unsafe_code)]
pub mod abi;

/// The version of the `ws_*` API and of the JSON it sends; a shell refuses any other.
pub const WS_API_VERSION: u32 = 0;

/// The `direction` of `ws_canvas_move`: the next element in document order, then the next frame.
pub const WS_CANVAS_NEXT: u32 = 0;
/// The previous element in document order, then the previous frame.
pub const WS_CANVAS_PREVIOUS: u32 = 1;
/// The parent element.
pub const WS_CANVAS_PARENT: u32 = 2;
/// The first child of the element.
pub const WS_CANVAS_CHILD: u32 = 3;
/// The screen of the next frame.
pub const WS_CANVAS_NEXT_FRAME: u32 = 4;
/// The screen of the previous frame.
pub const WS_CANVAS_PREVIOUS_FRAME: u32 = 5;

/// Decision 8 of T69.1: one style on both platforms, the one the screenshot baselines use.
const STYLE: &str = "fluent";

const NO_DOCUMENT: &str = "no document is open";

thread_local! {
    static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_error(message: String) {
    // A message with a NUL in it keeps the part before it rather than vanishing.
    let message = match CString::new(message) {
        Ok(text) => text,
        Err(e) => {
            let at = e.nul_position();
            let mut bytes = e.into_vec();
            bytes.truncate(at);
            CString::new(bytes).unwrap_or_default()
        }
    };
    LAST_ERROR.with_borrow_mut(|slot| *slot = Some(message));
}

fn last_error() -> *const c_char {
    LAST_ERROR.with_borrow(|slot| slot.as_ref().map_or(std::ptr::null(), |text| text.as_ptr()))
}

/// Clears the last error, runs `body`, and turns an error or a panic into `fail` and a message.
/// `slint-bindings-ffi` keeps its own guard private, so this is the editor's copy.
fn guard<T>(fail: T, body: impl FnOnce() -> Result<T, String>) -> T {
    LAST_ERROR.with_borrow_mut(|slot| *slot = None);
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(value)) => value,
        Ok(Err(message)) => {
            set_error(message);
            fail
        }
        Err(_) => {
            set_error("panic inside weft-studio-ffi".to_owned());
            fail
        }
    }
}

/// The shell's event callback: `user_data`, then one event as UTF-8 JSON, valid during the call.
pub type WsEventFn = Option<extern "C" fn(user_data: *mut c_void, event_json: *const c_char)>;

/// Where events go. Copied into each surface's `perform` handler, so a surface never points into
/// the editor; the shell keeps `user_data` alive while either lives.
#[derive(Clone, Copy)]
struct Sink {
    on_event: WsEventFn,
    user_data: *mut c_void,
}

impl Sink {
    fn emit(self, event: &Json) {
        let Some(on_event) = self.on_event else {
            return;
        };
        if let Ok(text) = CString::new(event.to_string()) {
            on_event(self.user_data, text.as_ptr());
        }
    }
}

fn changed() -> Json {
    json!({ "v": WS_API_VERSION, "type": "changed" })
}

/// One editor window's document and its undo history. Every call must come from the thread that
/// created it, the UI thread, as slint-bindings requires of its hosts.
pub struct WsEditor {
    session: Option<Session>,
    sink: Sink,
    thread: ThreadId,
}

#[derive(Serialize)]
struct Versioned<T> {
    v: u32,
    #[serde(flatten)]
    inner: T,
}

impl WsEditor {
    fn new(on_event: WsEventFn, user_data: *mut c_void) -> WsEditor {
        WsEditor {
            session: None,
            sink: Sink {
                on_event,
                user_data,
            },
            thread: std::thread::current().id(),
        }
    }

    fn check_thread(&self) -> Result<(), String> {
        on_thread(self.thread, "editor")
    }

    fn document(&self) -> Result<&Editor, String> {
        self.session
            .as_ref()
            .map(Session::editor)
            .ok_or_else(|| NO_DOCUMENT.to_owned())
    }

    fn session(&mut self) -> Result<&mut Session, String> {
        self.session.as_mut().ok_or_else(|| NO_DOCUMENT.to_owned())
    }

    /// A failed open keeps the document that was open before, with its history.
    fn open(&mut self, path: &Path) -> Result<(), String> {
        self.session = Some(Session::open(path).map_err(describe)?);
        Ok(())
    }

    fn save(&mut self, path: Option<&Path>) -> Result<(), String> {
        self.session()?.save(path).map_err(describe)
    }

    fn apply_patches(&mut self, patches: &str) -> Result<(), String> {
        let session = self.session()?;
        let patches = serde_json::from_str(patches)
            .map_err(|e| format!("the patch list is not JSON: {e}"))?;
        session.apply(&patches).map_err(|d| rejection(&d))
    }

    fn reload(&mut self) -> Result<(), String> {
        self.session()?.reload().map_err(describe)
    }

    fn undo(&mut self) -> Result<bool, String> {
        Ok(self.session()?.undo())
    }

    fn redo(&mut self) -> Result<bool, String> {
        Ok(self.session()?.redo())
    }

    fn state_json(&self) -> Result<String, String> {
        serde_json::to_string(&Versioned {
            v: WS_API_VERSION,
            inner: self.document()?.state(),
        })
        .map_err(|e| e.to_string())
    }

    /// The screen compiled and hosted at `width`×`height` physical pixels, its data filled from
    /// `render.data`, and its `perform(action, id)` raised as an `action` event.
    fn surface(&self, width: u32, height: u32, scale: f32) -> Result<SbHost, String> {
        let input = self.document()?.render_input().map_err(describe)?;
        let definition = weft_slint::runtime::compile(&input.source, STYLE)
            .map_err(|errors| errors.join("\n"))?;
        let host = SbHost::new(&definition, width, height, scale).map_err(|e| e.to_string())?;
        if let Some(data) = &input.data {
            // The sample data is a preview aid: a value of the wrong type leaves that property at
            // its default and the screen still shows, so the problems are not an error.
            let _problems = weft_slint::runtime::apply_data(host.component(), &input.source, data);
        }
        let sink = self.sink;
        host.component()
            .set_callback("perform", move |args| {
                if let [Value::String(action), Value::String(id)] = args {
                    sink.emit(&json!({
                        "v": WS_API_VERSION,
                        "type": "action",
                        "action": action.as_str(),
                        "id": id.as_str(),
                    }));
                }
                Value::Void
            })
            .map_err(|e| format!("the generated screen has no perform callback: {e}"))?;
        Ok(host)
    }
}

/// Several screens as frames on one canvas. Every call must come from the thread that created it,
/// the UI thread, as slint-bindings requires of its hosts.
pub struct WsCanvas {
    canvas: Canvas,
    sink: Sink,
    thread: ThreadId,
}

impl WsCanvas {
    fn open_dir(
        dir: &Path,
        on_event: WsEventFn,
        user_data: *mut c_void,
    ) -> Result<WsCanvas, String> {
        Ok(WsCanvas {
            canvas: Canvas::open_dir(dir).map_err(describe_canvas)?,
            sink: Sink {
                on_event,
                user_data,
            },
            thread: std::thread::current().id(),
        })
    }

    fn check_thread(&self) -> Result<(), String> {
        on_thread(self.thread, "canvas")
    }

    fn state_json(&self) -> Result<String, String> {
        serde_json::to_string(&Versioned {
            v: WS_API_VERSION,
            inner: self.canvas.state(),
        })
        .map_err(|e| e.to_string())
    }

    fn set_view(&mut self, pan_x: f64, pan_y: f64, zoom: f64) -> Result<(), String> {
        if self.canvas.set_view(pan_x, pan_y, zoom) {
            Ok(())
        } else {
            Err(format!(
                "pan {pan_x}, {pan_y} and zoom {zoom} are not a view"
            ))
        }
    }

    fn move_selection(&mut self, direction: u32) -> Result<bool, String> {
        let focus = match direction {
            WS_CANVAS_NEXT => Focus::Next,
            WS_CANVAS_PREVIOUS => Focus::Previous,
            WS_CANVAS_PARENT => Focus::Parent,
            WS_CANVAS_CHILD => Focus::Child,
            WS_CANVAS_NEXT_FRAME => Focus::NextFrame,
            WS_CANVAS_PREVIOUS_FRAME => Focus::PreviousFrame,
            other => return Err(format!("unknown canvas direction {other}")),
        };
        Ok(self.canvas.focus(focus))
    }

    /// `None` clears.
    fn select(&mut self, frame: u32, path: Option<&str>) -> Result<(), String> {
        let found = match path {
            None => {
                self.canvas.clear_selection();
                true
            }
            Some(path) => self.canvas.select(frame as usize, path),
        };
        found.then_some(()).ok_or_else(|| no_element(frame, path))
    }

    /// `None` clears.
    fn hover(&mut self, frame: u32, path: Option<&str>) -> Result<(), String> {
        self.canvas
            .hover_at(frame as usize, path)
            .then_some(())
            .ok_or_else(|| no_element(frame, path))
    }

    fn save(&mut self, frame: u32, path: Option<&Path>) -> Result<(), String> {
        self.canvas
            .save(frame as usize, path)
            .map_err(describe_canvas)
    }

    fn reload(&mut self, frame: u32) -> Result<(), String> {
        self.canvas.reload(frame as usize).map_err(describe_canvas)
    }
}

fn on_thread(owner: ThreadId, what: &str) -> Result<(), String> {
    if std::thread::current().id() == owner {
        Ok(())
    } else {
        Err(format!(
            "the {what} was called from a thread other than the one that created it"
        ))
    }
}

fn no_element(frame: u32, path: Option<&str>) -> String {
    format!("no element {} on frame {frame}", path.unwrap_or_default())
}

fn describe_canvas(error: CanvasError) -> String {
    match error {
        CanvasError::Editor(error) => describe(error),
        other => other.to_string(),
    }
}

/// Why the core rejected a patch list, one diagnostic per line with its code, which a shell can
/// match.
fn rejection(diagnostics: &[Diagnostic]) -> String {
    let mut text = "the patch list was rejected".to_owned();
    for d in diagnostics {
        text.push_str(&format!("\n{} {}: {}", d.code.as_str(), d.path, d.message));
    }
    text
}

/// The error and its causes on one line, then the diagnostics behind a syntax error or a refused
/// screen one per line, so the shell's alert says what to fix.
fn describe(error: EditorError) -> String {
    let mut text = error.to_string();
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    let diagnostics = match &error {
        EditorError::Syntax { diagnostics, .. }
        | EditorError::Generate(GenerateError::Invalid(diagnostics)) => diagnostics.as_slice(),
        _ => &[],
    };
    for d in diagnostics {
        match (d.line, d.column) {
            (Some(line), Some(column)) => {
                text.push_str(&format!("\n{line}:{column}: {}", d.message))
            }
            _ => text.push_str(&format!("\n{}: {}", d.path, d.message)),
        }
    }
    text
}
