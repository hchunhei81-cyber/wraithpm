#!/usr/bin/env bash
set -euo pipefail

REPO="${WRAITHPM_REPO:-hchunhei81-cyber/wraithpm}"
if [ -n "${WRAITHPM_VERSION:-}" ]; then
  VERSION="$WRAITHPM_VERSION"
else
  TARGET_REPO="${REPO:-${WRAITHPM_REPO:-hchunhei81-cyber/wraithpm}}"
  LATEST_TAG="$(curl -fsSL -H 'User-Agent: wraithpm-installer' "https://api.github.com/repos/${TARGET_REPO}/releases/latest" 2>/dev/null | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)"
  VERSION="${LATEST_TAG:-v2.0.0}"
fi
INSTALL_DIR="${WRAITHPM_INSTALL_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
  Darwin) os="apple-darwin" ;;
  Linux)  os="unknown-linux-gnu" ;;
  *)
    echo "[error] unsupported OS: $(uname -s)" >&2
    exit 1
    ;;
esac

case "$(uname -m)" in
  arm64|aarch64) arch="aarch64" ;;
  x86_64)
    if [ "$os" = "apple-darwin" ]; then
      echo "[error] x86_64 macOS release archive is not published; use Apple Silicon (arm64) or build from source" >&2
      exit 1
    fi
    arch="x86_64"
    ;;
  *)
    echo "[error] unsupported architecture: $(uname -m)" >&2
    exit 1
    ;;
esac

target="${arch}-${os}"
archive_name="wraithpm-${VERSION}-${target}.tar.gz"
sha_name="${archive_name}.sha256"
base_url="https://github.com/${REPO}/releases/download/${VERSION}"

tmpdir="$(mktemp -d "${TMPDIR:-/tmp}/wpm_install.XXXXXX")"
cleanup() { rm -rf "$tmpdir"; }
trap cleanup EXIT

echo "[info] downloading ${archive_name} from ${REPO} (${VERSION})..."
curl --proto '=https' --tlsv1.2 -fsSL --max-time 30 -o "${tmpdir}/${archive_name}" "${base_url}/${archive_name}"
curl --proto '=https' --tlsv1.2 -fsSL --max-time 15 -o "${tmpdir}/${sha_name}" "${base_url}/${sha_name}"

expected_sha="$(awk '{print tolower($1)}' "${tmpdir}/${sha_name}")"
if ! printf '%s' "$expected_sha" | grep -Eq '^[0-9a-f]{64}$'; then
  echo "[error] invalid checksum file" >&2
  exit 1
fi

if command -v shasum >/dev/null 2>&1; then
  actual_sha="$(shasum -a 256 "${tmpdir}/${archive_name}" | awk '{print tolower($1)}')"
elif command -v sha256sum >/dev/null 2>&1; then
  actual_sha="$(sha256sum "${tmpdir}/${archive_name}" | awk '{print tolower($1)}')"
else
  echo "[error] neither shasum nor sha256sum found" >&2
  exit 1
fi

if [ "$expected_sha" != "$actual_sha" ]; then
  echo "[error] sha256 mismatch: expected $expected_sha, got $actual_sha" >&2
  exit 1
fi

tar -xzf "${tmpdir}/${archive_name}" -C "$tmpdir"
if [ ! -f "${tmpdir}/wpm" ]; then
  echo "[error] archive missing 'wpm' binary" >&2
  exit 1
fi

mkdir -p "$INSTALL_DIR"
cp "${tmpdir}/wpm" "${INSTALL_DIR}/wpm.new.$$"
chmod 0755 "${INSTALL_DIR}/wpm.new.$$"
mv -f "${INSTALL_DIR}/wpm.new.$$" "${INSTALL_DIR}/wpm"

echo "[ok] installed wpm (${VERSION}) to ${INSTALL_DIR}/wpm"

case ":$PATH:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    shell_name="$(basename "${SHELL:-}")"
    case "$shell_name" in
      zsh)  rc_file="$HOME/.zshrc" ;;
      bash)
        if [ -f "$HOME/.bashrc" ]; then
          rc_file="$HOME/.bashrc"
        else
          rc_file="$HOME/.profile"
        fi
        ;;
      *)    rc_file="$HOME/.profile" ;;
    esac

    export_line="export PATH=\"${INSTALL_DIR}:\$PATH\""
    if [ ! -f "$rc_file" ] || ! grep -Fqx "$export_line" "$rc_file" 2>/dev/null; then
      printf '\n# Added by wraithpm installer\n%s\n' "$export_line" >> "$rc_file"
      echo "[info] added ${INSTALL_DIR} to PATH in ${rc_file}"
      echo "[hint] run: source \"${rc_file}\" (or open a new terminal) to use 'wpm' directly"
    fi
    ;;
esac
