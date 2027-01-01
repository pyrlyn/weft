//! Undo and redo of an applied patch. The stack stores documents. A rejected list is not a step,
//! and a new change clears redo.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use weft_core::{Value, parse_json};
use weft_studio::{Editor, EditorError, Session};

const LOGIN: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../corpus/login/screen.weft"
);

const SUBMIT: &str = "/screen#login/form#form/button#submit";

/// A directory of its own per test, removed afterwards. Nothing here writes into `corpus/`.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("weft-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    /// Copies the login screen. The corpus file stays untouched.
    fn copy_login(&self) -> PathBuf {
        let path = self.0.join("screen.weft");
        std::fs::copy(LOGIN, &path).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open_login(name: &str) -> (Scratch, Session) {
    let scratch = Scratch::new(name);
    let file = scratch.copy_login();
    let session = Session::open(&file).unwrap();
    (scratch, session)
}

fn patches(text: &str) -> serde_json::Value {
    parse_json(text).unwrap()
}

/// The submit button's diagnostic path, confirmed against the layers list.
fn submit_path(editor: &Editor) -> String {
    let path = editor
        .layers()
        .into_iter()
        .find(|layer| layer.id.as_deref() == Some("submit"))
        .unwrap()
        .path;
    assert_eq!(path, SUBMIT);
    path
}

fn variant(editor: &Editor) -> Value {
    let path = submit_path(editor);
    editor
        .inspect(&path)
        .unwrap()
        .props
        .into_iter()
        .find_map(|(name, value)| (name == "variant").then_some(value))
        .unwrap()
}

const DANGER: &str = r#"[{"op":"set","id":"submit","prop":"variant","value":"danger"}]"#;
const SECONDARY: &str = r#"[{"op":"set","id":"submit","prop":"variant","value":"secondary"}]"#;

#[test]
fn undo_restores_the_opened_variant_and_redo_brings_the_change_back() {
    let (_scratch, mut session) = open_login("history-undo");

    session.apply(&patches(DANGER)).unwrap();

    assert_eq!(variant(session.editor()), Value::String("danger".into()));
    assert!(session.editor().state().dirty);

    assert!(session.undo());
    assert_eq!(variant(session.editor()), Value::String("primary".into()));
    assert!(!session.editor().state().dirty);

    assert!(session.redo());
    assert_eq!(variant(session.editor()), Value::String("danger".into()));
    assert!(session.editor().state().dirty);
}

#[test]
fn a_second_apply_clears_redo() {
    let (_scratch, mut session) = open_login("history-clear");
    session.apply(&patches(DANGER)).unwrap();
    assert!(session.undo());
    assert!(session.redo());

    session.apply(&patches(SECONDARY)).unwrap();

    assert!(!session.redo());
    assert!(session.undo());
    assert_eq!(variant(session.editor()), Value::String("danger".into()));
    assert!(session.editor().state().dirty);
}

#[test]
fn after_a_save_dirty_compares_with_the_saved_markup() {
    let (scratch, mut session) = open_login("history-save");
    session.apply(&patches(DANGER)).unwrap();
    session.save(None).unwrap();
    assert!(!session.editor().state().dirty);

    // The file has "danger" now: the opened document is the one that is not saved.
    assert!(session.undo());
    assert!(session.editor().state().dirty);
    assert!(session.redo());
    assert!(!session.editor().state().dirty);

    // A save that fails changes nothing.
    assert!(session.undo());
    let nowhere = scratch.0.join("no/such/dir/screen.weft");
    assert!(session.save(Some(&nowhere)).is_err());
    assert!(session.editor().state().dirty);
}

#[test]
fn undo_on_a_fresh_session_returns_false() {
    let (_scratch, mut session) = open_login("history-fresh");

    assert!(!session.undo());
    assert_eq!(variant(session.editor()), Value::String("primary".into()));
    assert!(!session.editor().state().dirty);
}

#[test]
fn a_rejected_patch_leaves_the_undo_stack_empty() {
    let (_scratch, mut session) = open_login("history-reject");

    let rejected = session
        .apply(&patches(
            r#"[{"op":"set","id":"no-such","prop":"variant","value":"danger"}]"#,
        ))
        .unwrap_err();

    assert!(!rejected.is_empty());
    assert!(!session.undo());
    assert_eq!(variant(session.editor()), Value::String("primary".into()));
    assert!(!session.editor().state().dirty);
}

#[test]
fn a_reload_is_one_step_of_the_history() {
    let (scratch, mut session) = open_login("history-reload");
    let file = scratch.0.join("screen.weft");
    let original = std::fs::read_to_string(&file).unwrap();
    // The same markup in another layout is not a change.
    std::fs::write(&file, format!("{original}\n")).unwrap();
    session.reload().unwrap();
    assert!(!session.undo());

    std::fs::write(&file, original.replace("primary", "secondary")).unwrap();
    session.reload().unwrap();
    assert_eq!(
        variant(session.editor()),
        Value::String("secondary".to_owned())
    );
    assert!(!session.editor().state().dirty);

    assert!(session.undo());
    assert_eq!(
        variant(session.editor()),
        Value::String("primary".to_owned())
    );
    assert!(session.editor().state().dirty, "the file says secondary");
    assert!(session.redo());
    assert!(!session.editor().state().dirty);

    // A reload that changes the document drops what was undone.
    assert!(session.undo());
    session.save(None).unwrap();
    std::fs::write(&file, original.replace("primary", "ghost")).unwrap();
    session.reload().unwrap();
    assert!(!session.redo());
}

#[test]
fn a_reload_keeps_unsaved_changes_and_a_document_it_cannot_replace() {
    let (scratch, mut session) = open_login("history-reload-refused");
    let file = scratch.0.join("screen.weft");
    session
        .apply(&patches(
            r#"[{"op":"set","id":"submit","prop":"variant","value":"secondary"}]"#,
        ))
        .unwrap();
    std::fs::write(&file, "<screen id=\"other\" weft=\"0.1\"/>").unwrap();
    assert!(matches!(session.reload(), Err(EditorError::Unsaved(path)) if path == file));
    assert_eq!(
        variant(session.editor()),
        Value::String("secondary".to_owned())
    );

    assert!(session.undo());
    std::fs::remove_file(&file).unwrap();
    assert!(matches!(session.reload(), Err(EditorError::Read(..))));
    assert_eq!(
        variant(session.editor()),
        Value::String("primary".to_owned())
    );
    assert!(session.redo(), "a refused reload leaves the history");
}

#[test]
fn a_reload_reads_the_project_again() {
    let scratch = Scratch::new("history-reload-project");
    let file = scratch.copy_login();
    let project = |actions: &str| {
        let json = format!(r#"{{ "weft": "0.1", "actions": {actions} }}"#);
        std::fs::write(scratch.0.join("weft.json"), json).unwrap();
    };
    project(r#"["auth.submit", "nav.reset", "nav.signup"]"#);
    let mut session = Session::open(&file).unwrap();
    assert!(session.editor().state().diagnostics.is_empty());
    project(r#"["auth.submit", "nav.reset"]"#);
    session.reload().unwrap();
    let found = session.editor().state().diagnostics;
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("nav.signup"), "{found:?}");
}
