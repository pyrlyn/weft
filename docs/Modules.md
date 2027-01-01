---
title: "Modules"
tags:
  - weft
  - module
---

# Modules

Every crate, package, plugin and support folder of the repository: what it is for, where it starts and what it depends on. [How it works](how-it-works.md) explains how the main ones fit together; this page is the complete list.

The rules of the format live in Rust (`crates/`). The TypeScript packages (`packages/`) call that code through WebAssembly or a native addon and add what surrounds the rules: rendering, design tools, the MCP server. The plugins (`plugins/`) put those tools into editors and design tools.

## Rust crates

The Cargo workspace is `crates/*`; its default member is `weft-cli`. The arrows below are the normal (non-test) dependencies between the crates, as `cargo metadata` reports them. A dashed arrow is an optional dependency behind a crate feature.

```mermaid
flowchart BT
  catalog["weft-catalog"] --> core["weft-core"]
  import["weft-import"] --> core
  interop["weft-interop"] --> core
  interop --> import
  web["weft-web"] --> catalog
  web --> import
  swiftui["weft-swiftui"] --> catalog
  swiftui --> import
  winui["weft-winui"] --> catalog
  winui --> import
  slint["weft-slint"] --> catalog
  slint -.-> import
  binding["weft-binding"] --> catalog
  binding -.-> web
  wasm["weft-wasm"] --> binding
  node["weft-node"] --> binding
  cli["weft-cli"] --> interop
  cli --> web
  cli --> swiftui
  cli --> winui
  cli --> slint
  studio["weft-studio"] --> slint
  ffi["weft-studio-ffi"] --> studio
```

The diagram leaves out the edges a crate already has through another one (every crate depends on `weft-core`).

### weft-core

The semantic model of [SPEC.md](../SPEC.md) and everything that reads, writes, checks and edits it: the parser, the serializer, canonical JSON, the validator, patches, loop expansion and `explain`. Pure functions over strings and values with no input or output, so the same crate builds for the CLI, WebAssembly and the native addon. It depends on no other crate of the workspace.

- Entry point: [`crates/weft-core/src/lib.rs`](../crates/weft-core/src/lib.rs), which exports `parse`, `validate`, `serialize`, `canonicalize`, `apply_patches`, `expand` and `explain`.
- Tests: `crates/weft-core/tests/`, including the differential fixtures (`tests/fixtures/differential.json`) that the WebAssembly build must also satisfy, and `tests/codes.rs`, which reads `SPEC.md`.

### weft-catalog

The core catalog, the design token loader, the catalog version diff, the project file (`weft.json`) and the JSON Schema of the documents a catalog admits. Pure functions over JSON values, except the `files` module, which reads a project from disk for the native tools.

- Entry point: [`crates/weft-catalog/src/lib.rs`](../crates/weft-catalog/src/lib.rs) (`core_catalog`, `diff_catalogs`, `document_schema`, `check_catalogs`, `check_documents`, `project_file_schema`).
- The settings table of the project file is `src/settings.rs`; it generates [`schemas/weft.schema.json`](../schemas/weft.schema.json).
- Depends on `weft-core`.

### weft-import

What every importer shares: the loss table, the import limits, generated ids, literal text, stand-ins for required props, the URL allowlist, the role tree (`Sem`) that sources are reduced to before the catalog is consulted, the `weft:source` comment generators leave for their importers, the repair of a tree in lenient mode, and the Custom Elements Manifest importer (`import_cem`). It holds no parser of its own, so importers of other platforms reuse it without a web parser.

- Entry point: [`crates/weft-import/src/lib.rs`](../crates/weft-import/src/lib.rs).
- Depends on `weft-core`.

### weft-web

Weft and the web, both ways: generators that write HTML and CSS, React, SolidJS and Lit, and importers that read HTML and JSX source into a document with a loss table.

- Entry point: [`crates/weft-web/src/lib.rs`](../crates/weft-web/src/lib.rs) (`to_html`, `tokens_css`, `to_jsx`, `from_dom`, `import_html`, `import_jsx`).
- The mapping is described in [`crates/weft-web/README.md`](../crates/weft-web/README.md).
- Depends on `weft-core`, `weft-catalog` and `weft-import`.

### weft-swiftui

`generate` prints one Swift file per screen for iOS 17 and macOS 14 or later, and `import_swiftui` reads Swift source back into a document with a loss table. The importer is behind the crate feature `import`, which is on by default; it parses Swift with tree-sitter, whose C sources do not build for `wasm32-unknown-unknown`.

