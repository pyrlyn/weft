// GitHub Actions workflows of weft. .github/workflows/{pipeline,ci-command,sync-docs}.yml are generated
// from this package with `mise run ci:gen`; `mise run ci:check` fails when they differ from the
// committed files. Edit these files, never the YAML. The rules every repository shares (when CI starts,
// concurrency, the stop step, the manual result) and the action pins come from github.com/pyrlyn/ci.
//
// Order of the pipeline: the linters and other quick checks on Linux, then the macOS merge gate and
// Windows, then SonarQube Cloud. A failed job stops the rest. A pull request starts it once, when it
// is opened or marked ready for review; drafts and later pushes start nothing. Comment `/ci` or
// `run ci` on the pull request to run it for the last commit. GitHub does not count such a run on
// the pull request, so `manual-result` copies its result to the commit, the required check included.
package ci

import (
	rules "github.com/pyrlyn/ci/pipeline"
	shared "github.com/pyrlyn/ci/steps"
)

// Xcode on the macOS gate: the GitHub-hosted `xcode-27` image, unless the MACOS_RUNNER variable
// names another runner (for example the self-hosted `xcode-27-local`). Fork pull requests always
// use the hosted image. This replaces the old pyrlyn/ci macos-runner action.
_macosRunner: "${{ (vars.MACOS_RUNNER != '' && vars.MACOS_RUNNER != 'hosted' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)) && vars.MACOS_RUNNER || 'xcode-27' }}"

// SKIP_CI_TESTS=true skips only the steps that run tests (a notice says so).
_testsSkipped: "vars.SKIP_CI_TESTS == 'true' || env.SKIP_CI_TESTS == 'true'"
_testsRun:     "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"

_dotnetVersion: "10.0.405"

// The jobs of the first stage.
_checks: ["cue", "jactionlint", "lint"]

// Rust compiles through sccache with the shared Cloudflare R2 bucket (docs/sccache.md). Pull
// requests only read the cache; pushes to main and scheduled runs write it. Without the R2 secrets
// (fork pull requests, Dependabot) the step only prints a notice and the build runs uncached.
// mise.toml pins the sccache binary.
_sccache: {
	name: "sccache (R2)"
	env: {
		R2_ACCESS_KEY_ID:     "${{ secrets.R2_ACCESS_KEY_ID }}"
		R2_SECRET_ACCESS_KEY: "${{ secrets.R2_SECRET_ACCESS_KEY }}"
		SCCACHE_BUCKET:       "${{ vars.SCCACHE_BUCKET }}"
		SCCACHE_ENDPOINT:     "${{ vars.SCCACHE_ENDPOINT }}"
		SCCACHE_S3_RW_MODE:   "${{ github.event_name == 'pull_request' && 'READ_ONLY' || 'READ_WRITE' }}"
	}
	run: """
		if [ -z "$R2_ACCESS_KEY_ID" ] || [ -z "$R2_SECRET_ACCESS_KEY" ] || [ -z "$SCCACHE_BUCKET" ] || [ -z "$SCCACHE_ENDPOINT" ]; then
		  echo "::notice title=sccache::no R2 credentials, building without a cache"
		  exit 0
		fi
		# A cache that cannot start (a missing bucket, bad credentials) must not fail the gate:
		# start the server once here and build without sccache if it fails.
		export SCCACHE_REGION=auto AWS_ACCESS_KEY_ID="$R2_ACCESS_KEY_ID" AWS_SECRET_ACCESS_KEY="$R2_SECRET_ACCESS_KEY"
		if ! sccache --start-server; then
		  echo "::warning title=sccache::the R2 cache did not start, building without a cache"
		  exit 0
		fi
		{
		  echo "RUSTC_WRAPPER=sccache"
		  # sccache cannot cache incremental builds.
		  echo "CARGO_INCREMENTAL=0"
		  echo "SCCACHE_BUCKET=$SCCACHE_BUCKET"
		  echo "SCCACHE_ENDPOINT=$SCCACHE_ENDPOINT"
		  echo "SCCACHE_REGION=auto"
		  echo "SCCACHE_S3_RW_MODE=$SCCACHE_S3_RW_MODE"
		  echo "AWS_ACCESS_KEY_ID=$R2_ACCESS_KEY_ID"
		  echo "AWS_SECRET_ACCESS_KEY=$R2_SECRET_ACCESS_KEY"
		} >> "$GITHUB_ENV"
		"""
}

