// GitHub Actions workflows of weft. .github/workflows/{pipeline,ci-command,sync-docs}.yml are generated
// from this package with `mise run ci:gen`; `mise run ci:check` fails when they differ from the
// committed files. Edit this file, never the YAML.
//
// Order of the pipeline: the linters and other quick checks on Linux, then the macOS merge gate and
// Windows, then SonarQube Cloud. A failed job stops the rest. A pull request starts it once, when it
// is opened or marked ready for review; drafts and later pushes start nothing. Comment `/ci` or
// `run ci` on the pull request to run it for the last commit. GitHub does not count such a run on
// the pull request, so `manual-result` copies its result to the commit, the required check included.
package ci

import (
	"cue.dev/x/githubactions"
	shared "github.com/pyrlyn/ci/steps"
)

// Action pins that the shared github.com/pyrlyn/ci module (package steps) does not carry yet.
_actions: {
	setupDotnet:    "actions/setup-dotnet@0f4a354dd5547a28c70b7853dbd95d5b67886e73"    // v6.1.0
	uploadArtifact: "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9" // v7.0.2
}

// Xcode on the macOS gate: the GitHub-hosted `xcode-27` image, unless the MACOS_RUNNER variable
// names another runner (for example the self-hosted `xcode-27-local`). Fork pull requests always
// use the hosted image. This replaces the old pyrlyn/ci macos-runner action.
_macosRunner: "${{ (vars.MACOS_RUNNER != '' && vars.MACOS_RUNNER != 'hosted' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)) && vars.MACOS_RUNNER || 'xcode-27' }}"

// SKIP_CI_TESTS=true skips only the steps that run tests (a notice says so).
_testsSkipped: "vars.SKIP_CI_TESTS == 'true' || env.SKIP_CI_TESTS == 'true'"
_testsRun:     "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"

_miseVersion:   "2026.11.14" // same mise binary as pyrlyn/rtok
_dotnetVersion: "10.0.405"

// Shared workflows and the stop action of pyrlyn/ci, at one commit.
_ciSha: "6ef9d2e4bb1b1e1bcd3b33fad962d0de7e29d106"

// Draft pull requests skip every job until marked ready (the trigger lists ready_for_review).
_notDraft: "github.event_name != 'pull_request' || !github.event.pull_request.draft"

// Last step of a job that has others beside it: a failure cancels the whole run. The job needs
// `actions: write`.
_stopRun: {
	if:   "failure()"
	uses: "pyrlyn/ci/.github/actions/stop-run@\(_ciSha)"
}
_stopPermissions: {
	contents: "read"
	actions:  "write"
}

// The jobs of the first stage.
_checks: ["cue", "jactionlint", "lint"]

