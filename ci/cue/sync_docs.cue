package ci

import (
	"cue.dev/x/githubactions"
	shared "github.com/pyrlyn/ci/steps"
)

// Publishes this repo's docs/ to the public site repository pyrlyn/landings (the Pyrlyn landing
// in landings/pyrlyn): docs/site.md becomes the project card, every other user-facing
// docs/**/*.md goes to landings/pyrlyn/content/docs/weft/ (mirrored), and the ru/uk translations
// under docs/ru and docs/uk go next to them (`locales`). Internal pages are left out by the
// shared filter in scripts/ci/sync_docs.py plus README.md. On a v* tag or release the card's
// `version:` is set from the tag. Auth: the SITE_DEPLOY_KEY deploy key on pyrlyn/landings;
// GITHUB_TOKEN stays read-only.
workflows: "sync-docs": githubactions.#Workflow & {
	name: "sync-docs"
	on: {
		push: {
			branches: ["main"]
			// Path filters are not evaluated for tag pushes, so every v* tag syncs.
			paths: [docsGlob, ".github/workflows/sync-docs.yml"]
			tags: ["v*"]
		}
		// A tag pushed with GITHUB_TOKEN triggers no workflow, so also sync when a release is published.
		release: types: ["published"]
		workflow_dispatch: {}
	}
	// One sync at a time, never cancelled half-way.
	concurrency: {
		group:                "sync-docs"
		"cancel-in-progress": false
	}
	permissions: contents: "read"

	jobs: sync: {
		if:                "github.event_name != 'pull_request' || github.event.pull_request.head.repo.fork == false"
		"runs-on":         "ubuntu-latest"
		"timeout-minutes": 10
		steps: [
			shared.#Checkout & {with: {path: "source", "persist-credentials": false}},
			shared.#Checkout & {
				with: {
					repository:   "pyrlyn/landings"
					"ssh-key":    "${{ secrets.SITE_DEPLOY_KEY }}"
					path:         "site"
				}
			},
			{
				name: "Copy the project card and mirror the docs"
				env: {
					PROJECT:         "${{ github.event.repository.name }}"
					DOCS_DIR:        "docs"
					SITE_ROOT:       "landings/pyrlyn"
					SITE_REPOSITORY: "pyrlyn/landings"
					SITE_BRANCH:     "main"
					LOCALES:         "ru uk"
					EXTRA_EXCLUDES:  "README.md"
					REF_TYPE:        "${{ github.ref_type }}"
					REF_NAME:        "${{ github.ref_name }}"
					SOURCE:          "${{ github.repository }}"
					SOURCE_SHA:      "${{ github.sha }}"
				}
				run: """
					python3 source/scripts/ci/sync_docs.py copy
					python3 source/scripts/ci/sync_docs.py mirror
					"""
			},
			{
				name: "Commit and push if changed"
				env: {
					PROJECT:         "${{ github.event.repository.name }}"
					SITE_ROOT:       "landings/pyrlyn"
					SITE_REPOSITORY: "pyrlyn/landings"
					SITE_BRANCH:     "main"
					REF_NAME:        "${{ github.ref_name }}"
					SOURCE:          "${{ github.repository }}"
					SOURCE_SHA:      "${{ github.sha }}"
				}
				run: "python3 source/scripts/ci/sync_docs.py push"
			},
		]
	}
}

docsGlob: "docs/**"
