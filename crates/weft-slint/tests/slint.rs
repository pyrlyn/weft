//! Weft → Slint → Weft over corpus screens and a fixture of the other mapped controls: the
//! generated `.slint` matches its reviewed golden file, compiles with the Slint compiler, and
//! reads back to the canonical document, which the Weft validator accepts. `WEFT_UPDATE_FIXTURES=1`
//! rewrites the golden files.

// A test crate: a failed unwrap or panic is a failed test, which is the point.
#![allow(clippy::unwrap_used, clippy::panic)]

mod common;

use weft_catalog::token_types;
use weft_core::{Mode, ValidateOptions, serialize, validate_document};
use weft_slint::{
    EmbeddedComponent, GenerateError, GenerateOptions, ImportError, ImportOptions,
    MAX_SOURCE_LENGTH, generate, generate_embedded, import_slint, read_slint, runtime,
};

use common::{document, exported_component, here, screens, setup};

/// Error-level diagnostics of the Slint compiler, and whether it built `component`.
fn compile(source: &str, component: &str) -> (Vec<String>, bool) {
    match runtime::compile(source, "fluent") {
        Ok(definition) => (vec![], definition.name() == component),
        Err(errors) => (errors, false),
    }
}

#[test]
fn generated_slint_matches_the_golden_files() {
    let (catalog, tokens) = setup();
    let update = std::env::var_os("WEFT_UPDATE_FIXTURES").is_some();
    for (name, path) in screens() {
        let doc = document(&std::fs::read_to_string(&path).unwrap(), &catalog, &tokens);
        let options = GenerateOptions {
            catalog: &catalog,
            tokens: &tokens,
            name: None,
        };
        let slint = generate(&doc, &options).unwrap();
        let golden = here(&format!("tests/fixtures/{name}.slint"));
        if update {
            std::fs::write(&golden, &slint).unwrap();
        }
        assert_eq!(slint, std::fs::read_to_string(&golden).unwrap(), "{name}");
    }
}

#[test]
fn generated_slint_compiles() {
    let (catalog, tokens) = setup();
    for (name, path) in screens() {
        let doc = document(&std::fs::read_to_string(&path).unwrap(), &catalog, &tokens);
        let options = GenerateOptions {
            catalog: &catalog,
            tokens: &tokens,
            name: None,
        };
        let slint = generate(&doc, &options).unwrap();
        let (errors, built) = compile(&slint, exported_component(&slint));
        assert!(errors.is_empty() && built, "{name}: {errors:#?}");
    }
}

#[test]
fn generated_slint_reads_back_to_the_canonical_document() {
    let (catalog, tokens) = setup();
    for (name, path) in screens() {
        let markup = std::fs::read_to_string(&path).unwrap();
        let doc = document(&markup, &catalog, &tokens);
        let gen_options = GenerateOptions {
            catalog: &catalog,
            tokens: &tokens,
            name: None,
        };
        let slint = generate(&doc, &gen_options).unwrap();
        let options = ImportOptions {
            catalog: &catalog,
            tokens: &tokens,
        };
        let back = import_slint(&slint, &options).unwrap();
        assert_eq!(serialize(&back), markup, "{name}");
        let types = token_types(&tokens);
        let checked = ValidateOptions {
            catalog: Some(&catalog),
            mode: Mode::Strict,
            tokens: Some(&types),
            actions: None,
        };
        assert!(validate_document(&back, &checked).is_empty(), "{name}");
        // A reindented file is the same file.
        let indented: String = slint.lines().map(|l| format!("  {l}\n")).collect();
        assert_eq!(import_slint(&indented, &options).unwrap(), back, "{name}");
    }
}

#[test]
fn a_named_screen_keeps_its_name_through_the_round_trip() {
    let (catalog, tokens) = setup();
    let markup = std::fs::read_to_string(here("../../corpus/login/screen.weft")).unwrap();
    let doc = document(&markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: Some("sign-in"),
    };
    let slint = generate(&doc, &options).unwrap();
    assert!(slint.contains("export component SignInScreen inherits Window"));
    let import = ImportOptions {
        catalog: &catalog,
        tokens: &tokens,
    };
    assert_eq!(serialize(&import_slint(&slint, &import).unwrap()), markup);
}

#[test]
fn a_bound_heading_level_is_refused_with_its_path() {
    let (catalog, tokens) = setup();
    let markup =
        r#"<screen id="s" weft="0.1"><heading id="h" level="{$.n}">Title</heading></screen>"#;
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let Err(GenerateError::Unsupported(problems)) = generate(&doc, &options) else {
        panic!("a bound heading level must be refused");
    };
    assert_eq!(problems[0].path, "heading#h");
}

#[test]
fn ids_that_slint_reads_as_one_are_refused() {
    let (catalog, tokens) = setup();
    let markup =
        r#"<screen id="s" weft="0.1"><text id="a-b">A</text><text id="a_b">B</text></screen>"#;
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let Err(GenerateError::Unsupported(problems)) = generate(&doc, &options) else {
        panic!("clashing ids must be refused");
    };
    assert_eq!(problems[0].path, "text#a_b");
}

