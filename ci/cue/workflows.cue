// GitHub Actions workflows of weft. .github/workflows/{pipeline,sync-docs}.yml are generated
// from this package with `mise run ci:gen`; `mise run ci:check` fails when they differ from the
// committed files. Edit this file, never the YAML.
package ci

import (
	"cue.dev/x/githubactions"
	shared "github.com/pyrlyn/ci/steps"
)

// Action pins that the shared github.com/pyrlyn/ci module (package steps) does not carry yet.
_actions: {
	setupDotnet:   "actions/setup-dotnet@0f4a354dd5547a28c70b7853dbd95d5b67886e73"   // v6.1.0
	uploadArtifact: "actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9" // v7.0.2
}

// Xcode on the macOS gate: the GitHub-hosted `xcode-27` image, unless the MACOS_RUNNER variable
// names another runner (for example the self-hosted `xcode-27-local`). Fork pull requests always
// use the hosted image. This replaces the old pyrlyn/ci macos-runner action.
_macosRunner: "${{ (vars.MACOS_RUNNER != '' && vars.MACOS_RUNNER != 'hosted' && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name == github.repository)) && vars.MACOS_RUNNER || 'xcode-27' }}"

// SKIP_CI_TESTS=true skips only the steps that run tests (a notice says so).
_testsSkipped: "vars.SKIP_CI_TESTS == 'true' || env.SKIP_CI_TESTS == 'true'"
_testsRun:     "vars.SKIP_CI_TESTS != 'true' && env.SKIP_CI_TESTS != 'true'"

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

_miseVersion:   "2026.11.14" // same mise binary as pyrlyn/rtok
_dotnetVersion: "10.0.402"

workflows: pipeline: githubactions.#Workflow & {
	name: "pipeline"
	on: {
		push: branches: ["main"]
		pull_request: {}
		schedule: [{cron: "17 4 * * 1"}]
		workflow_dispatch: {}
	}
	concurrency: {
		group:                "pipeline-${{ github.event.pull_request.number || github.ref }}"
		"cancel-in-progress": "${{ github.event_name == 'pull_request' }}"
	}
	permissions: contents: "read"

	jobs: {
		// The generated YAML must match ci/cue.
		cue: {
			name:              "cue"
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 10
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: version: _miseVersion},
				{name: "Vet ci/cue and check the generated workflows", run: "mise run ci:check"},
			]
		}

		// The documented merge gate (README.md: "a change merges only after it exits 0").
		// macOS, the environment the committed artifacts (the plugins' wasm-web bundles) are built
		// on: a linux runner builds byte-different wasm, and the bundle test compares bytes.
		// Xcode 27 from .github/actions/setup-xcode (vendored from the old pyrlyn/ci action).
		// The variable MACOS_CI_DISABLED=true skips this job.
		gate: {
			if:                "vars.MACOS_CI_DISABLED != 'true'"
			"runs-on":         _macosRunner
			"timeout-minutes": 180
			steps: [
				// Full history: moon's change detection diffs against the merge base and
				// a shallow checkout makes that fail (git exits 128 on the missing base).
				shared.#Checkout & {with: {"fetch-depth": 0, "persist-credentials": false}},
				shared.#MiseInstall & {with: version: _miseVersion},
				_sccache,
				// The workflow lint the pre-push hook (hk.pkl) runs; mise.toml pins jactionlint and shellcheck.
				{run: "jactionlint --color"},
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
				{
					name: "sccache stats"
					if:   "always() && env.RUSTC_WRAPPER == 'sccache'"
					run:  "sccache --show-stats"
				},
			]
		}

		// The WinUI goldens of crates/weft-winui/tests/fixtures/ through the XAML compiler, which
		// runs on Windows only (T105.7). Not a required check.
		winui: {
			"runs-on":         "windows-latest"
			"timeout-minutes": 30
			env: {
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				{uses: _actions.setupDotnet, with: "dotnet-version": _dotnetVersion},
				{run: "dotnet build crates/weft-winui/windows/WeftScreens.csproj --configuration Release"},
			]
		}

		// WeftStudio on Windows (T69.1e): the editor crates' tests, then the Windows leg of
		// studio:test. Not a required check.
		"studio-windows": {
			"runs-on":         "windows-latest"
			"timeout-minutes": 90
			env: {
				// mise shims that cargo and pnpm run through install skipped tools; unauthenticated
				// that hits GitHub's 60/hour limit.
				GITHUB_TOKEN:                "${{ github.token }}"
				DOTNET_CLI_TELEMETRY_OPTOUT: "1"
				DOTNET_NOLOGO:               "1"
			}
			steps: [
				shared.#Checkout & {with: "persist-credentials": false},
				shared.#MiseInstall & {with: {version: _miseVersion, install_args: "node pnpm rust cargo:cargo-nextest aqua:mozilla/sccache"}},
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
						name: "weft-studio-windows"
						path: "target/weft-studio-windows.png"
						"if-no-files-found": "ignore"
					}
				},
			]
		}

		// The required check of the protect-main ruleset. It keeps the name `pipeline / gate` that
		// the old reusable pyrlyn/ci workflow produced, so the ruleset does not change. It passes
		// when cue is green and the macOS gate is green or skipped (MACOS_CI_DISABLED).
		required: {
			name:              "pipeline / gate"
			"runs-on":         "ubuntu-latest"
			"timeout-minutes": 5
			needs: ["cue", "gate"]
			if:    "always()"
			steps: [{
				name: "Required jobs passed"
				env: {
					CUE_RESULT:  "${{ needs.cue.result }}"
					GATE_RESULT: "${{ needs.gate.result }}"
				}
				run: """
					test "$CUE_RESULT" = success
					case "$GATE_RESULT" in success | skipped) ;; *) echo "::error::gate: $GATE_RESULT"; exit 1 ;; esac
					"""
			}]
		}
	}
}
