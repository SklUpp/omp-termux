#!/usr/bin/env bash
# Package an assembled Termux runtime directory into an autonomous .deb package.
set -euo pipefail

usage() {
	cat <<'EOF'
Usage: android/scripts/build-termux-deb.sh --bundle DIR [options]

Options:
  --bundle DIR     Assembled termux-bundle directory (required)
  --out PATH       Output .deb path (default: omp-termux.deb)
  --version VER    Upstream/package version (defaults to packages/coding-agent/package.json)
  --tag TAG        Release tag; appends +r<sha12> when collision suffix -r<sha12> is present
  --prefix PATH    Termux install prefix (default: /data/data/com.termux/files/usr)
  --help           Show this message
EOF
}

BUNDLE_DIR=""
OUT_DEB="omp-termux.deb"
PKG_VERSION=""
RELEASE_TAG_ARG=""
PREFIX_DIR="/data/data/com.termux/files/usr"

while [ $# -gt 0 ]; do
	case "$1" in
		--bundle) BUNDLE_DIR="${2:-}"; shift 2 ;;
		--out) OUT_DEB="${2:-}"; shift 2 ;;
		--version) PKG_VERSION="${2:-}"; shift 2 ;;
		--tag) RELEASE_TAG_ARG="${2:-}"; shift 2 ;;
		--prefix) PREFIX_DIR="${2:-}"; shift 2 ;;
		--help|-h) usage; exit 0 ;;
		*) echo "error: unknown argument: $1" >&2; usage >&2; exit 2 ;;
	esac
done

[ -n "$BUNDLE_DIR" ] || { echo "error: --bundle is required" >&2; usage >&2; exit 2; }
[ -d "$BUNDLE_DIR" ] || { echo "error: bundle directory not found: $BUNDLE_DIR" >&2; exit 1; }
command -v dpkg-deb >/dev/null 2>&1 || { echo "error: dpkg-deb not found" >&2; exit 1; }

if [ -z "$PKG_VERSION" ]; then
	if [ -f "packages/coding-agent/package.json" ]; then
		PKG_VERSION=$(python3 -c 'import json; print(json.load(open("packages/coding-agent/package.json"))["version"])')
	elif [ -n "$RELEASE_TAG_ARG" ]; then
		PKG_VERSION=$(printf '%s' "$RELEASE_TAG_ARG" | sed -E 's/^v//; s/-termux(-ex)?(-r[0-9a-f]{12})?$//')
	fi
fi
[ -n "$PKG_VERSION" ] || { echo "error: --version required (packages/coding-agent/package.json not found)" >&2; exit 1; }

DEB_VERSION="$PKG_VERSION"
if [[ "$RELEASE_TAG_ARG" =~ -r([0-9a-f]{12})$ ]]; then
	DEB_VERSION="${PKG_VERSION}+r${BASH_REMATCH[1]}"
fi
if [[ ! "$DEB_VERSION" =~ ^[0-9][0-9A-Za-z.+~:-]*$ ]]; then
	echo "error: invalid Debian version derived: $DEB_VERSION" >&2
	exit 1
fi

PREFIX_DIR="/${PREFIX_DIR#/}"
PREFIX_DIR="${PREFIX_DIR%/}"
PREFIX_REL="${PREFIX_DIR#/}"
[ -n "$PREFIX_REL" ] || { echo "error: invalid --prefix: $PREFIX_DIR" >&2; exit 1; }

for req in bun cli.js libomp-compat.so node_modules/@oh-my-pi/pi-natives/native/pi_natives.android-arm64.node; do
	[ -s "$BUNDLE_DIR/$req" ] || { echo "error: missing required bundle file: $BUNDLE_DIR/$req" >&2; exit 1; }
done

if [ -n "$(find "$BUNDLE_DIR" \( -iname '*chromium*' -o -name 'chrome' -o -name 'headless_shell' \) -print -quit)" ]; then
	echo "error: bundle contains Chromium artifacts; refusing to package .deb" >&2
	exit 1
fi

TMP_BASE="${TMPDIR:-${PREFIX:-/tmp}/tmp}"
mkdir -p "$TMP_BASE"
WORK_DIR=$(mktemp -d "$TMP_BASE/omp-deb.XXXXXX")
trap 'rm -rf "$WORK_DIR"' EXIT

