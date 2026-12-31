#!/usr/bin/env sh
set -eu

REPO="${UNDERS_REPO:-efwfe/underhoods}"
PREFIX="${HOME}/.local"
VERSION="latest"
FROM_SOURCE=0
RUN_SETUP=1
SETUP_ARGS=""

usage() {
  cat <<EOF
用法: scripts/install.sh [选项]

默认从 GitHub Releases (${REPO}) 的 latest 下载预编译二进制并安装/更新到 ~/.local/bin/unders（同时创建简写软链 ud -> unders）。
重复执行同一条命令即可更新到最新版本（不会覆盖你的知识库数据）。

选项:
  --prefix <dir>      安装前缀目录（默认 ~/.local，二进制安装到 <dir>/bin/unders）
  --repo <owner/repo> 指定 GitHub 仓库（默认 ${REPO}，也可用 UNDERS_REPO 环境变量）
  --version <tag>     安装指定版本（如 v0.1.0），默认 latest
  --from-source       改为从本地源码编译安装（需要 Rust 工具链）
  --mcp               在 setup 阶段同时为已探测的 agent 写入只读 MCP 配置
  --agent <preset>    配置分析后端预设（auto、claude、codex、gemini、opencode、pi）
  --no-setup          仅安装/更新二进制，不执行 unders setup / init --refresh
  -h, --help          显示帮助信息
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
      echo "未知选项: $1" >&2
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
      echo "不支持的操作系统: ${os}（可使用 --from-source 编译安装）" >&2
      exit 1
      ;;
  esac
  case "${arch}" in
    arm64|aarch64) arch_part="aarch64" ;;
    x86_64|amd64) arch_part="x86_64" ;;
    *)
      echo "不支持的 CPU 架构: ${arch}（可使用 --from-source 编译安装）" >&2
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
    echo "警告: SHA256SUMS.txt 中未找到 ${archive_name}，跳过校验" >&2
    return 0
  fi
  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${archive_path}" | awk '{ print $1 }')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${archive_path}" | awk '{ print $1 }')"
  else
    echo "警告: 未找到 sha256sum/shasum，跳过校验" >&2
    return 0
  fi
  if [ "${actual}" != "${expected}" ]; then
    echo "错误: SHA256 校验失败（期望 ${expected}，实际 ${actual}）" >&2
    exit 1
  fi
}

BIN_PATH="${PREFIX}/bin/unders"
IS_UPDATE=0
if [ -x "${BIN_PATH}" ]; then
  IS_UPDATE=1
fi

if [ "${FROM_SOURCE}" -eq 1 ]; then
  SCRIPT_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
  REPO_DIR="$(CDPATH= cd -- "${SCRIPT_DIR}/.." && pwd)"
  echo "从源码编译安装 unders 到 ${BIN_PATH} ..."
  cargo install --path "${REPO_DIR}" --root "${PREFIX}" --force
else
  if ! command -v curl >/dev/null 2>&1; then
    echo "错误: 需要 curl 才能从 GitHub Releases 下载预编译二进制" >&2
    exit 1
  fi
  TARGET="$(detect_target)"
  ARCHIVE="unders-${TARGET}.tar.gz"
  if [ "${VERSION}" = "latest" ]; then
    BASE_URL="https://github.com/${REPO}/releases/latest/download"
  else
    BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
  fi

  TMP_DIR="$(mktemp -d)"
  trap 'rm -rf "${TMP_DIR}"' EXIT

  if [ "${IS_UPDATE}" -eq 1 ]; then
    echo "正在更新 unders (${VERSION}, ${TARGET}) ..."
  else
    echo "正在安装 unders (${VERSION}, ${TARGET}) ..."
  fi
  curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
  if curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"; then
    verify_checksum "${TMP_DIR}/${ARCHIVE}" "${ARCHIVE}" "${TMP_DIR}/SHA256SUMS.txt"
  else
    echo "警告: 未能下载 SHA256SUMS.txt，跳过校验" >&2
  fi

  tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "${TMP_DIR}"
  if [ ! -f "${TMP_DIR}/unders" ]; then
    echo "错误: 压缩包中未找到 unders 可执行文件" >&2
    exit 1
  fi

  mkdir -p "${PREFIX}/bin"
  TMP_BIN="${PREFIX}/bin/.unders.tmp.$$"
  cp "${TMP_DIR}/unders" "${TMP_BIN}"
  chmod 755 "${TMP_BIN}"
  mv -f "${TMP_BIN}" "${BIN_PATH}"
  echo "已安装到 ${BIN_PATH}"
fi

ln -sf unders "${PREFIX}/bin/ud"
echo "已创建简写命令 ${PREFIX}/bin/ud -> unders"

case ":${PATH}:" in
  *":${PREFIX}/bin:"*) ;;
  *)
    echo "提示: ${PREFIX}/bin 不在当前 PATH 中，可将以下内容加入 shell 配置文件："
    echo "  export PATH=\"${PREFIX}/bin:\$PATH\""
    ;;
esac

if [ "${RUN_SETUP}" -eq 1 ]; then
  UNDERS_DATA_HOME="${UNDERS_HOME:-${HOME}/.unders}"
  if [ "${IS_UPDATE}" -eq 1 ] && [ -f "${UNDERS_DATA_HOME}/config.yaml" ]; then
    "${BIN_PATH}" init --refresh
  fi
  # shellcheck disable=SC2086
  "${BIN_PATH}" setup ${SETUP_ARGS}
fi