workflows: pipeline: {
	name: "pipeline"
	on: {
		push: branches:      ["main"]
		pull_request: types: rules.#PullRequestTypes
		schedule:          [{cron: "17 4 * * 1"}]
		workflow_dispatch: {}
	}
	// A pull request and the manual runs of its branch share a group. Runs of main wait in a queue.
	concurrency: rules.#Concurrency & {
		#prefix:              "pipeline"
		"cancel-in-progress": "${{ github.ref != 'refs/heads/main' }}"
	}
	permissions: contents: "read"

	jobs: {
		// The generated YAML must match ci/cue.
		cue: rules.#Generated & {name: "cue", #stopRun: true}

		// The workflow lint the pre-push hook (hk.pkl) runs; mise.toml pins jactionlint and shellcheck.
		jactionlint: {
			name:              "jactionlint"
			if:                rules.#NotDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 10
			permissions:       rules.#StopPermissions
			// Only the two tools below are installed; mise must not pull the rest of mise.toml.
			env: MISE_AUTO_INSTALL: "false"
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: {install_args: "github:jdx/jactionlint shellcheck"}},
				{run: "jactionlint --color"},
				rules.#StopRun,
			]
		}

		// The static checks that do not depend on the platform, before a macOS runner is taken. The
		// merge gate below repeats them as part of the documented command. clippy stays there alone:
		// it has to see the macOS code.
		lint: {
			name:              "lint"
			if:                rules.#NotDraft
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 45
			permissions:       rules.#StopPermissions
			steps: [
				// Full history for moon's change detection, as in the merge gate.
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				shared.#MiseInstall,
				{run: "cargo fmt --all --check"},
				{run: "pnpm install --frozen-lockfile"},
				{run: "moon run root:lint root:typecheck"},
				rules.#StopRun,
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
			permissions:       rules.#StopPermissions
			steps: [
				// Full history: moon's change detection diffs against the merge base and
				// a shallow checkout makes that fail (git exits 128 on the missing base).
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				shared.#MiseInstall,
				_sccache,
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
				rules.#StopRun,
			]
		}

		// The WinUI goldens of crates/weft-winui/tests/fixtures/ through the XAML compiler, which
		// runs on Windows only (T105.7). Not a required check.
		winui: {
			needs:             _checks
			"runs-on":         "windows-latest"
			"timeout-minutes": 30
			permissions:       rules.#StopPermissions
			env: {
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				{uses: shared.#Actions.setupDotnet.ref, with: "dotnet-version": _dotnetVersion},
				{run: "dotnet build crates/weft-winui/windows/WeftScreens.csproj --configuration Release"},
				rules.#StopRun,
			]
		}

		// WeftStudio on Windows (T69.1e): the editor crates' tests, then the Windows leg of
		// studio:test. Not a required check.
		"studio-windows": {
			needs:             _checks
			"runs-on":         "windows-latest"
			"timeout-minutes": 90
			permissions:       rules.#StopPermissions
			env: {
				// mise shims that cargo and pnpm run through install skipped tools; unauthenticated
				// that hits GitHub's 60/hour limit.
				GITHUB_TOKEN:                "${{ github.token }}"
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: {install_args: "node pnpm rust aqua:mozilla/sccache cargo:cargo-nextest"}},
				{uses: shared.#Actions.setupDotnet.ref, with: "dotnet-version": _dotnetVersion},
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
					uses: shared.#Actions.uploadArtifact.ref
					with: {
						name:                "weft-studio-windows"
						path:                "target/weft-studio-windows.png"
						"if-no-files-found": "ignore"
					}
				},
				rules.#StopRun,
			]
		}

		// Last and alone, so that it runs only on a green build and cannot stop the merge gate. The
		// macOS gate may be skipped (MACOS_CI_DISABLED), so `needs` alone would skip this job then.
		sonar: {
			name:              "SonarQube Cloud"
			needs:             ["gate", "winui", "studio-windows"]
			if:                "!failure() && !cancelled() && (\(rules.#NotDraft)) && github.repository == 'pyrlyn/weft' && github.actor != 'dependabot[bot]' && (github.event_name == 'push' && github.ref == 'refs/heads/main' || (github.event_name == 'pull_request' && github.event.pull_request.head.repo.full_name == github.repository && github.event.pull_request.user.login != 'dependabot[bot]'))"
			"runs-on":         "ubuntu-24.04"
			"timeout-minutes": 15
			steps: [
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				{
					name: "SonarQube Cloud analysis"
					uses: shared.#Actions.sonar.ref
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
			if:                "always() && (\(rules.#NotDraft))"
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

		"manual-result": rules.#ManualResult & {
			needs: [for j in _checks {j}, "gate", "winui", "studio-windows", "sonar", "required"]
			with: required: "pipeline / gate=required"
		}
	}
}
