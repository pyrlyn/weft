---
title: "Weft documentation map"
tags:
  - weft
  - moc
---

# Weft documentation map

Every note of the Weft vault, grouped by purpose. The reading guide for people who use Weft is the [docs index](README.md); this page is the full map, including the design notes and the files at the repository root.

## Start here

| Note | What it covers |
| --- | --- |
| [What is Weft](what-is-weft.md) | Overview: the problem, the idea, the comparison with HTML, JSX and A2UI, and the limits. |
| [A ten-minute tour](tour.md) | One screen, hands on: validate, break and fix, preview, patch, export and import. |
| [How it works](how-it-works.md) | Architecture: the Rust core, the WebAssembly and native bindings, the TypeScript packages and the tools. |
| [Modules](Modules.md) | Every crate, package, plugin and support folder: purpose, entry points and dependencies. |

## Tools

| Note | What it covers |
| --- | --- |
| [The `weft` command](cli.md) | Validate, format and explain screens, and run the generators and importers, from a terminal. |
| [The MCP server](mcp.md) | Tools that let an agent read, check, edit and preview screens. |
| [The Claude Code plugin](claude-code-plugin.md) | Import, export and render from Claude Code. |
| [The Cursor plugin](cursor-plugin.md) | The same from Cursor: skills, a rule and the MCP server. |
| [The Open Design plugin](open-design-plugin.md) | The same from Open Design, plus design systems as Weft tokens. |
| [Weft in Xcode](xcode-plugin.md) | SwiftUI generated at build time, convert commands and the Source Editor Extension. |

## Guides

| Note | What it covers |
| --- | --- |
| [Recipes](recipes.md) | Copy-paste answers: canonical files in CI, round trips, a JSON Schema for a model, version checks. |
| [Rendering](rendering.md) | A screen as an HTML page, an accessibility tree or a React tree. |
| [Importing HTML and component libraries](importing.md) | A screen from an existing page, a catalog from a Custom Elements Manifest, and the loss list. |
| [Exporting to React](exporting-jsx.md) | A screen as a React component. |
| [Patches](patches.md) | Changing a screen by element id, atomically. |
| [Projects: `weft.json`](projects.md) | Shared tokens, components, actions, data schema and tool settings. |

## Catalogs

| Note | What it covers |
| --- | --- |
| [Catalog and tokens](catalog-and-tokens.md) | The vocabulary and the design values, and how to extend them. |
| [Publishing a catalog](publishing-catalogs.md) | A component library with its own prefix, shipped as an npm package. |
| [Catalogs](catalogs.md) | The known catalogs and the prefixes they take. |

## Building and changing Weft

| Note | What it covers |
| --- | --- |
| [Contributing](contributing.md) | Toolchain, setup, the full check, where things and tests live. |
| [Development](development.md) | The fast iteration loop (`moon run root:changed`) and the merge gate. |
| [Remaining work](remaining-work.md) | What is left to do, by priority, with links to the task cards and issues. |

## Design notes

Each note records the design of one part of the format or of one target. A note states its own status at the top: proposal, approved or built.

| Note | Subject |
| --- | --- |
| [Design: context in the document](context-design.md) | Context carried inside a document. |
| [Design: extension catalogs](extension-catalogs-design.md) | Catalogs that add components under their own prefix. |
| [Design: token style overrides](figma-style-overrides-design.md) | Visual edits made in a design tool and what Weft carries of them. |
| [Fragments: design proposal](fragments-design.md) | Reusable fragments. |
| [Design: layout vocabulary](layout-design.md) | The layout components and props. |
| [Design: versions and reusable fragments](versions-and-reuse-design.md) | Format versions and reuse. |
| [Design: Weft to WinUI 3 and back](winui-design.md) | The WinUI 3 generator and its read-back. |

## Specification, research and measurements

These files live at the repository root.

| File | What it is |
| --- | --- |
| [SPEC.md](../SPEC.md) | The format. It is the contract: code follows it. |
| [AGENT-SPEC.md](../AGENT-SPEC.md) | The format as a model uses it: writing, patching and repairing each diagnostic. |
| [research.md](../research.md) | Prior art, the comparison and the reasons behind the design. |
| [test.md](../test.md) | The quality test: method, how to run it and the history of every measurement. |
| [bench/EVALUATION.md](../bench/EVALUATION.md) | The evaluation report of the quality test. |
| [bench/REPORT.md](../bench/REPORT.md) | The generated report of corpus sizes in tokens and bytes. |

Translations of the quality test and the evaluation: Russian ([test](ru/test.md), [evaluation](ru/evaluation.md)) and Ukrainian ([test](uk/test.md), [evaluation](uk/evaluation.md)).

## Repository files

| File | What it is |
| --- | --- |
| [README.md](../README.md) | The project in one page. |
| [AGENTS.md](../AGENTS.md) | The rules for changing Weft. |
| [plan.md](../plan.md), [todo.md](../todo.md), [done.md](../done.md) | Active, upcoming and finished tasks. |
| [roadmap.md](../roadmap.md), [ideas.md](../ideas.md) | Direction and ideas not yet planned. |
| [toolchain.md](../toolchain.md) | Every program and package, with the reason it is there. |
| [site.md](site.md) | The project card of the Pyrlyn website. Its front matter follows the website's contract, so it is not a vault note. |
| [examples/mcp-call.mjs](examples/mcp-call.mjs) | The script the MCP page runs. |
