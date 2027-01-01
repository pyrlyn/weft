//! The inspector's edit: an attribute typed as text becomes one patch, a wrong value is a
//! diagnostic on the element and changes nothing, and undo gives the file back.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use weft_core::{Code, Value, format_value, has_errors};
use weft_studio::{Inspection, Session};

const SUBMIT: &str = "/screen#login/form#form/button#submit";
const TITLE: &str = "/screen#login/form#form/heading#title";
const FORM: &str = "/screen#login/form#form";

/// A directory of its own per test, removed afterwards. Nothing here writes into `corpus/`.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("weft-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn open(&self, markup: &str) -> Session {
        std::fs::write(self.file(), markup).unwrap();
        Session::open(&self.file()).unwrap()
    }

    fn file(&self) -> PathBuf {
        self.0.join("screen.weft")
    }

    /// What a save would leave on disk now.
    fn saved(&self, session: &mut Session) -> String {
        session.save(None).unwrap();
        std::fs::read_to_string(self.file()).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn corpus() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus");
    let mut screens: Vec<(String, String)> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("screen.weft"))
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.display().to_string(),
                std::fs::read_to_string(&path).unwrap(),
            )
        })
        .collect();
    screens.sort();
    assert!(!screens.is_empty());
    screens
}

fn login() -> String {
    let (_, markup) = corpus()
        .into_iter()
        .find(|(name, _)| name.contains("login"))
        .unwrap();
    markup
}

fn inspect(session: &Session, path: &str) -> Inspection {
    session.editor().inspect(path).unwrap()
}

fn prop(session: &Session, path: &str, name: &str) -> Option<Value> {
    inspect(session, path)
        .props
        .into_iter()
        .find_map(|(prop, value)| (prop == name).then_some(value))
}

#[test]
fn typed_text_becomes_the_value_the_catalog_declares() {
    let scratch = Scratch::new("set-prop-types");
    let mut session = scratch.open(&login());

    session.set_prop(TITLE, "level", Some("2")).unwrap();
    session.set_prop(SUBMIT, "submit", Some("false")).unwrap();
    session
        .set_prop(SUBMIT, "disabled", Some("{$.busy}"))
        .unwrap();
    session.set_prop(SUBMIT, "label", Some("{{x}")).unwrap();
    session
        .set_prop(
            &format!("{FORM}/stack#fields"),
            "gap",
            Some("{token.space.lg}"),
        )
        .unwrap();

    assert_eq!(prop(&session, TITLE, "level"), Some(Value::Number(2.0)));
    assert_eq!(prop(&session, SUBMIT, "submit"), Some(Value::Bool(false)));
    assert_eq!(
        prop(&session, SUBMIT, "disabled"),
        Some(Value::Bind {
            bind: "$.busy".into(),
            not: false
        })
    );
    assert_eq!(
        prop(&session, SUBMIT, "label"),
        Some(Value::String("{x}".into()))
    );
    assert_eq!(
        scratch.saved(&mut session),
        login()
            .replace("level=\"1\"", "level=\"2\"")
            .replace("space.md", "space.lg")
            .replace(
                "disabled=\"{!$.email}\" submit=\"true\"",
                "disabled=\"{$.busy}\" label=\"{{x}\" submit=\"false\""
            )
    );
}

#[test]
fn no_text_removes_the_attribute_and_an_event_takes_plain_text() {
    let scratch = Scratch::new("set-prop-event");
    let mut session = scratch.open(&login());

    session.set_prop(SUBMIT, "disabled", None).unwrap();
    session
        .set_prop(FORM, "on-submit", Some("auth.retry"))
        .unwrap();

    assert_eq!(prop(&session, SUBMIT, "disabled"), None);
    assert_eq!(
        inspect(&session, FORM).on,
        [("submit".to_owned(), "auth.retry".to_owned())]
    );

    // A reference is not an action name, and it must not reach the document as a binding.
    let rejected = session
        .set_prop(FORM, "on-submit", Some("{$.action}"))
        .unwrap_err();
    assert_eq!(rejected[0].code, Code::W216);
    assert_eq!(rejected[0].path, format!("{FORM}/@on-submit"));
}

#[test]
fn the_screen_takes_the_version_of_the_document() {
    let scratch = Scratch::new("set-prop-version");
    let mut session = scratch.open(&login());

    session
        .set_prop("/screen#login", "version", Some("1.2.0"))
        .unwrap();
    assert!(!has_errors(&session.editor().state().diagnostics));
    assert!(scratch.saved(&mut session).contains(" version=\"1.2.0\""));

    let rejected = session
        .set_prop("/screen#login", "version", Some("next"))
        .unwrap_err();
    assert_eq!(rejected[0].code, Code::W230);

    session.set_prop("/screen#login", "version", None).unwrap();
    assert_eq!(scratch.saved(&mut session), login());
}