STAGE="$WORK_DIR/pkg"
LIB_REL="$PREFIX_REL/lib/omp-termux"
BIN_REL="$PREFIX_REL/bin"
LIB_DIR_TARGET="$PREFIX_DIR/lib/omp-termux"

mkdir -p "$STAGE/DEBIAN" "$STAGE/$LIB_REL" "$STAGE/$BIN_REL"
cp -R "$BUNDLE_DIR/." "$STAGE/$LIB_REL/"

find "$STAGE" -type d -exec chmod 0755 {} +
find "$STAGE/$LIB_REL" -type f -exec chmod 0644 {} +
chmod 0755 \
	"$STAGE/$LIB_REL/bun" \
	"$STAGE/$LIB_REL/cli.js" \
	"$STAGE/$LIB_REL/libomp-compat.so" \
	"$STAGE/$LIB_REL/node_modules/@oh-my-pi/pi-natives/native/pi_natives.android-arm64.node"

cat > "$STAGE/$BIN_REL/omp" <<EOF
#!/bin/sh
PREFIX_DIR="\${PREFIX:-$PREFIX_DIR}"
OMP_ANDROID_PREFIX="$PREFIX_DIR"
LIB_DIR="\${OMP_LIB_DIR:-$LIB_DIR_TARGET}"
COMPAT_SO="\$LIB_DIR/libomp-compat.so"
FALLBACK_SO="\$PREFIX_DIR/lib/libfix_close_range.so"

if [ -f "\$COMPAT_SO" ]; then
    export LD_PRELOAD="\$COMPAT_SO\${LD_PRELOAD:+:\$LD_PRELOAD}"
elif [ -f "\$FALLBACK_SO" ]; then
    export LD_PRELOAD="\$FALLBACK_SO\${LD_PRELOAD:+:\$LD_PRELOAD}"
fi
exec env OMP_PLATFORM=android OMP_ANDROID_PREFIX="\$OMP_ANDROID_PREFIX" "\$LIB_DIR/bun" "\$LIB_DIR/cli.js" "\$@"
EOF
chmod 0755 "$STAGE/$BIN_REL/omp"

INSTALLED_KB=$(du -sk "$STAGE/$PREFIX_REL" | awk '{print $1}')

cat > "$STAGE/DEBIAN/control" <<EOF
Package: omp-termux
Version: $DEB_VERSION
Architecture: aarch64
Maintainer: SklUpp <https://github.com/SklUpp/omp-termux>
Section: utils
Priority: optional
Installed-Size: $INSTALLED_KB
Suggests: chromium, termux-api
Homepage: https://github.com/SklUpp/omp-termux
Description: Native Bionic port of oh-my-pi coding agent for Termux
 Self-contained Termux package bundling official Bionic Bun, split JS
 runtime chunks, libomp-compat.so, and pi_natives arm64 native addon.
EOF
chmod 0755 "$STAGE/DEBIAN"
chmod 0644 "$STAGE/DEBIAN/control"

OUT_DIR=$(dirname "$OUT_DEB")
OUT_BASE=$(basename "$OUT_DEB")
mkdir -p "$OUT_DIR"
dpkg-deb --root-owner-group -Zxz --build "$STAGE" "$OUT_DEB" >/dev/null
(cd "$OUT_DIR" && sha256sum "$OUT_BASE" > "${OUT_BASE}.sha256" && sha256sum -c "${OUT_BASE}.sha256" >/dev/null)

# Verify package metadata and contents fail-closed.
dpkg-deb -I "$OUT_DEB" >/dev/null
CONTENTS=$(dpkg-deb -c "$OUT_DEB")
for needle in \
	"./$BIN_REL/omp" \
	"./$LIB_REL/bun" \
	"./$LIB_REL/cli.js" \
	"./$LIB_REL/libomp-compat.so" \
	"./$LIB_REL/node_modules/@oh-my-pi/pi-natives/native/pi_natives.android-arm64.node"; do
	grep -F -- "$needle" >/dev/null <<<"$CONTENTS" || { echo "error: missing $needle in $OUT_DEB" >&2; exit 1; }
done
if grep -iE -- 'chromium|headless_shell|(^|/)chrome$' >/dev/null <<<"$CONTENTS"; then
	echo "error: unexpected Chromium entry in $OUT_DEB" >&2
	exit 1
fi

echo "Built $OUT_DEB ($(du -h "$OUT_DEB" | awk '{print $1}'), version=$DEB_VERSION)"
