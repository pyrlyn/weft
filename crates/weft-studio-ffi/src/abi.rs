//! The `ws_*` entry points. Each checks its pointers and strings, runs inside the guard, and sends
//! events only after it no longer borrows the editor, because a shell's callback may call back in
//! (`ws_state_json` on `changed`).

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::ptr;

use slint_bindings_ffi::SbHost;

use crate::{WS_API_VERSION, WsCanvas, WsEditor, WsEventFn, changed, guard, last_error};

/// The string a shell passed as its `what`, which names it in the message of a failed call.
///
/// # Safety
/// `text` is null or a NUL-terminated string valid for the call.
unsafe fn text_arg<'a>(text: *const c_char, what: &str) -> Result<&'a str, String> {
    if text.is_null() {
        return Err(format!("a null {what} was passed"));
    }
    // SAFETY: forwarded caller contract.
    let text = unsafe { CStr::from_ptr(text) };
    text.to_str()
        .map_err(|_| format!("the {what} is not valid UTF-8"))
}

/// # Safety
/// `text` is null or a NUL-terminated string valid for the call.
unsafe fn path_arg<'a>(text: *const c_char) -> Result<&'a Path, String> {
    // SAFETY: forwarded caller contract.
    unsafe { text_arg(text, "path") }.map(Path::new)
}

/// `None` for a null path, which a call reads as "its own file" or "no element".
///
/// # Safety
/// `text` is null or a NUL-terminated string valid for the call.
unsafe fn optional_arg<'a>(text: *const c_char, what: &str) -> Result<Option<&'a str>, String> {
    if text.is_null() {
        return Ok(None);
    }
    // SAFETY: forwarded caller contract.
    unsafe { text_arg(text, what) }.map(Some)
}

/// # Safety
/// `editor` is null or a live editor from `ws_editor_new`.
unsafe fn editor_ref<'a>(editor: *const WsEditor) -> Result<&'a WsEditor, String> {
    // SAFETY: forwarded caller contract.
    let editor = unsafe { editor.as_ref() }.ok_or("a null editor was passed")?;
    editor.check_thread()?;
    Ok(editor)
}

/// # Safety
/// `editor` is null or a live editor from `ws_editor_new`, not borrowed elsewhere.
unsafe fn editor_mut<'a>(editor: *mut WsEditor) -> Result<&'a mut WsEditor, String> {
    // SAFETY: forwarded caller contract.
    let editor = unsafe { editor.as_mut() }.ok_or("a null editor was passed")?;
    editor.check_thread()?;
    Ok(editor)
}

/// # Safety
/// `canvas` is null or a live canvas from `ws_canvas_open_dir`, not borrowed elsewhere.
unsafe fn canvas_mut<'a>(canvas: *mut WsCanvas) -> Result<&'a mut WsCanvas, String> {
    // SAFETY: forwarded caller contract.
    let canvas = unsafe { canvas.as_mut() }.ok_or("a null canvas was passed")?;
    canvas.check_thread()?;
    Ok(canvas)
}

/// The API version, 0; a shell refuses any other.
#[unsafe(no_mangle)]
pub extern "C" fn ws_api_version() -> u32 {
    WS_API_VERSION
}

/// A new editor with no document. `on_event` (may be null) receives `user_data` and each event
/// as JSON. Free with `ws_editor_free`.
#[unsafe(no_mangle)]
pub extern "C" fn ws_editor_new(on_event: WsEventFn, user_data: *mut c_void) -> *mut WsEditor {
    guard(ptr::null_mut(), || {
        Ok(Box::into_raw(Box::new(WsEditor::new(on_event, user_data))))
    })
}

/// Frees an editor; null is ignored. Surfaces made from it stay valid.
///
/// # Safety
/// `editor` is null or a live editor from `ws_editor_new`, not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_editor_free(editor: *mut WsEditor) {
    guard((), || {
        if !editor.is_null() {
            // SAFETY: the caller hands over the editor `ws_editor_new` boxed.
            drop(unsafe { Box::from_raw(editor) });
        }
        Ok(())
    });
}

/// Opens the `.weft` markup at the UTF-8 `path` with the project above it. False, with a message
/// and the syntax diagnostics in `ws_last_error`, when it cannot; the open document stays.
///
/// # Safety
/// `editor` is null or live; `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_open(editor: *mut WsEditor, path: *const c_char) -> bool {
    guard(false, || {
        // SAFETY: forwarded caller contract.
        let (editor, path) = unsafe { (editor_mut(editor)?, path_arg(path)?) };
        editor.open(path)?;
        let sink = editor.sink;
        sink.emit(&changed());
        Ok(true)
    })
}

