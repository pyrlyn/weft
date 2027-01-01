# Weft — instructions for agents

**What this is.** An open format for describing UI that AI agents can read, write, validate and patch: strict XML-subset markup for models, canonical JSON for tools, one closed vocabulary defined by a catalog. This repository holds the specification and the Rust core, with TypeScript wrappers over WebAssembly and a native addon.

If an `AGENTS.md` or `CLAUDE.md` exists higher in the tree, follow it too; on conflict, ask the creator.

## Read first

- `SPEC.md` — the format. It is the contract; code follows it, never the other way round.
- `AGENT-SPEC.md` — the format as an AI agent uses it: writing, patching, repairing each diagnostic.
- `plan.md` — active tasks and their execution plans.
- `research.md` — prior art and the reasons behind the design.

## Rules

- **The spec changes first.** A behaviour change that the spec does not describe starts with a `SPEC.md` edit in the same commit.
- **`AGENT-SPEC.md` stays current.** A change to `SPEC.md`, the core catalog, the diagnostic codes, the patch operations or the MCP tools updates `AGENT-SPEC.md` in the same commit, and the tools' primer (`crates/weft-binding/src/tools/primer.txt`) must not contradict it. `bench/test/agent-spec.test.ts` catches a missing component or code and an example that no longer validates; the rest is on the author of the change. The benchmark's Weft primer (`bench/src/primers.ts`) changes only as a method change recorded in `test.md`.
- **`packages/core/src/model.ts` is the shared contract.** Change it only together with `SPEC.md`.
- **Documents are untrusted input.** Parsers and validators never throw on bad input; they return diagnostics. No `eval`, no dynamic code, no network access from a document.
- **Diagnostics are an API.** A published code never changes meaning. Every diagnostic carries path, expectation and, where one exists, a hint.
- **TypeScript has no build step.** Node runs the TypeScript sources directly (type stripping), so only erasable syntax: no `enum`, no `namespace`, no parameter properties. Import with the `.ts` extension. The one exception is the plugins: Claude Code, Cursor and Open Design each copy only their own plugin folder into their caches, so the scripts and MCP server (with the WebAssembly core) in `plugins/shared` are bundled with Vite into the committed `dist/` of `plugins/claude-code`, `plugins/cursor` and `plugins/open-design`, from one build (`moon run shared:build`; a test fails while any `dist/` or `AGENT-SPEC.md` copy is stale). Never edit `dist/` by hand, and never add a second copy of the scripts to a plugin.
- **`@weft/core` and `@weft/catalog` run on the Rust core.** Their checks live in `crates/weft-core` and `crates/weft-catalog`; `crates/weft-binding` holds the JSON-text functions both engines call, `crates/weft-wasm` and `crates/weft-node` (napi-rs) are their thin stubs, and `moon run root:wasm` (wasm-pack) generates `packages/core/wasm/` and, with the web importers and generators of `crates/weft-web` (`@weft/from-aria`, `@weft/to-jsx`), `packages/core/wasm-web/` (loaded by `@weft/core/web`); both are gitignored. The plugin bundles redirect the core loader to the web one and ship that module only. The native addon (`moon run root:native`, host build into gitignored `packages/core/native/`) is chosen at load time by `packages/core/src/native.ts`: `WEFT_ENGINE=auto` (default) uses it when built and loadable, `native` insists on it with a warning on fallback, `wasm` skips it; a broken addon always warns and falls back to the module, and the plugin bundles have none, so they stay on WebAssembly. A change to an export goes into both stubs (`packages/core/test/engines.test.ts` compares the lists). Every `test` task and `root:typecheck` depend on the module, so `moon` rebuilds the module when a crate changes; running Vitest directly needs it built first. A behaviour change goes into the Rust crates, never into a TypeScript copy.
- **Every new tool option gets a `weft.json` key in the same change.** A flag of the CLI, an argument of a script or an MCP server setting that a user can choose is also a setting of the project file: a row in `SPEC.md` §10.6, an entry in the table of `crates/weft-catalog/src/settings.rs` (`WEFT_UPDATE_FIXTURES=1 cargo test -p weft-catalog --test schema` regenerates `schemas/weft.schema.json`), and the tool reading it with the precedence argument > `weft.json` > default. A new export or import target adds its section under `export.<target>` or `import.<target>`.
- **Tests** run with Vitest (`describe`, `test`, hooks from `vitest`) and assert with `node:assert/strict`; property tests use `fast-check`. Vitest has no subtests: one `describe` per case with a `test` per check. One `vitest.config.ts` at the root serves every package. Test files live in `<package>/test/*.test.ts`.
- **Measurement history.** Every benchmark run that is kept, full or partial, adds one row to the History table in `test.md` in the same commit as its raw results in `bench/results/`: date, commit the run used, provider and model, run, samples, headline rates, results file, notes. Rows are never edited or removed; a re-score or a rerun adds a new row. A change to the method (tasks, checks, prompt, criteria) updates the method sections of `test.md` in the same commit.
- **Layout.** `crates/` (the Rust core, catalog, CLI, `weft-binding` layer with its `weft-wasm` and `weft-node` bindings, the `weft-swiftui` and `weft-slint` generators and importers, the `weft-winui` WinUI 3 generator and its read-back (T105), the `weft-web` HTML, React, SolidJS and Lit generators and the HTML, React and SolidJS importers, `weft-import`, the parts every importer shares, `weft-interop`, the conversions to and from A2UI and json-render, `weft-studio`, the document core of the WeftStudio desktop editor (T69), with no Slint crate, and `weft-studio-ffi`, its `ws_*` C ABI linked with slint-bindings' `sb_*` surface into the one library each shell loads), `packages/core` (model types, the WebAssembly wrappers, CLI), `packages/catalog` (core catalog and tokens), `packages/figma`, `packages/penpot` and `packages/design-*` (design-tool plugins), `corpus/` (reference screens in every compared format), `bench/` (benchmark harness), `tooling/` (the affected-checks script, `moon run root:changed`), `studio/` (WeftStudio's native shells around `weft-studio-ffi`: `studio/macos`, SwiftUI and AppKit, built and tested by `studio:test` on Apple Silicon with Xcode and XcodeGen only, and `studio/windows`, WinUI 3 in C#, built and tested by `studio:test` on Windows only), `plugins/xcode` (Swift: the SwiftPM and Xcode plugins and the Source Editor Extension; it needs macOS with Xcode, its tests skip elsewhere, and it takes `weft` from the artifact bundle that `moon run xcode-plugin:bundle` builds).

## Documentation

Docs and specs are kept in Obsidian format. The repository root is the vault (`.obsidian/`);
notes live in `docs/` and start from `docs/Home.md`.

- Every note starts with YAML frontmatter: `title` and `tags` (the repository name plus the note
  type: `moc`, `overview`, `architecture`, `module`, `guide`, `reference`, `spec`, `research` or
  `adr`).
- Link notes with relative Markdown links (`[text](Other.md#heading)`), not wiki-links: `docs/`
  is published to the website by the Website workflow (`.github/workflows/website.yml`), which
  renders Markdown links only.
  `.obsidian/app.json` sets `useMarkdownLinks` so Obsidian writes them this way.
- Every new note is linked from `docs/Home.md` or from a note it links to. No orphan notes and no
  broken wiki-links.
- `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, the changelog and the plan files stay plain GitHub
  Markdown.
- A change that alters behavior a note describes updates that note in the same pull request.

## Commands

```bash
mise install       # every program, at the pinned versions
pnpm install
moon run root:changed # the iteration loop: only the checks the change affects (`-- --dry-run` prints the plan)
moon ci            # typecheck, lint, every package's tests (cached); `pnpm run ci` does the same
moon run core:test # one package
# one file, from the package folder: pnpm exec vitest run --config ../../vitest.config.ts test/<file>.test.ts
moon run root:fmt  # format
```

**Iterate with `moon run root:changed`, merge on the full check.** `tooling/changed.ts` diffs the working tree against the merge base with `main`, then runs the Rust tests of the changed crates and their dependents (nextest `rdeps()`, clippy on the same crates) and the TypeScript projects the change reaches, only the Vitest tests that import a changed module where imports are the link. It falls back to the full check, saying why, when the change set cannot be computed or a lockfile, toolchain pin, moon or workspace configuration changed. Its rules live in `tooling/select.ts` (tests in `tooling/test/`); a task whose declared inputs name files its sources do not, or a test that reads a sibling package by a path the scan in `changed.ts` cannot see, makes the selection miss it, so fix the declaration rather than the loop. Before a merge, run the full check, which must exit 0:

```bash
moon run :test root:typecheck root:lint root:rust-test root:rust-lint root:runtimes
```

**Workflow lint.** arbitre, hk and shellcheck are pinned in `mise.toml`. `.github/arbitre.yaml` applies the default profile and the baseline `.github/arbitre-baseline.json`; `hk.pkl` runs arbitre as a pre-push hook:

```bash
mise x -- arbitre                  # lint workflows, composite actions, dependabot.yml
mise x -- arbitre --baseline-write # refresh the baseline after fixing findings
mise x -- hk install --mise            # install the pre-push hook once per clone
```

**SwiftUI screenshots and the simulator.** `packages/visual/test/swiftui.test.ts` drives one iOS Simulator app id, so concurrent runs must not share a device. `WEFT_SIMULATOR=shared` (default) serialises runs on one device with a lock in `~/Library/Caches/weft-visual/`; `WEFT_SIMULATOR=own` gives your worktree a device named `weft-visual-<worktree folder>`. When you work in a worktree while other agents may run the suite, use `own`, and delete the device with `xcrun simctl delete weft-visual-<folder>` when you remove the worktree (list them with `xcrun simctl list devices | grep weft-visual-`). Details in `packages/visual/README.md`.

Tasks live in `moon.yml` (root checks) and `.moon/tasks/all.yml` (the `test` task every package inherits). A task's `inputs` must list every file it reads, or moon serves a stale cached result. The converse also holds: a folder that a run writes into must be excluded from the globs that cover it (`!**/node_modules/**`, `!/packages/core/native/**` and `!/packages/visual/diffs/**` are in the inherited `test` task), or the run changes its own hash and is never served from the cache. Check a new task with two runs in a row. `root:wasm` and `root:native` list the crates they are built from (the file groups in the root `moon.yml`), not `crates/**/*`; `tooling/test/inputs.test.ts` compares the lists with `cargo metadata` and with the `include_str!` paths in the sources, so a new dependency or include fails the test until the groups are updated.

## CI workflows

`.github/workflows/*.yml` are generated from the CUE package in `ci/cue`, which takes the shared
rules from [pyrlyn/ci](https://github.com/pyrlyn/ci). Edit the CUE, never the YAML:

```bash
bash ci/cue/gen.sh         # write the workflows
bash ci/cue/gen.sh check   # fail when they differ
bash ci/cue/gen.sh update  # take the newest pyrlyn/ci, then write them
```
