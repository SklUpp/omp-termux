# CI/CD: Android ARM64 / Termux

Release automation bundles official upstream Bionic Bun (`oven-sh/bun`), split JS, `libomp-compat.so`, and cross-compiled `pi_natives.android-arm64.node` into both `omp-termux.deb` and `omp-termux.tar.gz`.

## Workflows

| Workflow | Trigger | Purpose |
|---|---|---|
| `sync-upstream.yml` | Scheduled / manual | Track `can1357/oh-my-pi` `main` into `android/UPSTREAM_TRACKED`; dispatch `port-patches.yml` only when the pin actually advances. |
| `port-patches.yml` | Manual / sync pin update | Apply patch queue (`extended`), validate YAML & lockfile, push `mod` only when the generated tree changes, tag one release per unique tree, dispatch release. |
| `ci.yml` | Push (`main`) / PR / manual / `workflow_call` | Typecheck, collab web build, clean-upstream patch apply, overlay/input/deb checks, host Rust & Bun tests. |
| `android-release.yml` | Tag `v*-termux-ex*` / manual | Run `ci.yml` preflight, cross-compile `.node` + `libomp-compat.so`, build JS bundle, package `.tar.gz` + `.deb`, publish release. |

`android/versions.env` pins `BUN_VERSION`, `BUN_BOOTSTRAP_VERSION`, `BUN_ARCHIVE_NAME`, `BUN_SHA256`, `NDK_VERSION`, `ANDROID_API`, and `RUST_TOOLCHAIN`. OMP version comes from `packages/coding-agent/package.json`.

## Release pipeline

1. `tag-check` resolves the tag commit SHA and pins all downstream jobs to that exact commit.
2. `preflight` calls `ci.yml` (`quality-check` + `android-overlay-check`).
3. `native-addon-build` cross-compiles `pi_natives.android-arm64.node` (`build-android-ci.sh`), compiles `libomp-compat.so`, verifies the `PI_NATIVES_VERSION_STAMP` slot, and skips `bun install` (Cargo needs no `node_modules`).
4. `js-bundle-build` uses `.github/actions/bun-install` (cached `~/.bun/install/cache`) and runs `bun android/scripts/build-termux-js.ts`.
5. `release-publish` verifies tag immutability, downloads official Bun matching `BUN_SHA256` (aarch64 ELF), assembles `termux-bundle/`, builds `omp-termux.tar.gz` and `omp-termux.deb` (`android/scripts/build-termux-deb.sh`), checks both against the Chromium-absence gate, and publishes pre-release assets:
   - `omp-termux.deb` + `omp-termux.deb.sha256`
   - `omp-termux.tar.gz` + `omp-termux.tar.gz.sha256`
   - `pi_natives.android-arm64.node` + `pi_natives.android-arm64.node.sha256`
   - `verify-browser.sh`, `smoke-browser.sh`

## Failure behavior

Upstream sync/port failures open or update a GitHub issue. A sync run with an
unchanged pin does not dispatch a port; a generated tree identical to
`origin/mod` skips commit, tag and release; an existing release tag with the
same tree is reused, never duplicated. Existing release tags are never
overwritten (tag collisions append `-r<sha12>`). Checksum, architecture,
stamp, or Chromium-gate mismatches fail closed.