/// Saves the canonical markup atomically to the UTF-8 `path`, or to the current path when `path`
/// is null; another path becomes the document's path.
///
/// # Safety
/// `editor` is null or live; `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_save(editor: *mut WsEditor, path: *const c_char) -> bool {
    guard(false, || {
        // SAFETY: forwarded caller contract.
        let (editor, path) = unsafe { (editor_mut(editor)?, optional_arg(path, "path")?) };
        editor.save(path.map(Path::new))?;
        let sink = editor.sink;
        sink.emit(&changed());
        Ok(true)
    })
}

/// Reads the open document and its project again, after something else wrote the file. True, with a
/// `changed` event, when that worked; `ws_undo` then goes back to the document from before. False
/// when the document has unsaved changes or the file cannot be opened: the document stays as it was.
///
/// # Safety
/// `editor` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_reload(editor: *mut WsEditor) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { step(editor, |e| e.reload().map(|()| true)) }
}

/// Applies `patches_json`, a patch list as UTF-8 JSON (SPEC §7), to the open document. False when
/// the list is rejected: the document stays as it was, and `ws_last_error` has the reason and one
/// diagnostic per line. True, with a `changed` event, when the list is accepted.
///
/// # Safety
/// `editor` is null or live; `patches_json` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_apply_patches(
    editor: *mut WsEditor,
    patches_json: *const c_char,
) -> bool {
    guard(false, || {
        // SAFETY: forwarded caller contract.
        let (editor, patches) =
            unsafe { (editor_mut(editor)?, text_arg(patches_json, "patch list")?) };
        editor.apply_patches(patches)?;
        let sink = editor.sink;
        sink.emit(&changed());
        Ok(true)
    })
}

/// Takes back the last patch list that changed the document. True, with a `changed` event, when
/// there was one. False without a message when there is nothing to undo.
///
/// # Safety
/// `editor` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_undo(editor: *mut WsEditor) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { step(editor, WsEditor::undo) }
}

/// Applies again what `ws_undo` took back, until another patch list changes the document. True,
/// with a `changed` event, when there was something. False without a message otherwise.
///
/// # Safety
/// `editor` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_redo(editor: *mut WsEditor) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { step(editor, WsEditor::redo) }
}

/// One call that may replace the document, and `changed` when it did.
///
/// # Safety
/// `editor` is null or live.
unsafe fn step(
    editor: *mut WsEditor,
    take: impl FnOnce(&mut WsEditor) -> Result<bool, String>,
) -> bool {
    guard(false, || {
        // SAFETY: forwarded caller contract.
        let editor = unsafe { editor_mut(editor)? };
        let moved = take(editor)?;
        let sink = editor.sink;
        if moved {
            sink.emit(&changed());
        }
        Ok(moved)
    })
}

/// The open document's state as JSON (`v`, `path`, `title`, `screen`, `dirty`, `diagnostics`,
/// `project`, `project_diagnostics`). Null without a document. Free with `ws_string_free`.
///
/// # Safety
/// `editor` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_state_json(editor: *const WsEditor) -> *mut c_char {
    guard(ptr::null_mut(), || {
        // SAFETY: forwarded caller contract.
        let json = unsafe { editor_ref(editor)? }.state_json()?;
        CString::new(json)
            .map(CString::into_raw)
            .map_err(|e| e.to_string())
    })
}

/// A new surface showing the open screen at `width`×`height` physical pixels and `scale`, drawn
/// on the CPU. The shell owns it: draw and feed it with the `sb_host_*` calls, free it with
/// `sb_host_free`. Null, with the generator's or the compiler's message, when the screen is
/// refused.
///
/// # Safety
/// `editor` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_surface_new(
    editor: *mut WsEditor,
    width: u32,
    height: u32,
    scale: f32,
) -> *mut SbHost {
    guard(ptr::null_mut(), || {
        // SAFETY: forwarded caller contract.
        let editor = unsafe { editor_ref(editor)? };
        Ok(editor.surface(width, height, scale)?.into_raw())
    })
}

/// Opens every `.weft` file directly in the UTF-8 directory `path`, in file name order, as the
/// frames of one canvas. Null, with a message in `ws_last_error`, when the directory cannot be
/// read, has no `.weft` file, or one of them cannot be opened. Sends no event: the shell has no
/// canvas before this returns. `on_event` and `user_data` are those of `ws_editor_new`. Free with
/// `ws_canvas_free`.
///
/// # Safety
/// `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_open_dir(
    path: *const c_char,
    on_event: WsEventFn,
    user_data: *mut c_void,
) -> *mut WsCanvas {
    guard(ptr::null_mut(), || {
        // SAFETY: forwarded caller contract.
        let dir = unsafe { path_arg(path)? };
        let canvas = WsCanvas::open_dir(dir, on_event, user_data)?;
        Ok(Box::into_raw(Box::new(canvas)))
    })
}