#[test]
fn a_rejected_value_names_the_element_and_changes_nothing() {
    let scratch = Scratch::new("set-prop-reject");
    let mut session = scratch.open(&login());
    let before = inspect(&session, SUBMIT);

    for (path, name, text, code, at) in [
        (SUBMIT, "variant", "loud", Code::W203, "/@variant"),
        (SUBMIT, "disabled", "maybe", Code::W204, "/@disabled"),
        (SUBMIT, "variant", "{oops}", Code::W116, "/@variant"),
        (SUBMIT, "on-hover", "a.b", Code::W206, "/@on-hover"),
        // These two are refused as patches, whose own diagnostics point into the patch list.
        (SUBMIT, "id", "send", Code::W503, "/@id"),
        (SUBMIT, "no name", "x", Code::W503, "/@no name"),
    ] {
        let rejected = session.set_prop(path, name, Some(text)).unwrap_err();
        assert_eq!(rejected.len(), 1, "{name}: {rejected:?}");
        assert_eq!(rejected[0].code, code, "{name}");
        assert_eq!(rejected[0].path, format!("{path}{at}"));
    }
    let required = session
        .set_prop(
            "/screen#login/form#form/stack#fields/field#email",
            "label",
            None,
        )
        .unwrap_err();
    assert_eq!(required[0].code, Code::W205);

    assert_eq!(inspect(&session, SUBMIT), before);
    assert!(!session.editor().state().dirty);
    assert!(!session.undo(), "a rejected value is not a step");
    assert_eq!(scratch.saved(&mut session), login());
}

#[test]
fn a_path_without_an_element_or_an_id_is_a_diagnostic() {
    let scratch = Scratch::new("set-prop-path");
    let mut session = scratch.open(&login());

    let missing = session
        .set_prop(
            "/screen#login/form#form/button#submti",
            "variant",
            Some("danger"),
        )
        .unwrap_err();
    assert_eq!(missing[0].code, Code::W502);
    assert_eq!(missing[0].path, "/screen#login/form#form/button#submti");
    assert!(missing[0].hint.as_deref().unwrap().contains(SUBMIT));

    let mut session = scratch.open(&login().replace("button id=\"submit\"", "button"));
    let path = "/screen#login/form#form/button[2]";
    let unnamed = session
        .set_prop(path, "variant", Some("danger"))
        .unwrap_err();
    assert_eq!(
        (unnamed[0].code, unnamed[0].path.as_str()),
        (Code::W202, path)
    );
    assert!(!session.editor().state().dirty);
}

#[test]
fn a_parameter_of_a_used_fragment_has_the_type_the_fragment_declares() {
    let scratch = Scratch::new("set-prop-use");
    let mut session = scratch.open(
        r#"<screen id="s" label="S" weft="0.3">
  <fragment name="total-row">
    <param name="count" type="number"/>
    <progress id="body" label="Done" value="{$count}"/>
  </fragment>
  <use id="row" count="3" fragment="total-row"/>
</screen>
"#,
    );
    let row = "/screen#s/use#row";

    session.set_prop(row, "count", Some("4")).unwrap();

    assert_eq!(prop(&session, row, "count"), Some(Value::Number(4.0)));
}

#[test]
fn every_corpus_value_typed_as_written_is_no_edit() {
    for (name, markup) in corpus() {
        let scratch = Scratch::new("set-prop-same");
        let mut session = scratch.open(&markup);
        for layer in session.editor().layers() {
            let element = inspect(&session, &layer.path);
            for (prop, value) in &element.props {
                session
                    .set_prop(&layer.path, prop, Some(&format_value(value)))
                    .unwrap_or_else(|d| panic!("{name} {} {prop}: {d:?}", layer.path));
            }
            for (event, action) in &element.on {
                session
                    .set_prop(&layer.path, &format!("on-{event}"), Some(action))
                    .unwrap();
            }
            assert_eq!(inspect(&session, &layer.path), element, "{name}");
        }
        assert!(!session.undo(), "{name}");
        assert_eq!(scratch.saved(&mut session), markup, "{name}");
    }
}

#[test]
fn undo_gives_every_corpus_file_back_byte_for_byte() {
    for (name, markup) in corpus() {
        let scratch = Scratch::new("set-prop-undo");
        let mut session = scratch.open(&markup);
        let screen = session.editor().layers()[0].path.clone();

        session
            .set_prop(&screen, "label", Some("Edited & saved"))
            .unwrap();
        session.set_prop(&screen, "hidden", Some("true")).unwrap();
        let edited = scratch.saved(&mut session);
        assert!(edited.contains("label=\"Edited &amp; saved\""), "{name}");

        assert!(session.undo() && session.undo() && !session.undo());
        assert_eq!(scratch.saved(&mut session), markup, "{name}");
        assert!(session.redo() && session.redo() && !session.redo());
        assert_eq!(scratch.saved(&mut session), edited, "{name}");
    }
}

#[test]
fn an_element_lists_its_own_problems_only() {
    let scratch = Scratch::new("set-prop-problems");
    let session = scratch.open(
        &login()
            .replace("variant=\"primary\"", "variant=\"loud\"")
            .replace("state=\"idle\"", "state=\"resting\"")
            .replace("id=\"reset\"", "id=\"reset\" flavour=\"mint\""),
    );
    let problems = |path: &str| -> Vec<(Code, String)> {
        inspect(&session, path)
            .diagnostics
            .into_iter()
            .map(|d| (d.code, d.path))
            .collect()
    };
    let reset = format!("{FORM}/slot[footer]/link#reset");

    assert_eq!(
        problems(SUBMIT),
        [(Code::W203, format!("{SUBMIT}/@variant"))]
    );
    assert_eq!(problems(FORM), [(Code::W203, format!("{FORM}/@state"))]);
    assert_eq!(
        problems(&reset),
        [(Code::W402, format!("{reset}/@flavour"))]
    );
    assert_eq!(problems(TITLE), []);
    assert_eq!(problems("/screen#login"), []);
    assert_eq!(session.editor().state().diagnostics.len(), 3);
}
