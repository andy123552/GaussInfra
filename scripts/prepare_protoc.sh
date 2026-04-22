#!/usr/bin/env bash
set -euo pipefail

DEFAULT_PROTOC_VERSION="34.1"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

PROTOC_VERSION="${PROTOC_VERSION:-${DEFAULT_PROTOC_VERSION}}"
INSTALL_ROOT="${PROTOC_INSTALL_DIR:-${REPO_ROOT}/.tools/protoc}"

PRINT_ENV=0
CHECK_ONLY=0

usage() {
  cat <<'EOF'
Usage: scripts/prepare_protoc.sh [--print-env] [--check] [--version VERSION]

Prepare a repo-local protoc binary under .tools/protoc/current.

Options:
  --print-env         Print shell exports for PROTOC and PATH.
  --check             Exit non-zero if the repo-local protoc is missing.
  --version VERSION   Override the default protoc version.
  -h, --help          Show this help message.

Environment variables:
  PROTOC_VERSION      Override the default protoc version.
  PROTOC_INSTALL_DIR  Override the install root. Default: <repo>/.tools/protoc
EOF
}

log() {
  if [[ "${PRINT_ENV}" -eq 1 ]]; then
    printf '%s\n' "$*" >&2
  else
    printf '%s\n' "$*"
  fi
}

fail() {
  printf '%s\n' "$*" >&2
  exit 1
}

detect_platform() {
  local os
  local arch

  os="$(uname -s)"
  arch="$(uname -m)"

  case "${os}" in
    Linux) os="linux" ;;
    Darwin) os="osx" ;;
    *)
      fail "Unsupported OS '${os}'. Set PROTOC manually or extend scripts/prepare_protoc.sh."
      ;;
  esac

  case "${arch}" in
    x86_64|amd64) arch="x86_64" ;;
    aarch64|arm64) arch="aarch_64" ;;
    *)
      fail "Unsupported architecture '${arch}'. Set PROTOC manually or extend scripts/prepare_protoc.sh."
      ;;
  esac

  printf '%s-%s\n' "${os}" "${arch}"
}

download_archive() {
  local url="$1"
  local output="$2"

  if command -v curl >/dev/null 2>&1; then
    curl --fail --location --silent --show-error --retry 3 --output "${output}" "${url}"
    return 0
  fi

  if command -v wget >/dev/null 2>&1; then
    wget --quiet --output-document="${output}" "${url}"
    return 0
  fi

  fail "Neither curl nor wget is available. Install one of them or set PROTOC manually."
}

extract_archive() {
  local archive="$1"
  local destination="$2"

  mkdir -p "${destination}"

  if command -v unzip >/dev/null 2>&1; then
    unzip -q "${archive}" -d "${destination}"
    return 0
  fi

  if command -v bsdtar >/dev/null 2>&1; then
    bsdtar -xf "${archive}" -C "${destination}"
    return 0
  fi

  if command -v python3 >/dev/null 2>&1; then
    python3 - "${archive}" "${destination}" <<'PY'
import pathlib
import sys
import zipfile

archive = pathlib.Path(sys.argv[1])
destination = pathlib.Path(sys.argv[2])

with zipfile.ZipFile(archive) as zf:
    zf.extractall(destination)
PY
    return 0
  fi

  fail "Unable to extract ${archive}. Install unzip, bsdtar, or python3."
}

ensure_local_protoc() {
  local platform
  local target_dir
  local current_link
  local protoc_bin
  local archive_url
  local tmp_dir
  local archive_path
  local extracted_dir

  platform="$(detect_platform)"
  target_dir="${INSTALL_ROOT}/${PROTOC_VERSION}/${platform}"
  current_link="${INSTALL_ROOT}/current"
  protoc_bin="${target_dir}/bin/protoc"

  if [[ -x "${protoc_bin}" ]]; then
    mkdir -p "${INSTALL_ROOT}"
    ln -sfn "${target_dir}" "${current_link}"
    printf '%s\n' "${protoc_bin}"
    return 0
  fi

  if [[ "${CHECK_ONLY}" -eq 1 ]]; then
    fail "Repo-local protoc is missing at ${protoc_bin}. Run ./scripts/prepare_protoc.sh first."
  fi

  archive_url="https://github.com/protocolbuffers/protobuf/releases/download/v${PROTOC_VERSION}/protoc-${PROTOC_VERSION}-${platform}.zip"
  tmp_dir="$(mktemp -d)"
  archive_path="${tmp_dir}/protoc.zip"
  extracted_dir="${tmp_dir}/extract"

  trap 'rm -rf "${tmp_dir}"' EXIT

  log "Downloading protoc ${PROTOC_VERSION} for ${platform} from ${archive_url}"
  download_archive "${archive_url}" "${archive_path}"

  log "Extracting protoc into ${target_dir}"
  extract_archive "${archive_path}" "${extracted_dir}"

  mkdir -p "$(dirname -- "${target_dir}")"
  rm -rf "${target_dir}"
  mv "${extracted_dir}" "${target_dir}"
  ln -sfn "${target_dir}" "${current_link}"

  if [[ ! -x "${protoc_bin}" ]]; then
    fail "protoc download completed but ${protoc_bin} is missing."
  fi

  trap - EXIT
  rm -rf "${tmp_dir}"

  printf '%s\n' "${protoc_bin}"
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --print-env)
      PRINT_ENV=1
      shift
      ;;
    --check)
      CHECK_ONLY=1
      shift
      ;;
    --version)
      [[ $# -ge 2 ]] || fail "--version requires a value"
      PROTOC_VERSION="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      fail "Unknown argument: $1"
      ;;
  esac
done

PROTOC_BIN="$(ensure_local_protoc)"
CURRENT_BIN_DIR="${INSTALL_ROOT}/current/bin"

if [[ "${PRINT_ENV}" -eq 1 ]]; then
  printf 'export PROTOC=%q\n' "${INSTALL_ROOT}/current/bin/protoc"
  printf 'export PATH=%q:$PATH\n' "${CURRENT_BIN_DIR}"
  exit 0
fi

if [[ "${CHECK_ONLY}" -eq 1 ]]; then
  exit 0
fi

log "Prepared protoc at ${PROTOC_BIN}"
log "Run the following before Cargo commands in this shell:"
log "  eval \"\$(./scripts/prepare_protoc.sh --print-env)\""
log "  protoc --version"
