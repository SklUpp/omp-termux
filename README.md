# oh-my-pi for Termux (Android arm64)

Native Bionic port of [oh-my-pi](https://github.com/can1357/oh-my-pi) for Termux on `aarch64` Android.
Releases ship an autonomous single package (`omp-termux.deb`) and a tarball (`omp-termux.tar.gz`), each bundling official Bionic Bun, split JS chunks, `libomp-compat.so`, and `pi_natives.android-arm64.node`.

## Install (Termux aarch64)

**Autonomous `.deb` package (recommended):**

```sh
TAG=$(curl -fsSL "https://api.github.com/repos/SklUpp/omp-termux/releases?per_page=20" \
  | awk -F'"' '/"tag_name"[[:space:]]*:.*-termux-ex/ { if (!t) t=$4 } END { print t }')
curl -fLO "https://github.com/SklUpp/omp-termux/releases/download/$TAG/omp-termux.deb"
curl -fLO "https://github.com/SklUpp/omp-termux/releases/download/$TAG/omp-termux.deb.sha256"
sha256sum -c omp-termux.deb.sha256
pkg install -y ./omp-termux.deb
omp
```
**Tarball installer (custom `$PREFIX` or scripted upgrade with rollback):**

```sh
curl -fsSL https://raw.githubusercontent.com/SklUpp/omp-termux/main/install.sh | sh
```

- Requires Android `aarch64` in Termux (API 24 binary floor; `pidfd` signaling targets API 34+). No root, no `proot`, no `glibc`.
- Optional browser tool (external Termux:X11 Chromium, not bundled):
  `pkg install -y x11-repo libc++ && pkg install -y chromium`
- Optional Android clipboard & notifications: `pkg install -y termux-api`

## Docs

- [android/README.md](android/README.md) — support status and capability matrix
- [android/docs/setup.md](android/docs/setup.md) — install, upgrade, uninstall, recovery, browser prerequisite
- [android/docs/port-architecture.md](android/docs/port-architecture.md) — Bionic runtime, split layout, IPC, ABI floors
- [android/docs/ci-cd.md](android/docs/ci-cd.md) — upstream sync, patch queue, CI/release pipeline
- [android/docs/verification.md](android/docs/verification.md) — CI, local, and device gates
- [android/docs/port-changes.md](android/docs/port-changes.md) — maintained Android patch queue