workflows: pipeline: githubactions.#Workflow & {
	name: "pipeline"
	on: {
		push: branches:      ["main"]
		pull_request: types: ["opened", "reopened", "ready_for_review"]
		schedule:          [{cron: "17 4 * * 1"}]
		workflow_dispatch: {}
	}
	// A pull request and the manual runs of its branch share a group. Runs of main wait in a queue.
	concurrency: {
		group:                "pipeline-${{ github.event.pull_request.head.label || format('{0}:{1}', github.repository_owner, github.ref_name) }}"
		"cancel-in-progress": "${{ github.ref != 'refs/heads/main' }}"
	}
	permissions: contents: "read"

	jobs: {
		// The generated YAML must match ci/cue.
		cue: {
			name:              "cue"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 10
			permissions:       _stopPermissions
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: version: _miseVersion},
				{name: "Vet ci/cue and check the generated workflows", run: "mise run ci:check"},
				_stopRun,
			]
		}

		// The workflow lint the pre-push hook (hk.pkl) runs; mise.toml pins jactionlint and shellcheck.
		jactionlint: {
			name:              "jactionlint"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 10
			permissions:       _stopPermissions
			// Only the two tools below are installed; mise must not pull the rest of mise.toml.
			env: MISE_AUTO_INSTALL: "false"
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: {version: _miseVersion, install_args: "github:jdx/jactionlint shellcheck"}},
				{run: "jactionlint --color"},
				_stopRun,
			]
		}

		// The static checks that do not depend on the platform, before a macOS runner is taken. The
		// merge gate below repeats them as part of the documented command. clippy stays there alone:
		// it has to see the macOS code.
		lint: {
			name:              "lint"
			if:                _notDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 45
			permissions:       _stopPermissions
			steps: [
				// Full history for moon's change detection, as in the merge gate.
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				shared.#MiseInstall & {with: version: _miseVersion},
				{run: "cargo fmt --all --check"},
				{run: "pnpm install --frozen-lockfile"},
				{run: "moon run root:lint root:typecheck"},
				_stopRun,
			]
		}

		// The documented merge gate (README.md: "a change merges only after it exits 0").
		// macOS, the environment the committed artifacts (the plugins' wasm-web bundles) are built
		// on: a linux runner builds byte-different wasm, and the bundle test compares bytes.
		// Xcode 27 from .github/actions/setup-xcode (vendored from the old pyrlyn/ci action).
		// The variable MACOS_CI_DISABLED=true skips this job.
		gate: {
			needs:             _checks
			if:                "vars.MACOS_CI_DISABLED != 'true'"
			"runs-on":         _macosRunner
			"timeout-minutes": 180
			permissions:       _stopPermissions
			steps: [
				// Full history: moon's change detection diffs against the merge base and
				// a shallow checkout makes that fail (git exits 128 on the missing base).
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				shared.#MiseInstall & {with: version: _miseVersion},
				{uses: "./.github/actions/setup-xcode"},
				{run: "pnpm install --frozen-lockfile"},
				{run: "pnpm exec playwright install chromium"},
				// The gate in three steps, which together run exactly the documented command. On the
				// runner's few cores the heavy legs starved each other when moon ran them all at once.
				// Each later step takes the module and the addon from moon's cache of the first.
				{name: "The merge gate, Rust and static checks", run: "moon run root:rust-test root:rust-lint root:typecheck root:lint"},
				{
					name: "tests skipped (SKIP_CI_TESTS)"
					if:   _testsSkipped
					run:  "echo \"::notice title=SKIP_CI_TESTS::tests skipped by SKIP_CI_TESTS (package tests)\""
				},
				{
					name: "The merge gate, package tests"
					if:   _testsRun
					env: {
						// The runner is darwin-arm64 but is not the machine the reviewed baselines were
						// taken on; naming itself skips exactly those comparisons.
						WEFT_BASELINE_PLATFORM: "github-runner"
					}
					run: "moon run :test"
				},
				{name: "The merge gate, runtime legs", run: "moon run root:runtimes"},
				_stopRun,
			]
		}

		// The WinUI goldens of crates/weft-winui/tests/fixtures/ through the XAML compiler, which
		// runs on Windows only (T105.7). Not a required check.
		winui: {
			needs:             _checks
			"runs-on":         "windows-latest"
			"timeout-minutes": 30
			permissions:       _stopPermissions
			env: {
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				{uses: _actions.setupDotnet, with: "dotnet-version": _dotnetVersion},
				{run: "dotnet build crates/weft-winui/windows/WeftScreens.csproj --configuration Release"},
				_stopRun,
			]
		}

		// WeftStudio on Windows (T69.1e): the editor crates' tests, then the Windows leg of
		// studio:test. Not a required check.
		"studio-windows": {
			needs:             _checks
			"runs-on":         "windows-latest"
			"timeout-minutes": 90
			permissions:       _stopPermissions
			env: {
				// mise shims that cargo and pnpm run through install skipped tools; unauthenticated
				// that hits GitHub's 60/hour limit.
				GITHUB_TOKEN:                "${{ github.token }}"
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: {version: _miseVersion, install_args: "node pnpm rust cargo:cargo-nextest"}},
				{uses: _actions.setupDotnet, with: "dotnet-version": _dotnetVersion},
				{run: "pnpm install --frozen-lockfile"},
				{
					name: "tests skipped (SKIP_CI_TESTS)"
					if:   _testsSkipped
					run:  "echo \"::notice title=SKIP_CI_TESTS::tests skipped by SKIP_CI_TESTS\""
				},
				{
					if:  _testsRun
					run: "cargo nextest run --target x86_64-pc-windows-msvc -p weft-studio -p weft-studio-ffi"
				},
				{
					if:                  _testsRun
					name:                "The Windows leg of studio:test"
					"working-directory": "studio"
					env: WEFT_STUDIO_WINDOWS: "required"
					run: "pnpm exec vitest run --config ../vitest.config.ts"
				},
				{
					name: "Window capture"
					if:   "always()"
					uses: _actions.uploadArtifact
					with: {
						name:                "weft-studio-windows"
						path:                "target/weft-studio-windows.png"
						"if-no-files-found": "ignore"
					}
				},
				_stopRun,
			]
		}

		// Last and alone, so that it runs only on a green build and cannot stop the merge gate. The
		// macOS gate may be skipped (MACOS_CI_DISABLED), so `needs` alone would skip this job then.
		sonar: {
			name:              "SonarQube Cloud"
			needs:             ["gate", "winui", "studio-windows"]
			if:                "!failure() && !cancelled() && (\(_notDraft)) && github.repository == 'pyrlyn/weft' && github.actor != 'dependabot[bot]' && (github.event_name == 'push' && github.ref == 'refs/heads/main' || (github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]'))"
			"runs-on":         "ubuntu-24.04"
			"timeout-minutes": 15
			steps: [
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				{
					name: "SonarQube Cloud analysis"
					uses: "SonarSource/sonarqube-scan-action@df8fcbf68e4d0aa897a60b23717c13dec6bfe079" // v9.0.0
					env: SONAR_TOKEN: "${{ secrets.SONAR_TOKEN }}"
				},
			]
		}

		// The required check of the protect-main ruleset. It keeps the name `pipeline / gate` that
		// the old reusable pyrlyn/ci workflow produced, so the ruleset does not change. It passes
		// when the first stage is green and the macOS gate is green, or skipped by MACOS_CI_DISABLED. A
		// gate skipped because an earlier job failed is a failure here.
		required: {
			name:              "pipeline / gate"
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 5
			needs:             [for j in _checks {j}, "gate"]
			if:                "always() && (\(_notDraft))"
			steps: [{
				name: "Required jobs passed"
				env: {
					CUE_RESULT:         "${{ needs.cue.result }}"
					JACTIONLINT_RESULT: "${{ needs.jactionlint.result }}"
					LINT_RESULT:        "${{ needs.lint.result }}"
					GATE_RESULT:        "${{ needs.gate.result }}"
					MACOS_DISABLED:     "${{ vars.MACOS_CI_DISABLED }}"
				}
				run: """
					for r in "cue $CUE_RESULT" "jactionlint $JACTIONLINT_RESULT" "lint $LINT_RESULT"; do
					  [ "${r#* }" = success ] || { echo "::error::$r"; exit 1; }
					done
					if [ "$GATE_RESULT" = skipped ] && [ "$MACOS_DISABLED" = true ]; then exit 0; fi
					[ "$GATE_RESULT" = success ] || { echo "::error::gate: $GATE_RESULT"; exit 1; }
					"""
			}]
		}

		"manual-result": {
			name:  "manual result"
			needs: [for j in _checks {j}, "gate", "winui", "studio-windows", "sonar", "required"]
			if:    "always() && github.event_name == 'workflow_dispatch'"
			permissions: statuses: "write"
			uses: "pyrlyn/ci/.github/workflows/ci-report.yml@\(_ciSha)"
			with: {
				needs:    "${{ toJSON(needs) }}"
				required: "pipeline / gate=required"
			}
		}
	}
}

// Comment `/ci`, `run ci` or `запусти ci` on a pull request to run pipeline.yml for its last commit.
// Needs write access to the repository. GitHub starts this workflow from the default branch. The
// shared workflow checks the author's access and never runs code of the pull request.
workflows: "ci-command": githubactions.#Workflow & {
	name: "CI command"
	on: issue_comment: types: ["created"]
	permissions: {}
	// One group per comment, so that a later comment never drops the command.
	concurrency: {
		group:                "ci-command-${{ github.event.comment.id }}"
		"cancel-in-progress": true
	}
	jobs: command: {
		permissions: {
			actions:         "write"
			contents:        "read"
			"pull-requests": "write"
			statuses:        "write"
		}
		uses: "pyrlyn/ci/.github/workflows/ci-command.yml@\(_ciSha)"
		with: workflows: "pipeline.yml"
	}
}