- Entry point: [`crates/weft-swiftui/src/lib.rs`](../crates/weft-swiftui/src/lib.rs); the mapping is in [`crates/weft-swiftui/README.md`](../crates/weft-swiftui/README.md).
- Depends on `weft-core`, `weft-catalog` and `weft-import`.

### weft-slint

`generate` prints one `.slint` component per screen for Slint 1.x, and `import_slint` reads such a file back into the document it came from. `generate_embedded` prints a screen as a component without a window, and `assemble_canvas` places several of them in one window with pan, zoom, rulers and a grid. Two crate features add more: `import` reads a file that `import_slint` rejects from the Slint syntax tree (`read_slint`), and `runtime` compiles the generated source with the Slint interpreter and fills it with sample data. Without features the crate pulls in no Slint crate.

- Entry point: [`crates/weft-slint/src/lib.rs`](../crates/weft-slint/src/lib.rs); the mapping is in [`crates/weft-slint/README.md`](../crates/weft-slint/README.md).
- Depends on `weft-core` and `weft-catalog`, and on `weft-import` with the `import` feature.

### weft-winui

`generate` writes one XAML `Page` per screen for the Windows App SDK, bound with `{x:Bind}` to a generated C# view model; `helpers` writes the shared `Weft.cs`; `import_winui` reads a generated page back from its source comment, and `read_winui` (feature `import`) reads a page element by element. The crate is pure Rust and does not need Windows to build.

- Entry point: [`crates/weft-winui/src/lib.rs`](../crates/weft-winui/src/lib.rs); the design is [Design: Weft to WinUI 3 and back](winui-design.md), the mapping [`crates/weft-winui/README.md`](../crates/weft-winui/README.md).
- `crates/weft-winui/windows/` holds a .NET project (`WeftScreens.csproj`) that CI builds on Windows.
- Depends on `weft-core`, `weft-catalog` and `weft-import`.

### weft-interop

Conversions to and from other agent UI formats: A2UI messages (`a2ui`) and json-render specs (`json_render`). Documents convert by value; what a format cannot say comes back as the losses every importer reports.

- Entry point: [`crates/weft-interop/src/lib.rs`](../crates/weft-interop/src/lib.rs).
- Depends on `weft-core` and `weft-import`.

### weft-cli

The `weft` program: `validate`, `fmt`, `explain`, `schema`, `import-cem`, and the generators and importers of the crates above. The project file found above a document, or given with `--project`, supplies the catalog, tokens, actions, data schema and settings; a flag overrides the project, which overrides the default. Exit codes are 0 for success, 1 for diagnostics with errors and 2 for a usage or input/output failure.

- Entry point: [`crates/weft-cli/src/main.rs`](../crates/weft-cli/src/main.rs), with one file per target (`swiftui.rs`, `slint.rs`, `winui.rs`, `web.rs`, `a2ui.rs`, `cem.rs`, `schema.rs`).
- Guide: [The `weft` command](cli.md). `crates/weft-cli/tests/cli.rs` runs the real binary.
- Depends on `weft-core`, `weft-catalog`, `weft-import`, `weft-interop`, `weft-web`, `weft-swiftui`, `weft-slint` and `weft-winui`.

### weft-binding

The functions behind `@weft/core` and `@weft/catalog`, as plain Rust over JSON text, so that both JavaScript engines answer alike. Its `tools` module holds the agent tools that the MCP server and the cox plugin serve, with their primer (`src/tools/primer.txt`). The crate feature `web` adds the web importers and generators.

- Entry point: [`crates/weft-binding/src/lib.rs`](../crates/weft-binding/src/lib.rs) (modules `api`, `boundary`, `tools` and, with the feature, `web`).
- Depends on `weft-core` and `weft-catalog`, and on `weft-import` and `weft-web` with the `web` feature.

### weft-wasm and weft-node

Two thin adapters of `weft-binding` to a JavaScript host. Each export reads JSON text, calls one function of `weft-binding` and returns JSON text.

- [`crates/weft-wasm`](../crates/weft-wasm/src/lib.rs) is the WebAssembly module (wasm-bindgen). `moon run root:wasm` builds it with wasm-pack into `packages/core/wasm/` and, with the `web` feature, into `packages/core/wasm-web/`. Both folders are generated and ignored by git.
- [`crates/weft-node`](../crates/weft-node/src/lib.rs) is the native Node and Bun addon (napi-rs). `moon run root:native` builds it for the host into `packages/core/native/`, also ignored by git.
- `packages/core/test/engines.test.ts` keeps the two export lists equal.

### weft-studio and weft-studio-ffi

The Rust side of WeftStudio, the desktop editor.

