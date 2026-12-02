#!/usr/bin/env bash
set -euo pipefail

REPO="${WRAITHPM_REPO:-hchunhei81-cyber/wraithpm}"
VERSION="${WRAITHPM_VERSION:-v0.1.0}"
INSTALL_DIR="${WRAITHPM_INSTALL_DIR:-/usr/local/bin}"

log() {
  printf '[wraithpm] %s\n' "$*"
}

err() {
  printf '[wraithpm][error] %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "Required command not found: $1"
}

detect_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"

  case "${os}:${arch}" in
    Darwin:arm64) echo "aarch64-apple-darwin" ;;
    Darwin:x86_64) echo "x86_64-apple-darwin" ;;
    Linux:x86_64) echo "x86_64-unknown-linux-gnu" ;;
    Linux:aarch64|Linux:arm64) echo "aarch64-unknown-linux-gnu" ;;
    *) err "Unsupported platform: ${os} (${arch})" ;;
  esac
}

install_from_release_or_source() {
  local target url tmp_dir archive_path
  target="$(detect_target)"
  tmp_dir="$(mktemp -d)"
  trap 'rm -rf "$tmp_dir"' EXIT

  archive_path="${tmp_dir}/wraithpm-${VERSION}-${target}.tar.gz"
  url="https://github.com/${REPO}/releases/download/${VERSION}/wraithpm-${VERSION}-${target}.tar.gz"

  log "Downloading ${url}..."
  if curl -fsSL "$url" -o "$archive_path"; then
    tar -xzf "$archive_path" -C "$tmp_dir"
    mkdir -p "$INSTALL_DIR"
    install -m 0755 "${tmp_dir}/wpm" "${INSTALL_DIR}/wpm"
    log "Installed wpm (${VERSION}) to ${INSTALL_DIR}/wpm"
    return 0
  fi

  log "Prebuilt archive not found for ${target}; falling back to cargo build..."
  need_cmd cargo
  need_cmd git

  local src_dir="${tmp_dir}/src"
  git clone --depth 1 --branch "$VERSION" "https://github.com/${REPO}.git" "$src_dir"
  cargo build --release --manifest-path "${src_dir}/Cargo.toml" -p wraithpm-cli

  mkdir -p "$INSTALL_DIR"
  install -m 0755 "${src_dir}/target/release/wpm" "${INSTALL_DIR}/wpm"
  log "Built and installed wpm (${VERSION}) to ${INSTALL_DIR}/wpm"
}

main() {
  need_cmd curl
  need_cmd tar
  install_from_release_or_source

  if ! command -v wpm >/dev/null 2>&1; then
    log "Add ${INSTALL_DIR} to your PATH to run 'wpm' directly."
  fi
  log "Done. Try: wpm -h"
}

main "$@"
