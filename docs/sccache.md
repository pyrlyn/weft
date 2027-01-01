# sccache in CI

## How it works

The `gate` job of `pipeline` compiles Rust through [sccache](https://github.com/mozilla/sccache)
with the shared Cloudflare R2 bucket. The step is `_sccache` in `ci/cue/workflows.cue`; the YAML in
`.github/workflows/pipeline.yml` is generated from it (`mise run ci:gen`). mise installs the
sccache binary (`mise.toml`).

When the R2 credentials are present, the step sets `RUSTC_WRAPPER=sccache`,
`CARGO_INCREMENTAL=0` (sccache cannot cache incremental builds) and the S3 settings R2 needs
(`SCCACHE_ENDPOINT`, `SCCACHE_REGION=auto`). Pull requests use `SCCACHE_S3_RW_MODE=READ_ONLY`;
pushes to main and scheduled runs write the cache. Credentials are the org secrets
`R2_ACCESS_KEY_ID` / `R2_SECRET_ACCESS_KEY` and the org variables `SCCACHE_BUCKET` /
`SCCACHE_ENDPOINT`.

## Disable

Remove `_sccache` from the `gate` steps in `ci/cue/workflows.cue` and run `mise run ci:gen`.
Without the secrets (fork pull requests, Dependabot) the step prints a notice and the build runs
without a cache. When the R2 cache does not start (for example a missing bucket), the step
warns and the build also runs without a cache.

## Check

The `sccache stats` step at the end of `gate` prints `Compile requests` and `Cache hits`. A re-run
of the same commit should show hits for most crates. Zero requests means rustc bypassed the
wrapper.

## Limitations

- The Windows jobs (`winui`, `studio-windows`) run without sccache.
  Those jobs still install sccache before cargo-nextest, because mise requires sccache as an
  install dependency of cargo-nextest when sccache is pinned.
- Build-script outputs, proc-macro and binary linking, and `cdylib` crates are not cached.
- Incremental compilation is off in the `gate` job.
