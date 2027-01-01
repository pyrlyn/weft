//! Undo and redo of an applied patch list (T69.3h). The stack stores documents, not inverse
//! patches. A rejected list leaves both stacks as they were. A change that alters the canonical
//! markup pushes the previous document and clears redo.

use std::path::Path;

use serde_json::Value as Json;
use weft_core::{Diagnostic, Document, serialize};

use crate::{Editor, EditorError};

/// One open screen and the documents an edit can return to.
pub struct Session {
    editor: Editor,
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// Canonical markup of the last [`open`](Self::open) or successful [`save`](Self::save) or
    /// [`reload`](Self::reload). Undo and redo set `dirty` from it.
    saved: String,
}

impl Session {
    /// Opens the markup at `path` the way [`Editor::open`] does, and remembers its canonical markup.
    pub fn open(path: &Path) -> Result<Session, EditorError> {
        let editor = Editor::open(path)?;
        let saved = serialize(editor.document());
        Ok(Session {
            editor,
            undo: Vec::new(),
            redo: Vec::new(),
            saved,
        })
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// Applies patches. When the canonical markup changes, the previous document is pushed on
    /// the undo stack and the redo stack is cleared. A rejection leaves both stacks as they were.
    pub fn apply(&mut self, patches: &Json) -> Result<(), Vec<Diagnostic>> {
        let previous = self.editor.document_clone();
        let before = serialize(&previous);
        self.editor.apply(patches)?;
        if serialize(self.editor.document()) != before {
            self.undo.push(previous);
            self.redo.clear();
        }
        Ok(())
    }

    /// Saves the way [`Editor::save`] does. Undo and redo can still reach the documents from before.
    pub fn save(&mut self, path: Option<&Path>) -> Result<(), EditorError> {
        self.editor.save(path)?;
        self.saved = serialize(self.editor.document());
        Ok(())
    }

    /// Reads the file again the way [`Editor::reload`] does. Like an edit, a reload that changes
    /// the canonical markup can be undone and clears the redo stack.
    pub fn reload(&mut self) -> Result<(), EditorError> {
        let previous = self.editor.document_clone();
        self.editor.reload()?;
        let markup = serialize(self.editor.document());
        if markup != self.saved {
            self.undo.push(previous);
            self.redo.clear();
            self.saved = markup;
        }
        Ok(())
    }

    /// Restores the previous document. `dirty` is true when the restored markup differs from
    /// the markup last opened or saved. Returns false when the undo stack is empty.
    pub fn undo(&mut self) -> bool {
        exchange(
            &mut self.editor,
            &mut self.undo,
            &mut self.redo,
            &self.saved,
        )
    }

    /// Restores the document that [`undo`](Self::undo) put aside. `dirty` follows the same rule.
    /// Returns false when the redo stack is empty.
    pub fn redo(&mut self) -> bool {
        exchange(
            &mut self.editor,
            &mut self.redo,
            &mut self.undo,
            &self.saved,
        )
    }
}

/// Pops one document from `source` into the editor and pushes the editor's document onto `dest`.
fn exchange(
    editor: &mut Editor,
    source: &mut Vec<Document>,
    dest: &mut Vec<Document>,
    saved: &str,
) -> bool {
    let Some(document) = source.pop() else {
        return false;
    };
    dest.push(editor.document_clone());
    let dirty = serialize(&document) != saved;
    editor.replace_document(document, dirty);
    true
}
