# Verification Procedures

## 1. CI & Local Overlay Gates

Run in `ci.yml` / `android-release.yml` (and locally from repo root):

```sh
python3 android/scripts/verify-overlay.py
OMP_PATCH_PROFILE=extended python3 android/scripts/check-release-inputs.py
bash android/scripts/verify-browser.sh --check-metadata
bash android/scripts/test-patch-profiles.sh
bash android/scripts/test-install.sh
```

Applied-tree host tests (requires patched tree + `cargo` + `bun install`):

```sh
natives=omp-natives;  [ -f crates/natives/Cargo.toml ]  || natives=pi-natives
builtins=omp-builtins; [ -f crates/builtins/Cargo.toml ] || builtins=pi-builtins
cargo test --profile local -p "$natives" -p "$builtins" --lib 'ipc::'
cargo test --profile local -p "$natives" -p "$builtins" --lib 'sort::'
bun test ./packages/natives/test/ipc.test.ts \
  ./packages/coding-agent/test/tools/browser-android-chromium.test.ts \
  ./packages/coding-agent/test/cli/update-cli.test.ts \
  ./packages/coding-agent/test/termux-notifications.test.ts \
  ./packages/coding-agent/test/utils/clipboard.test.ts \
  ./packages/coding-agent/test/utils/clipboard-osc52.test.ts \
  ./packages/coding-agent/test/slash-commands/copy.test.ts \
  ./packages/coding-agent/test/generator-android.test.ts \
  ./packages/coding-agent/test/utils/atomic-file-fallback.test.ts \
  ./packages/coding-agent/test/task/worktree.test.ts \
  ./packages/coding-agent/test/task/structured-subagent.test.ts
```

Note: Linux host tests exercise shared relocation and proxy logic; `target_os = "android"` branches require device verification.

## 2. Release Artifact Gates

Every release verifies checksums, addon version stamp, required runtime files, and Chromium absence on both packages:

```sh
sha256sum -c omp-termux.deb.sha256
dpkg-deb -I omp-termux.deb
bash android/scripts/verify-browser.sh --check-bundle ./omp-termux.deb

sha256sum -c omp-termux.tar.gz.sha256
bash android/scripts/verify-browser.sh --check-bundle ./omp-termux.tar.gz
```

## 3. Device Smoke & Model E2E Gate

Run on Termux `aarch64` after installing `.deb` or tarball:

```sh
omp --version
"$PREFIX/lib/omp-termux/bun" --version
omp models --help
omp logs --help
omp stats --json
bash android/scripts/bench.sh
```

Optional model-driven E2E (requires configured provider credentials; `--allow-tools` runs model-chosen shell commands):

```sh
bash android/scripts/test-e2e-models.sh
bash android/scripts/test-e2e-models.sh --allow-tools
bash android/scripts/test-e2e-models.sh --allow-tools --image
```

## 4. Device Browser Gate (External Termux:X11 Chromium)

Pinned external prerequisite (`android/scripts/verify-browser.sh` is source of truth):

```text
package:  chromium 149.0.7827.155 aarch64
source:   https://packages.termux.dev/apt/termux-x11 x11/main
deb:      chromium_149.0.7827.155_aarch64.deb
SHA256:   36500e23ad23bf2616bb4f215a297ba5a2b9e625992362b9b9c6bd05e0a27272
binary:   $PREFIX/lib/chromium/chrome
ELF:      ARM aarch64, Android API 24, Bionic /system/bin/linker64 (no glibc libc.so.6)
```

`headless_shell` is rejected (no CDP remote debugging). Run:

```sh
bash android/scripts/verify-browser.sh              # ELF, API 24, version, SHA256
bash android/scripts/smoke-browser.sh --no-network  # headless launch, CDP, screenshot, daemon
```