/// Frees a canvas; null is ignored.
///
/// # Safety
/// `canvas` is null or a live canvas from `ws_canvas_open_dir`, not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_free(canvas: *mut WsCanvas) {
    guard((), || {
        if !canvas.is_null() {
            // SAFETY: the caller hands over the canvas `ws_canvas_open_dir` boxed.
            drop(unsafe { Box::from_raw(canvas) });
        }
        Ok(())
    });
}

/// The canvas as JSON: `v`, `frames`, `pan_x`, `pan_y`, `zoom`, `selection` and `hover`. A frame
/// has the members of `ws_state_json` and `x`, `y`, `width`, `height` in canvas space, where
/// `screen = canvas * zoom + pan`. `selection` and `hover` are null or `{frame, path}`. Free with
/// `ws_string_free`.
///
/// # Safety
/// `canvas` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_state_json(canvas: *mut WsCanvas) -> *mut c_char {
    guard(ptr::null_mut(), || {
        // SAFETY: forwarded caller contract.
        let json = unsafe { canvas_mut(canvas)? }.state_json()?;
        CString::new(json)
            .map(CString::into_raw)
            .map_err(|e| e.to_string())
    })
}

/// Sets the pan, in screen pixels, and the zoom, which is kept between 0.1 and 8. Sends `changed`.
/// False, and the view stays, when a value is not finite or the zoom is not above 0.
///
/// # Safety
/// `canvas` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_set_view(
    canvas: *mut WsCanvas,
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { change(canvas, |c| c.set_view(pan_x, pan_y, zoom).map(|()| true)) }
}

/// Moves the selection in `direction`, one of `WS_CANVAS_NEXT` to `WS_CANVAS_PREVIOUS_FRAME`.
/// True, with a `changed` event, when it moved. False without a message when there is no element
/// that way.
///
/// # Safety
/// `canvas` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_move(canvas: *mut WsCanvas, direction: u32) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { change(canvas, |c| c.move_selection(direction)) }
}

/// Selects the element at the diagnostic path `path` of frame `frame`, counted from 0, or clears
/// the selection when `path` is null. Sends `changed`. False, and the selection stays, when the
/// frame has no such element.
///
/// # Safety
/// `canvas` is null or live; `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_select(
    canvas: *mut WsCanvas,
    frame: u32,
    path: *const c_char,
) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe {
        change(canvas, |c| {
            let path = optional_arg(path, "element path")?;
            c.select(frame, path).map(|()| true)
        })
    }
}

/// The same as `ws_canvas_select` for the element under the pointer.
///
/// # Safety
/// `canvas` is null or live; `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_hover(
    canvas: *mut WsCanvas,
    frame: u32,
    path: *const c_char,
) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe {
        change(canvas, |c| {
            let path = optional_arg(path, "element path")?;
            c.hover(frame, path).map(|()| true)
        })
    }
}

/// Saves the screen of frame `frame`, counted from 0, the way `ws_save` does: to the UTF-8 `path`,
/// which becomes the frame's file, or to its own file when `path` is null. Sends `changed`.
///
/// # Safety
/// `canvas` is null or live; `path` is null or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_save(
    canvas: *mut WsCanvas,
    frame: u32,
    path: *const c_char,
) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe {
        change(canvas, |c| {
            let path = optional_arg(path, "path")?;
            c.save(frame, path.map(Path::new)).map(|()| true)
        })
    }
}

/// Reads the file of frame `frame`, counted from 0, and its project again, after something else
/// wrote the file. Sends `changed`. The selected and the hovered element stay when the file still
/// has their id. False when the frame has unsaved changes or the file cannot be opened: the frame
/// stays as it was.
///
/// # Safety
/// `canvas` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_canvas_reload(canvas: *mut WsCanvas, frame: u32) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { change(canvas, |c| c.reload(frame).map(|()| true)) }
}

/// One call that may change a canvas, and `changed` when it did. The event goes out after the last
/// use of the canvas, so the callback may read its state.
///
/// # Safety
/// `canvas` is null or live.
unsafe fn change(
    canvas: *mut WsCanvas,
    call: impl FnOnce(&mut WsCanvas) -> Result<bool, String>,
) -> bool {
    guard(false, || {
        // SAFETY: forwarded caller contract.
        let canvas = unsafe { canvas_mut(canvas)? };
        let done = call(canvas)?;
        let sink = canvas.sink;
        if done {
            sink.emit(&changed());
        }
        Ok(done)
    })
}

/// Frees a string from `ws_state_json` or `ws_canvas_state_json`; null is ignored.
///
/// # Safety
/// `text` is null or a string from a `ws_*` call, not used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_string_free(text: *mut c_char) {
    guard((), || {
        if !text.is_null() {
            // SAFETY: the caller hands back a string `CString::into_raw` made.
            drop(unsafe { CString::from_raw(text) });
        }
        Ok(())
    });
}

/// The message of this thread's last failed `ws_*` call, or null. Valid until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn ws_last_error() -> *const c_char {
    last_error()
}
