//! The inspector's edit (T69.3j): one attribute of the element at a layer path, given as the text
//! a person types.

use serde_json::{Value as Json, json};
use weft_core::{Code, Diagnostic, attribute_type, did_you_mean, element_paths, read_value};

use crate::{Editor, Session};

impl Session {
    /// Sets the attribute `name` of the element at `path`, a path of [`Editor::layers`], with one
    /// SPEC §7 patch through [`Session::apply`], so it is one step of the history.
    /// `text` is the value as markup writes it, before XML escaping (SPEC §2.1): a literal the
    /// catalog types, `{$.path}`, `{!$.path}` or `{token.path}`. `None` removes the attribute.
    /// `on-<event>` takes the action name, and `version` of the screen is the document's version.
    /// A rejected value changes nothing, and its diagnostics name the element, not the patch.
    pub fn set_prop(
        &mut self,
        path: &str,
        name: &str,
        text: Option<&str>,
    ) -> Result<(), Vec<Diagnostic>> {
        let patch = patch(self.editor(), path, name, text)?;
        self.apply(&json!([patch])).map_err(|mut diagnostics| {
            for diagnostic in &mut diagnostics {
                // The caller never saw the patch list, so a pointer into it would tell it nothing.
                if diagnostic.path.starts_with("#/patches") {
                    diagnostic.path = format!("{path}/@{name}");
                }
            }
            diagnostics
        })
    }
}

fn patch(
    editor: &Editor,
    path: &str,
    name: &str,
    text: Option<&str>,
) -> Result<Json, Vec<Diagnostic>> {
    let document = editor.document();
    let elements = element_paths(document);
    let Some((node, _)) = elements.iter().find(|(_, at)| at == path) else {
        return Err(vec![
            Diagnostic::new(
                Code::W502,
                path,
                "No element is at this path.",
                "the path of an element in the layers list",
            )
            .hint_opt(did_you_mean(path, elements.iter().map(|(_, at)| at))),
        ]);
    };
    if name == "version" && std::ptr::eq(*node, &document.root) {
        return Ok(json!({ "op": "set-version", "value": text }));
    }
    let Some(id) = &node.id else {
        return Err(vec![
            Diagnostic::new(
                Code::W202,
                path,
                format!("<{}> has no id, so no patch can name it.", node.kind),
                "id=\"…\"",
            )
            .hint("add a document-unique id"),
        ]);
    };
    let value = match text {
        None => Json::Null,
        // Event attributes are plain text (SPEC §2.1).
        Some(text) if name.starts_with("on-") => json!(text),
        Some(text) => {
            let ty = attribute_type(document, editor.catalog(), node, name);
            let value = read_value(text, ty).map_err(|bad| {
                vec![
                    Diagnostic::new(
                        Code::W116,
                        format!("{path}/@{name}"),
                        bad.message,
                        "{$…}, {!$…}, {token.…} or a literal starting with {{",
                    )
                    .got(text)
                    .hint(bad.hint),
                ]
            })?;
            json!(value)
        }
    };
    Ok(json!({ "op": "set", "id": id, "prop": name, "value": value }))
}
