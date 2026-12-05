#!/usr/bin/env sh
# portonf one-line installer for macOS and Linux
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/eemirhanzeyrek/portonf/main/install.sh | sh
#   PORTONF_VERSION=v0.4.0 curl -fsSL https://raw.githubusercontent.com/eemirhanzeyrek/portonf/main/install.sh | sh

set -eu

REPO="eemirhanzeyrek/portonf"
BIN_NAME="portonf"

detect_target() {
  OS="$(uname -s)"
  ARCH="$(uname -m)"

  case "$OS" in
    Darwin)
      case "$ARCH" in
        arm64|aarch64) echo "aarch64-apple-darwin" ;;
        x86_64) echo "x86_64-apple-darwin" ;;
        *)
          echo "Unsupported macOS architecture: $ARCH" >&2
          exit 1
          ;;
      esac
      ;;
    Linux)
      case "$ARCH" in
        x86_64|amd64) echo "x86_64-unknown-linux-gnu" ;;
        aarch64|arm64) echo "aarch64-unknown-linux-gnu" ;;
        *)
          echo "Unsupported Linux architecture: $ARCH (build from source with 'cargo install --git https://github.com/$REPO')" >&2
          exit 1
          ;;
      esac
      ;;
    *)
      echo "Unsupported OS: $OS (on Windows, download the .zip from GitHub Releases)" >&2
      exit 1
      ;;
  esac
}

resolve_version() {
  if [ -n "${PORTONF_VERSION:-}" ]; then
    echo "$PORTONF_VERSION"
    return
  fi

  TAG="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    | head -n 1)"

  if [ -z "$TAG" ]; then
    echo "Could not determine latest release tag from GitHub." >&2
    exit 1
  fi
  echo "$TAG"
}

verify_checksum() {
  ARCHIVE_FILE="$1"
  SUM_FILE="$2"

  EXPECTED="$(awk '{print $1}' "$SUM_FILE")"
  if command -v shasum >/dev/null 2>&1; then
    ACTUAL="$(shasum -a 256 "$ARCHIVE_FILE" | awk '{print $1}')"
  elif command -v sha256sum >/dev/null 2>&1; then
    ACTUAL="$(sha256sum "$ARCHIVE_FILE" | awk '{print $1}')"
  else
    echo "Warning: neither shasum nor sha256sum found; skipping checksum verification." >&2
    return 0
  fi

  if [ "$EXPECTED" != "$ACTUAL" ]; then
    echo "Checksum verification failed!" >&2
    echo "  Expected: $EXPECTED" >&2
    echo "  Actual:   $ACTUAL" >&2
    exit 1
  fi
}

main() {
  TARGET="$(detect_target)"
  VERSION="$(resolve_version)"
  ARCHIVE="${BIN_NAME}-${VERSION}-${TARGET}.tar.gz"
  BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"

  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "$TMP_DIR"' EXIT

  echo "Installing ${BIN_NAME} ${VERSION} (${TARGET})..."
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
  curl -fsSL "${BASE_URL}/${ARCHIVE}.sha256" -o "${TMP_DIR}/${ARCHIVE}.sha256"

  verify_checksum "${TMP_DIR}/${ARCHIVE}" "${TMP_DIR}/${ARCHIVE}.sha256"

  tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
  SRC_BIN="${TMP_DIR}/${BIN_NAME}-${VERSION}-${TARGET}/${BIN_NAME}"

  if [ -n "${PORTONF_INSTALL_DIR:-}" ]; then
    INSTALL_DIR="$PORTONF_INSTALL_DIR"
  elif [ -w "/usr/local/bin" ]; then
    INSTALL_DIR="/usr/local/bin"
  else
    INSTALL_DIR="${HOME}/.local/bin"
    mkdir -p "$INSTALL_DIR"
  fi

  install -m 755 "$SRC_BIN" "${INSTALL_DIR}/${BIN_NAME}"
  echo "Successfully installed ${BIN_NAME} to ${INSTALL_DIR}/${BIN_NAME}"

  case ":$PATH:" in
    *":${INSTALL_DIR}:"*) ;;
    *)
      echo ""
      echo "Note: ${INSTALL_DIR} is not in your PATH. Add this to your shell profile:"
      echo "  export PATH=\"${INSTALL_DIR}:\$PATH\""
      ;;
  esac
}

main "$@"