- [`crates/weft-studio`](../crates/weft-studio/src/lib.rs) is the document core: one screen opened from a `.weft` file with the project above it, edited by patch lists (SPEC §7) with undo and redo, saved canonical, and the input a Slint surface renders. `Canvas` places several screens as frames and keeps the view, which can snap to a 48-pixel grid, and the selection. It has no Slint crate. Depends on `weft-core`, `weft-catalog` and `weft-slint`.
- [`crates/weft-studio-ffi`](../crates/weft-studio-ffi/src/lib.rs) is the C ABI: the `ws_*` editor calls over `weft-studio` (open, save, `ws_reload`, `ws_apply_patches`, `ws_undo`, `ws_redo`, the state as JSON and the surface) and the `ws_canvas_*` calls over `Canvas` (a directory of screens, the view, the selection and hover, saving and reloading a frame), linked together with the `sb_*` surface calls of [slint-bindings](https://github.com/pyrlyn/slint-bindings), so a shell loads one Rust library. Everything a shell passes in is treated as untrusted; only the `abi` module holds unsafe code. Depends on `weft-studio` and `weft-slint`.

### weft-snapshots

Tests only. `tests/coverage.rs` checks that the corpus uses the whole catalog, and `tests/snapshots.rs` pins what every generator writes for every screen, so a change to any output is reviewed as a snapshot diff (`cargo insta review`).

## TypeScript packages

The packages are private workspace packages with no build step: Node runs the `.ts` sources directly. Each one is a moon project named after its folder, and its tests are in `<package>/test/*.test.ts`.

| Package | Purpose | Entry point | Depends on |
| --- | --- | --- | --- |
| `@weft/core` | Model types and the wrappers over the Rust core: `parse`, `validate`, `stringify`, patches, `expand`, data checks. `src/native.ts` chooses the native addon or the WebAssembly module at load time (`WEFT_ENGINE`). | [`packages/core/src/index.ts`](../packages/core/src/index.ts); also `./wasm`, `./web`, `./cem`, `./document-schema` and `./tools` | `zod`, and the generated `packages/core/wasm/` and `wasm-web/` |
| `@weft/catalog` | The core catalog as data (`src/core.ts`, exported as `catalog.json`), the token loader, the catalog diff and the project loader. `./node` finds and reads a project from disk. | [`packages/catalog/src/index.ts`](../packages/catalog/src/index.ts) | `@weft/core` |
| `@weft/render-react` | The reference renderer: a React tree (`render`, `WeftView`), a static page (`renderPage`) and the expected accessibility tree. | [`packages/render-react/src/index.ts`](../packages/render-react/src/index.ts) | `@weft/core`, `@weft/catalog`, React |
| `@weft/from-aria` | Importers from HTML (`fromDom`) and accessibility snapshots (`fromAriaSnapshot`). The work is done in Rust (`weft-web`, `weft-import`) through the web WebAssembly module; `src/engine.ts` is the only file that loads it. | [`packages/from-aria/src/index.ts`](../packages/from-aria/src/index.ts) | `@weft/core`, `@weft/render-react` |
| `@weft/to-jsx` | `toJsx`: a document as a self-contained React or SolidJS component or a Lit element, generated in Rust (`crates/weft-web/src/jsx`). | [`packages/to-jsx/src/index.ts`](../packages/to-jsx/src/index.ts) | `@weft/core` |
| `@weft/mcp` | The MCP server over stdio (`weft-mcp`). It serves the agent tools of `weft-binding` and draws previews with the reference renderer. | [`packages/mcp/src/server.ts`](../packages/mcp/src/server.ts), [`README`](../packages/mcp/README.md) | `@weft/core`, `@weft/catalog`, `@weft/render-react` |
| `@weft/design-md` | Design systems as Weft tokens: `fromDesignMd` and `fromTokensCss`. | [`packages/design-md/src/index.ts`](../packages/design-md/src/index.ts) | `yaml`; `@weft/catalog` in tests |
| `@weft/design-tool` | The part of the Weft and design-tool round trip that does not depend on the tool; Figma and Penpot share it. | [`packages/design-tool/src/index.ts`](../packages/design-tool/src/index.ts), [`README`](../packages/design-tool/README.md) | `@weft/core`, `@weft/catalog`, `@weft/from-aria` |
| `@weft/design-plugin` | The shell shared by the design-tool plugins: how a plugin is built and wired when its sandbox has no WebAssembly. | [`packages/design-plugin/src/index.ts`](../packages/design-plugin/src/index.ts), [`README`](../packages/design-plugin/README.md) | `@weft/core`, `@weft/catalog`, `@weft/design-tool` |
| `@weft/figma` | Weft screens to Figma and back, over a narrow subset of the Figma Plugin API (`src/api.ts`). | [`packages/figma/src/index.ts`](../packages/figma/src/index.ts), [`README`](../packages/figma/README.md) | `@weft/design-tool`, `@weft/core`, `@weft/catalog`, `@weft/from-aria` |
| `@weft/penpot` | The same for Penpot, over a subset of its plugin API. | [`packages/penpot/src/index.ts`](../packages/penpot/src/index.ts), [`README`](../packages/penpot/README.md) | `@weft/design-tool`, `@weft/core`, `@weft/catalog` |
| `@weft/visual` | Screenshot tests of every corpus screen on every target that draws pixels. Nothing imports it. | [`README`](../packages/visual/README.md) | `@weft/render-react`, `@weft/to-jsx`, `@weft/figma`, `@weft/penpot`, `@weft/core`, `@weft/catalog` |

## Plugins

| Folder | What it is | Guide |
| --- | --- | --- |
| [`plugins/shared`](../plugins/shared/build.ts) | The scripts (`scripts/`) and the Vite build that bundle them, with the MCP server and the WebAssembly core, into the committed `dist/` of the three plugins below and copy `AGENT-SPEC.md` next to them. Run it with `moon run shared:build`; a test fails while a copy is stale. | [AGENTS.md](../AGENTS.md) |
| [`plugins/claude-code`](../plugins/claude-code/README.md) | The Claude Code plugin: skills and the bundled MCP server. Its marketplace entry is `.claude-plugin/` at the root. | [The Claude Code plugin](claude-code-plugin.md) |
| [`plugins/cursor`](../plugins/cursor/README.md) | The Cursor plugin: skills, a rule and the MCP server. Its marketplace entry is `.cursor-plugin/` at the root. | [The Cursor plugin](cursor-plugin.md) |
| [`plugins/open-design`](../plugins/open-design/README.md) | The Open Design plugin: the same features plus a design-system mapper. | [The Open Design plugin](open-design-plugin.md) |
| [`plugins/figma`](../plugins/figma/README.md) | The Figma plugin: build a screen from `.weft`, export a frame back. It runs `@weft/figma`. | its README |
| [`plugins/penpot`](../plugins/penpot/README.md) | The Penpot plugin: the same two actions over `@weft/penpot`. There is no hosted copy; it is served locally. | its README |
| [`plugins/xcode`](../plugins/xcode/README.md) | A SwiftPM build tool plugin, a command plugin and a Source Editor Extension. It needs macOS with Xcode. | [Weft in Xcode](xcode-plugin.md) |
| [`plugins/cox`](../plugins/cox/README.md) | The agent tools as a plugin for [cox](https://github.com/pyrlyn/cox): a WebAssembly module built on `cox-plugin-sdk`. It is a Cargo workspace of its own, outside `crates/*`, and uses `weft-binding`, `weft-core` and `weft-catalog` by path. | its README |

## WeftStudio

[`studio/`](../studio/README.md) holds the native shells of the desktop editor around `crates/weft-studio-ffi`. `studio/macos` is the SwiftUI and AppKit app, generated into an Xcode project by XcodeGen; `studio/windows` is the WinUI 3 app in C#. `moon run studio:test` builds and tests each shell on its own platform and skips the other.

## Support folders

| Path | What is there |
| --- | --- |
| [`corpus/`](../corpus/README.md) | Reference screens. The benchmark uses twelve of them, each written in four formats with data and tasks (`corpus/tasks.json`). |
| [`bench/`](../bench/src/run.ts) | The benchmark harness; method and history are in [test.md](../test.md). |
| [`compat/`](../compat/README.md) | Fixtures for the versioning rules of the specification. |
| [`examples/project/`](../examples/project/weft.json) | A sample project: `weft.json`, catalogs, tokens, fragments, a data schema and screens. |
| [`schemas/`](../schemas/weft.schema.json) | The generated JSON Schema of `weft.json`. |
| [`tooling/`](../tooling/changed.ts) | The affected-checks script behind `moon run root:changed`; its rules are in `tooling/select.ts`. See [Development](development.md). |
| [`runtimes/`](../runtimes/vitest.config.ts) | The Vitest configuration that runs the `@weft/core` and `@weft/catalog` suites on Node, Deno, Bun and a browser (`moon run root:runtimes`). |
| `ci/cue/`, `scripts/ci/` | The CUE sources of the generated workflows in `.github/workflows/`, and the scripts those workflows run. |