#[test]
fn document_text_cannot_escape_its_string_literal() {
    let (catalog, tokens) = setup();
    let markup = r#"<screen id="s" weft="0.1"><text id="t">"; } export component X { \{root.y} &#10;</text></screen>"#;
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let slint = generate(&doc, &options).unwrap();
    let (errors, built) = compile(&slint, "SScreen");
    assert!(errors.is_empty() && built, "{errors:#?}");
    assert_eq!(
        slint.lines().filter(|l| l.starts_with("export ")).count(),
        1
    );
}

#[test]
fn edited_or_foreign_slint_is_not_taken_for_its_comment() {
    let (catalog, tokens) = setup();
    let markup = std::fs::read_to_string(here("../../corpus/login/screen.weft")).unwrap();
    let doc = document(&markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let slint = generate(&doc, &options).unwrap();
    let import = ImportOptions {
        catalog: &catalog,
        tokens: &tokens,
    };
    let edited = slint.replace("text: \"Sign in\";", "text: \"Log in\";");
    assert!(matches!(
        import_slint(&edited, &import),
        Err(ImportError::Edited)
    ));
    let tampered = slint.replace(
        "// <screen id=\"login\" label=\"Sign in\"",
        "// <screen id=\"login\" label=\"Other\"",
    );
    assert!(matches!(
        import_slint(&tampered, &import),
        Err(ImportError::Edited)
    ));
    let foreign = "export component A inherits Window {}\n";
    assert!(matches!(
        import_slint(foreign, &import),
        Err(ImportError::NoSource)
    ));
    let broken = "// weft:source slint\n// <screen id=\"s\">\n";
    assert!(matches!(
        import_slint(broken, &import),
        Err(ImportError::Invalid(_))
    ));
    let long = " ".repeat(MAX_SOURCE_LENGTH + 1);
    assert!(matches!(
        import_slint(&long, &import),
        Err(ImportError::TooLong)
    ));
}

#[test]
fn a_fragment_use_is_generated_as_its_expansion() {
    let (mut catalog, tokens) = setup();
    let fragment = r#"<fragment weft="0.2"><param name="back" type="action"/><stack id="bar"><button id="back" on-press="{$back}">Back</button></stack></fragment>"#;
    let fragment = document(fragment, &catalog, &tokens);
    catalog
        .fragments
        .insert("header".into(), weft_core::Fragment::new(fragment));
    let markup = r#"<screen id="s" weft="0.2"><use id="top" fragment="header" on-back="nav.back"/></screen>"#;
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let source = generate(&doc, &options).unwrap();
    assert!(source.contains("top--back := Button"), "{source}");
    assert!(
        source.contains(r#"root.perform("nav.back", "top/back");"#),
        "{source}"
    );
    let (errors, built) = compile(&source, exported_component(&source));
    assert!(built, "{errors:?}");
    // The source comment keeps the use, so the file reads back to the screen as written.
    let import = ImportOptions {
        catalog: &catalog,
        tokens: &tokens,
    };
    assert_eq!(import_slint(&source, &import).unwrap(), doc);
}

#[test]
fn layout_props_read_back_without_the_source_comment() {
    let (catalog, tokens) = setup();
    let markup = r#"<screen id="lay" weft="0.1">
  <stack id="row" direction="row" gap="{token.space.sm}" justify="space-between" padding="{token.space.md}" max-width="{token.size.sm}">
    <text id="a">A</text>
    <button id="b" grow="true">B</button>
    <text id="c">C</text>
  </stack>
</screen>
"#;
    let doc = document(markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: None,
    };
    let slint = generate(&doc, &options).unwrap();
    assert!(slint.contains("alignment: LayoutAlignment.space-between;"));
    assert!(slint.contains("horizontal-stretch: 1;"));
    assert!(slint.contains("padding:"));
    assert!(slint.contains("max-width:"));
    // Drop the source comment: the properties alone must give the layout props back.
    let bare: String = slint
        .lines()
        .filter(|l| !l.starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let import = ImportOptions {
        catalog: &catalog,
        tokens: &tokens,
    };
    let back = read_slint(&bare, &import).document;
    let row = &back.root.children[0];
    let weft_core::Child::Node(row) = row else {
        panic!("expected a node");
    };
    assert_eq!(
        row.props.get("justify"),
        Some(&weft_core::Value::String("space-between".into()))
    );
    assert_eq!(
        row.props.get("padding"),
        Some(&weft_core::Value::Token("space.md".into()))
    );
    assert_eq!(
        row.props.get("max-width"),
        Some(&weft_core::Value::Token("size.sm".into()))
    );
    let weft_core::Child::Node(button) = &row.children[1] else {
        panic!("expected a node");
    };
    assert_eq!(
        button.props.get("grow"),
        Some(&weft_core::Value::Bool(true))
    );
}

/// One host window holding the embedded components, the shape milestone 2 compiles.
fn host_of(parts: &[EmbeddedComponent]) -> String {
    let mut imports = std::collections::BTreeSet::new();
    for part in parts {
        imports.extend(part.imports.iter().copied());
    }
    let mut out = String::new();
    if !imports.is_empty() {
        let list: Vec<&str> = imports.into_iter().collect();
        out.push_str(&format!(
            "import {{ {} }} from \"std-widgets.slint\";\n\n",
            list.join(", ")
        ));
    }
    for part in parts {
        out.push_str(&part.source);
        if !part.source.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str("export component Host inherits Window {\n");
    for part in parts {
        out.push_str(&format!("    {} {{}}\n", part.name));
    }
    out.push_str("}\n");
    out
}

#[test]
fn an_embedded_screen_compiles_inside_a_host_window() {
    let (catalog, tokens) = setup();
    let mut embedded = Vec::new();
    let mut refused = Vec::new();
    for (name, path) in screens() {
        let doc = document(&std::fs::read_to_string(&path).unwrap(), &catalog, &tokens);
        let options = GenerateOptions {
            catalog: &catalog,
            tokens: &tokens,
            name: None,
        };
        match generate_embedded(&doc, &options) {
            Ok(part) => {
                assert!(
                    part.source.contains(&format!(
                        "\n\ncomponent {} inherits Rectangle {{\n",
                        part.name
                    )),
                    "{name}"
                );
                assert!(
                    part.source.starts_with("// weft:source slint embed\n"),
                    "{name}"
                );
                let back = import_slint(
                    &part.source,
                    &ImportOptions {
                        catalog: &catalog,
                        tokens: &tokens,
                    },
                );
                assert_eq!(serialize(&back.unwrap()), serialize(&doc), "{name}");
                assert!(!part.source.contains("inherits Window"), "{name}");
                assert!(!part.source.contains("export component"), "{name}");
                let host = host_of(std::slice::from_ref(&part));
                let (errors, built) = compile(&host, "Host");
                assert!(errors.is_empty() && built, "{name}: {errors:#?}\n{host}");
                embedded.push((name, part));
            }
            Err(GenerateError::Unsupported(problems)) => {
                assert!(
                    problems
                        .iter()
                        .all(|problem| problem.message.contains("MenuBar")),
                    "{name}: {problems:?}"
                );
                assert!(generate(&doc, &options).is_ok(), "{name}");
                refused.push(name);
            }
            Err(error) => panic!("{name}: {error}"),
        }
    }
    // Corpus screens that carry a menu: a MenuBar cannot leave the Window form.
    assert_eq!(refused, ["inbox", "menu"]);
    let login = embedded
        .iter()
        .find(|(name, _)| name == "login")
        .expect("login");
    assert!(
        login
            .1
            .source
            .contains("accessible-role: AccessibleRole.main;")
    );
    assert!(login.1.source.contains("accessible-label: \"Sign in\";"));
    assert!(
        login
            .1
            .source
            .contains("preferred-width: login.preferred-width;")
    );
    assert!(login.1.source.contains("width: 100%;"));
    assert!(!login.1.source.contains("title:"));
    let other = embedded
        .iter()
        .find(|(name, _)| name != "login")
        .expect("a second screen");
    let host = host_of(&[login.1.clone(), other.1.clone()]);
    let (errors, built) = compile(&host, "Host");
    assert!(errors.is_empty() && built, "{errors:#?}\n{host}");
}

#[test]
fn an_embedded_screen_reads_back_only_as_itself() {
    let (catalog, tokens) = setup();
    let markup = std::fs::read_to_string(here("../../corpus/login/screen.weft")).unwrap();
    let doc = document(&markup, &catalog, &tokens);
    let options = GenerateOptions {
        catalog: &catalog,
        tokens: &tokens,
        name: Some("sign-in"),
    };
    let import = ImportOptions {
        catalog: &catalog,
        tokens: &tokens,
    };
    let source = generate_embedded(&doc, &options).unwrap().source;
    assert!(source.starts_with("// weft:source slint embed name=sign-in\n"));
    assert!(source.contains("\ncomponent SignInScreen inherits Rectangle {\n"));
    assert_eq!(serialize(&import_slint(&source, &import).unwrap()), markup);

    let edited = source.replace("text: \"Sign in\"", "text: \"Log in\"");
    assert_ne!(edited, source);
    // The mark belongs to one form: with it, or without it, on the other form is an edit.
    let unmarked = source.replace(" embed name=sign-in", " name=sign-in");
    let window = generate(&doc, &options).unwrap();
    let marked = window.replace(" name=sign-in", " embed name=sign-in");
    for changed in [edited, unmarked, marked] {
        assert!(
            matches!(import_slint(&changed, &import), Err(ImportError::Edited)),
            "{changed}"
        );
    }
}
