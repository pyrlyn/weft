---
title: "Remaining work"
tags:
  - weft
  - reference
---

# Remaining work

State as of 2026-12-31. The format, the Rust core, the command line, the MCP server, the importers and exporters and the editor plugins are in the tree and described in the [documentation map](Home.md). There is no stable release yet ([Status](Status.md)). What is left is the evaluation bar, the last checks of the Figma plugin and the desktop editor, WeftStudio, whose document core is ahead of its user interface.

The task cards in [plan.md](../plan.md) stay the record of detail; this note is a summary. P1 blocks a dependable next version, P2 is planned scope and P3 is polish.

## P1

- [ ] **Package tests in the merge gate.** The gate on `main` currently skips its package tests through the `SKIP_CI_TESTS` switch, so a green run covers static checks, the Rust checks and the runtime checks only. Done when the package tests run on every pull request again, `studio:test` included, or the reason for leaving them out is written down in [Development](development.md). This also closes card T903. Source: [pipeline.yml](https://github.com/pyrlyn/weft/blob/main/.github/workflows/pipeline.yml), [run 52719190145](https://github.com/pyrlyn/weft/actions/runs/52719190145), [T903](../plan.md).
- [ ] **Evaluation bar (T8).** In the last full run Weft was valid on the first try in 94.4% of the edits against a bar of 95%, and in 100% after one repair against a bar of 99%. Done when a recorded run reaches both bars, with raw results in the repository. Source: [bench/EVALUATION.md](../bench/EVALUATION.md), [T8](../plan.md).

## P2

- [ ] **Figma round trip, last part (T14).** The plugin and the REST pull work against a test double. Done when the plugin is checked in the real Figma app, a pull from a real file confirms the facts marked unverified, and the open library questions are decided. Token style overrides wait for approval of [their design](figma-style-overrides-design.md). Source: [packages/figma/README.md](../packages/figma/README.md), [T14](../plan.md).
- [ ] **WeftStudio canvas (T69, milestone 2).** The canvas model exists in Rust; the surface that draws several screens does not. Done when the Slint canvas surface, its C interface and grid snapping are in. Source: [#179](https://github.com/pyrlyn/weft/issues/179), [#180](https://github.com/pyrlyn/weft/issues/180), [#181](https://github.com/pyrlyn/weft/issues/181).
- [ ] **WeftStudio editing interface for the native shells (T69).** Patches, undo and redo work in the document core and are not reachable from the shells. Done when they are on the C interface. Source: [#182](https://github.com/pyrlyn/weft/issues/182).
- [ ] **WeftStudio milestones 3 to 6 (T69).** The layers tree and the property inspector, the component and token panels, reload and export from the menus, and signed builds for macOS (arm64) and Windows (x86_64). Done when the acceptance criteria of the card pass on both platforms. Depends on the two items above. Source: [T69](../plan.md).
- [ ] **Design tab in the coding agent plugin (T106, T106.7).** The code is done; the last checks need a person at the app. Done when the shortcut and the palette row toggle the pane, two frames show, a click adds a chip, and the measurement of the card is recorded. Source: [T106.7](../plan.md).

## P3

- [ ] **Documentation in step with the code.** A few pages describe an earlier state: status lines in [fragments](fragments-design.md) and [extension catalogs](extension-catalogs-design.md), the limits in [What is Weft](what-is-weft.md), one section link in [Catalog and tokens](catalog-and-tokens.md), the publishing rule in [AGENTS.md](../AGENTS.md), and the repeated T69 rows in [plan.md](../plan.md). Done when each states what is built today.

## In progress

- [#183](https://github.com/pyrlyn/weft/pull/183): a shared compiler cache for CI. Not merged yet; the cache takes effect only once its storage is configured.
- [#216](https://github.com/pyrlyn/weft/pull/216), draft: another source for the build plugins. `main` already loads them from GitHub releases, so it may no longer be needed.
- Dependency updates are tracked in the [dependency dashboard](https://github.com/pyrlyn/weft/issues/195).
