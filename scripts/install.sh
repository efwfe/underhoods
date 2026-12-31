#!/usr/bin/env sh
set -eu

REPO="${UNDERHOODS_REPO:-${UNDERS_REPO:-efwfe/underhoods}}"
PREFIX="${HOME}/.local"
VERSION="latest"
FROM_SOURCE=0
RUN_SETUP=1
SETUP_ARGS=""

usage() {
  cat <<EOF
Usage: scripts/install.sh [options]

Installs or updates underhoods (binary: uh, symlink: underhoods -> uh) from
GitHub Releases (${REPO}) latest into ~/.local/bin/uh.
Re-run the same command to update to the latest release without overwriting your data.

Options:
  --prefix <dir>      Install prefix (default: ~/.local, binary at <dir>/bin/uh)
  --repo <owner/repo> GitHub repository (default: ${REPO}, env: UNDERHOODS_REPO)
  --version <tag>     Install a specific release tag (e.g. v0.2.0), default: latest
  --from-source       Build from local source using cargo install (requires Rust)
  --mcp               Also write read-only MCP config for detected agents during setup
  --agent <preset>    Configure analysis backend preset (auto, claude, codex, gemini, opencode, pi)
  --no-setup          Only install/update the binary; skip uh setup / init --refresh
  -h, --help          Show this help message
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --prefix)
      PREFIX="$2"
      shift 2
      ;;
    --repo)
      REPO="$2"
      shift 2
      ;;
    --version)
      VERSION="$2"
      shift 2
      ;;
    --from-source)
      FROM_SOURCE=1
      shift
      ;;
    --mcp)
      SETUP_ARGS="${SETUP_ARGS} --mcp"
      shift
      ;;
    --agent)
      SETUP_ARGS="${SETUP_ARGS} --agent $2"
      shift 2
      ;;
    --no-setup)
      RUN_SETUP=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

detect_target() {
  os="$(uname -s)"
  arch="$(uname -m)"
  case "${os}" in
    Darwin) os_part="apple-darwin" ;;
    Linux) os_part="unknown-linux-gnu" ;;
    *)
      echo "Unsupported OS: ${os} (try --from-source)" >&2
      exit 1
      ;;
  esac
  case "${arch}" in
    arm64|aarch64) arch_part="aarch64" ;;
    x86_64|amd64) arch_part="x86_64" ;;
    *)
      echo "Unsupported CPU architecture: ${arch} (try --from-source)" >&2
      exit 1
      ;;
  esac
  echo "${arch_part}-${os_part}"
}

verify_checksum() {
  archive_path="$1"
  archive_name="$2"
  sums_path="$3"
  expected="$(awk -v name="${archive_name}" '$2 == name || $2 == "*" name { print $1; exit }' "${sums_path}")"
  if [ -z "${expected}" ]; then
    echo "Warning: ${archive_name} not found in SHA256SUMS.txt, skipping checksum verification" >&2
    return 0
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${archive_path}" | awk '{ print $1 }')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${archive_path}" | awk '{ print $1 }')"
  else
    echo "Warning: neither sha256sum nor shasum found, skipping checksum verification" >&2
    return 0
  fi
  if [ "${actual}" != "${expected}" ]; then
    echo "Error: SHA256 checksum mismatch (expected ${expected}, got ${actual})" >&2
    exit 1
  fi
}

BIN_PATH="${PREFIX}/bin/uh"
IS_UPDATE=0
if [ -x "${BIN_PATH}" ]; then
  IS_UPDATE=1
fi

if [ "${FROM_SOURCE}" -eq 1 ]; then
  SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
  REPO_DIR="$(CDPATH= cd -- "${SCRIPT_DIR}/.." && pwd)"
  echo "Building and installing uh from source to ${BIN_PATH} ..."
  cargo install --path "${REPO_DIR}" --root "${PREFIX}" --force
else
  if ! command -v curl >/dev/null 2>&1; then
    echo "Error: curl is required to download prebuilt binaries from GitHub Releases" >&2
    exit 1
  fi
  TARGET="$(detect_target)"
  ARCHIVE="uh-${TARGET}.tar.gz"
  if [ "${VERSION}" = "latest" ]; then
    BASE_URL="https://github.com/${REPO}/releases/latest/download"
  else
    BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
  fi

  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "${TMP_DIR}"' EXIT

  if [ "${IS_UPDATE}" -eq 1 ]; then
    echo "Updating uh (${VERSION}, ${TARGET}) ..."
  else
    echo "Installing uh (${VERSION}, ${TARGET}) ..."
  fi
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
  if curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"; then
    verify_checksum "${TMP_DIR}/${ARCHIVE}" "${ARCHIVE}" "${TMP_DIR}/SHA256SUMS.txt"
  else
    echo "Warning: failed to download SHA256SUMS.txt, skipping checksum verification" >&2
  fi

  tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "${TMP_DIR}"
  if [ ! -f "${TMP_DIR}/uh" ]; then
    echo "Error: uh binary not found in archive" >&2
    exit 1
  fi

  mkdir -p "${PREFIX}/bin"
  TMP_BIN="${PREFIX}/bin/.uh.tmp.$$"
  cp "${TMP_DIR}/uh" "${TMP_BIN}"
  chmod 755 "${TMP_BIN}"
  mv -f "${TMP_BIN}" "${BIN_PATH}"
  echo "Installed ${BIN_PATH}"
fi

ln -sf uh "${PREFIX}/bin/underhoods"
echo "Linked alias ${PREFIX}/bin/underhoods -> uh"

case ":${PATH}:" in
  *":${PREFIX}/bin:"*) ;;
  *)
    echo "Note: ${PREFIX}/bin is not on your PATH. Add it to your shell profile:"
    echo "  export PATH=\"${PREFIX}/bin:\$PATH\""
    ;;
esac

if [ "${RUN_SETUP}" -eq 1 ]; then
  DATA_HOME="${UNDERHOODS_HOME:-${UNDERS_HOME:-${HOME}/.underhoods}}"
  if [ ! -e "${DATA_HOME}" ] && [ -d "${HOME}/.unders" ]; then
    DATA_HOME="${HOME}/.unders"
  fi
  if [ "${IS_UPDATE}" -eq 1 ] && [ -f "${DATA_HOME}/config.yaml" ]; then
    "${BIN_PATH}" init --refresh
  fi
  # shellcheck disable=SC2086
  "${BIN_PATH}" setup ${SETUP_ARGS}
fi
