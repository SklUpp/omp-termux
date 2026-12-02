# Termux Setup

## Requirements

- Termux on `aarch64` Android (API 24+; `pidfd` signaling targets API 34+).
- No external `bun` or `node` package required (`omp-termux` bundles official Bionic Bun with static ICU/`libc++`).
- Optional: `termux-api` (`pkg install -y termux-api`) for clipboard and Android notifications.
- Optional: Termux:X11 `chromium` for the `browser` tool.

## Install

### Option 1: Autonomous `.deb` package (recommended)

Standard Termux prefix (`/data/data/com.termux/files/usr`), managed cleanly by `pkg`/`dpkg`:

```sh
TAG=$(curl -fsSL "https://api.github.com/repos/SklUpp/omp-termux/releases?per_page=20" \
  | awk -F'"' '/"tag_name"[[:space:]]*:.*-termux-ex/ { if (!t) t=$4 } END { print t }')
curl -fLO "https://github.com/SklUpp/omp-termux/releases/download/$TAG/omp-termux.deb"
curl -fLO "https://github.com/SklUpp/omp-termux/releases/download/$TAG/omp-termux.deb.sha256"
sha256sum -c omp-termux.deb.sha256
pkg install -y ./omp-termux.deb
omp --version
```

Upgrade by repeating with the newer `.deb`, or uninstall cleanly:

```sh
pkg uninstall -y omp-termux
```

### Option 2: `install.sh` tarball installer

Use for custom `$PREFIX` paths or scripted upgrades with automatic pre/post-swap smoke checks and rollback:

```sh
curl -fsSL https://raw.githubusercontent.com/SklUpp/omp-termux/main/install.sh | sh
```

Useful flags (`sh -s -- ...`):

- `--version v19.3.0-termux-ex` — pin a specific release tag.
- `--browser` / `--no-browser` — toggle external Chromium install (`--no-browser` is default).
- `--standard` — select a standard release tag if published.

Installed layout (both options):

- `$PREFIX/bin/omp` — launcher exporting `OMP_PLATFORM=android`, `OMP_ANDROID_PREFIX`, and `LD_PRELOAD` for `libomp-compat.so`.
- `$PREFIX/lib/omp-termux/` — `bun`, `cli.js`, `chunk-*.js`, `libomp-compat.so`, `node_modules/@oh-my-pi/pi-natives/native/pi_natives.android-arm64.node`.

Uninstall tarball install:

```sh
rm -rf "$PREFIX/bin/omp" "$PREFIX/lib/omp-termux"
```

## Updating

`omp update` refuses on Android with exit status `1` and performs no network fetch. Update via `pkg install -y ./omp-termux.deb` or `install.sh`.

## External Chromium (optional, for `browser` tool)

Chromium is never bundled. Install from Termux:X11 and verify:

```sh
pkg install -y x11-repo libc++
pkg install -y chromium
bash android/scripts/verify-browser.sh            # from clone
# or download verify-browser.sh / smoke-browser.sh from the GitHub release
```

Headless local launches use `--headless=new --no-sandbox --disable-dev-shm-usage --user-data-dir=$PREFIX/tmp/omp-chrome-profile-*`. `headless_shell` is rejected because it lacks CDP support. Removing Chromium (`pkg uninstall chromium`) leaves `omp` intact.

## Recovery

- **`install.sh` failure:** Previous runtime is restored from `$PREFIX/lib/omp-termux.old.<pid>` automatically; stale `.new.<pid>` / `.install.lock` entries block concurrent runs until removed.
- **Unrooted OOM / LMKD:** Negative `/proc/self/oom_score_adj` writes are denied on unrooted Android (`EACCES`) and skipped best-effort.
- **On-device native rebuild (advanced):**
  ```sh
  pkg install -y rust git
  bash android/scripts/build-termux.sh
  ```
