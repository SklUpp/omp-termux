# oh-my-pi on Termux (Android aarch64)

Android/Termux port of [oh-my-pi](https://github.com/can1357/oh-my-pi). All Android overlays, build scripts, and docs live under `android/`.

## Support status

- **Target:** Termux on `aarch64` Android (API 24 binary floor; `pidfd` signaling targets API 34+).
- **Packaging:** Autonomous `omp-termux.deb` (`pkg install ./omp-termux.deb`) and `omp-termux.tar.gz` (via `install.sh`), bundling official Bionic Bun + split JS + `pi_natives.android-arm64.node` + `libomp-compat.so`.
- **Browser:** External Termux:X11 `chromium` (`$PREFIX/lib/chromium/chrome`), never bundled. Validated by `android/scripts/verify-browser.sh`.

## Capability boundary

| Surface | Status |
|---|---|
| Shell, PTY, process management, grep, glob, highlighting, AST, diff | Native (`pi_natives.android-arm64.node`) |
| Text clipboard copy/paste | Termux:API (`termux-clipboard-set` / `get`) + OSC 52 |
| Clipboard image, audio, WebRTC, desktop, local ONNX/STT | Unsupported (fails loudly) |
| Browser tool (webpage) | External Termux:X11 Chromium (`--headless=new`, loopback CDP) |
| Browser live CDP/relay | Explicit only (`app.path`, `browser.cdpUrl`, `browser.relay`/`relayUrl`, `cmux`) |
| Full Android display capture | Unsupported (`MediaProjection`/`screencap` out of scope) |

## Documentation
| Document | Scope |
|---|---|
| [docs/setup.md](docs/setup.md) | `.deb` & `install.sh` install, upgrade, uninstall, recovery, browser prerequisite |
| [docs/port-architecture.md](docs/port-architecture.md) | Bionic runtime, split layout, IPC `sun_path` relocation, ABI floors |
| [docs/ci-cd.md](docs/ci-cd.md) | Upstream sync, patch queue, CI/release pipeline, `.deb` & tarball outputs |
| [docs/verification.md](docs/verification.md) | CI, local, device smoke, and browser gates |
| [docs/port-changes.md](docs/port-changes.md) | Maintained Android delta and patch queue mechanics |
