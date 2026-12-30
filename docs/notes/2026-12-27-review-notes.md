# Review notes (Dec 27)

Findings of the Dec 27 review. The review covered the core patch engine
(`crates/weft-core/src/patch.rs`), JSON handling (`json.rs`), the URL allowlist (`url.rs`), the
output paths of the CLI (`crates/weft-cli/src/convert.rs`, `winui.rs`) and
`scripts/ci/sync_docs.py`. No bugs were found that need a code change.

## The docs mirror publishes everything that is not excluded

`scripts/ci/sync_docs.py` copies every `docs/**/*.md` to the public site in pyrlyn/landings
except the names in `INTERNAL`. A new internal folder (review notes, drafts, a new kind of
design note) is published on the first merge to `main` unless someone remembers to add it to the
list. This note sits in `docs/notes/`, which is on the list. Suggestion: an allowlist of
user-facing pages, or a frontmatter flag that a page must carry to be published.

## A merge that touches `docs/` publishes

`sync-docs` runs on every push to `main` that changes `docs/**` and pushes the mirror to
pyrlyn/landings. Reviewers of a pull request with doc changes (for example the vault move in
#178) should read it as a site change.

## A rebase conflict ends the push with a traceback

`cmd_push()` retries the push five times and rebases between tries with `check=True`. A rebase
conflict raises `CalledProcessError` and leaves a traceback instead of the `::error::` message the
loop prints for the other failure. Suggestion: run the rebase with `check=False`, abort it on
failure and report it the same way.
