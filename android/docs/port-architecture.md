# Port Architecture: oh-my-pi on Android arm64 / Termux

Companion to [port-changes.md](port-changes.md) (patch queue & delta) and [ci-cd.md](ci-cd.md) (CI/release pipeline). Android-specific code, scripts, and docs live under `android/`.

## 1. Target & Compiler Rules

| Fact | Value |
|---|---|
| Target triple | `aarch64-linux-android` (`target_os = "android"`, **not** `"linux"`) |
| libc | Bionic (`/system/bin/linker64`) |
| Runtime | Official Bionic Bun (`@oven/bun-linux-aarch64-android`, static ICU/`libc++`) |
| Native addon | `pi_natives.android-arm64.node` (N-API shared object, stripped) |
| Compat preload | `libomp-compat.so` (`close_range` seccomp fallback for Android 12–13) |
| Browser | External Termux:X11 `chromium` (`$PREFIX/lib/chromium/chrome`), never bundled |

Because `rustc` sets `target_os = "android"` (without `"linux"`), shared Linux/Android code uses `#[cfg(any(target_os = "linux", target_os = "android"))]`. Termux's host toolchain builds natively on device; GitHub Actions cross-compiles with Android NDK (`android/versions.env`).

## 2. Runtime & Packaging Contract

### Autonomous Bionic bundle (`.deb` and `.tar.gz`)

Both `omp-termux.deb` and `omp-termux.tar.gz` ship the same self-contained runtime under `$PREFIX/lib/omp-termux/` (plus launcher `$PREFIX/bin/omp`):

```text
$PREFIX/lib/omp-termux/
├── bun                  # official Bionic PIE binary (pinned in android/versions.env)
├── cli.js               # split entry (shebang #!/usr/bin/env bun)
├── chunk-*.js           # lazy code-split chunks + assets
├── libomp-compat.so     # LD_PRELOAD close_range fallback
└── node_modules/@oh-my-pi/pi-natives/native/
    ├── index.js
    ├── loader-state.js
    ├── embedded-addon.js
    ├── clipboard.js
    └── pi_natives.android-arm64.node
```

Using bundled official Bun avoids Termux `libicu` revbump breaks and `PATH` version skew. `bun build --compile` is avoided for release builds because split JS chunks launch ~4.5x faster (~134–140 ms vs ~640–1000 ms) at ~2x lower RSS (~55 MB vs ~130–144 MB) and avoid upstream Android `--compile` regressions.

### External Chromium resolution & daemon identity

The `browser` tool routes `app.path` / relay / `browser.cdpUrl` / `cmux` first. Local headless resolves candidates in order:
1. `browser.executablePath` (fail closed if invalid)
2. `PUPPETEER_EXECUTABLE_PATH` (fail closed if invalid)
3. `$PREFIX/lib/chromium/chrome` → `bin/chromium` → `bin/chromium-browser` → `bin/chrome`

Candidates must be regular executable Bionic ARM64 ELF files (`--version` Chromium/Chrome/Edge, no `libc.so.6`/`ld-linux`, `headless_shell` rejected). Headless launches pass `--headless=new --no-sandbox --disable-dev-shm-usage --remote-debugging-address=127.0.0.1 --remote-debugging-port=0 --user-data-dir=$PREFIX/tmp/omp-chrome-profile-*`. Broker daemon identity includes canonical executable path, full launch args, headless mode, and profile path.

### IPC `sun_path` relocation

Unix sockets (`sockaddr_un::sun_path`, 108 bytes max) relocate on Android to `<install root>/tmp/omp-<euid>/<hash16>.sock`, where `<install root>` comes from launcher `OMP_ANDROID_PREFIX` (fallback `PREFIX`, then `/data/data/com.termux/files/usr`), ignoring `TMPDIR` so all shells share one socket per install (`crates/natives/src/ipc/endpoint.rs`, `unix.rs`). `ensure_trusted_base` verifies every path component lexically without following symlinks and ensures `omp-<euid>` is `0700` owned by the app uid.

### Android notifications & webpage screenshots

- **Notifications:** `EventController` (`omp-status-<pid>`) and `AskTool` (`omp-ask-<pid>-<n>`) mirror fixed-text cards via `termux-notification` best-effort and clean up ask cards in `finally`.
- **Screenshots:** `tab.screenshot()` captures webpage compositor output only (`ImageContent`); full device display capture is out of scope.

## 3. ABI Floors & Capability Boundaries

| Floor | Value | Notes |
|---|---|---|
| Binary / minSdk | **API 24** | `aarch64-linux-android24-clang` |
| `pidfd` signaling | **API 34** | Linux-only `pidfd_open` / `pidfd_send_signal` (`proc_match.rs` gated) |
| Native resident RSS | **6–8 MB** | 0 KB on `--version` (lazy loaded) |

Native surfaces (shell, PTY, process management, grep, glob, highlighting, AST, diff) run via `pi_natives.android-arm64.node`; unsupported surfaces (image clipboard, audio/WebRTC, desktop, local ONNX/STT) fail explicitly. See [port-changes.md](port-changes.md#delivery) and [port-changes.md](port-changes.md#current-delivery) for patch queue details.
