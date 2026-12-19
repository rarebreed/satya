#!/usr/bin/env bash
# Build Satya Podman images and install rootless systemd Quadlets for Stage 1 GCE hosting.
#
# Usage:
#   ./deploy/gcp/install-quadlets.sh [--with-ai-gm] [--no-build]

set -euo pipefail

WITH_AI_GM=0
NO_BUILD=0

for arg in "$@"; do
  case "${arg}" in
    --with-ai-gm)
      WITH_AI_GM=1
      ;;
    --no-build)
      NO_BUILD=1
      ;;
    -h|--help)
      echo "Usage: $0 [--with-ai-gm] [--no-build]"
      exit 0
      ;;
    *)
      echo "Unknown option: ${arg}" >&2
      echo "Usage: $0 [--with-ai-gm] [--no-build]" >&2
      exit 1
      ;;
  esac
done

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
CONFIG_DIR="${HOME}/.config/satya"
ENV_FILE="${CONFIG_DIR}/satya.env"
QUADLET_DIR="${HOME}/.config/containers/systemd"

if [[ ! -f "${ENV_FILE}" ]]; then
  echo "Missing ${ENV_FILE}." >&2
  echo "Create it first (chmod 600 ${ENV_FILE}) per deploy/gcp/README.md." >&2
  exit 1
fi

read_env_value() {
  local key="$1"
  local line
  line="$(grep -E "^[[:space:]]*${key}=" "${ENV_FILE}" | tail -n 1 || true)"
  if [[ -z "${line}" ]]; then
    return 0
  fi
  local val="${line#*=}"
  val="${val%%#*}"
  val="${val#"${val%%[![:space:]]*}"}"
  val="${val%"${val##*[![:space:]]}"}"
  if [[ "${val}" =~ ^\"(.*)\"$ ]]; then
    val="${BASH_REMATCH[1]}"
  elif [[ "${val}" =~ ^\'(.*)\'$ ]]; then
    val="${BASH_REMATCH[1]}"
  fi
  printf '%s' "${val}"
}

for required_var in SATYA_DOMAIN SATYA_GCS_BUCKET SATYA_BACKUP_BUCKET SATYA_AI_GM_SERVICE_TOKEN; do
  if [[ -z "$(read_env_value "${required_var}")" ]]; then
    echo "Required variable ${required_var} is missing or empty in ${ENV_FILE}." >&2
    exit 1
  fi
done

mkdir -p "${CONFIG_DIR}" "${QUADLET_DIR}"
install -m 0644 "${SCRIPT_DIR}/Caddyfile" "${CONFIG_DIR}/Caddyfile"
install -m 0644 "${SCRIPT_DIR}/litestream.yml" "${CONFIG_DIR}/litestream.yml"

if [[ "${NO_BUILD}" -eq 0 ]]; then
  echo "==> Building localhost/satya-server:prod..."
  podman build -f "${SCRIPT_DIR}/Containerfile.server" -t localhost/satya-server:prod "${REPO_ROOT}"
  if [[ "${WITH_AI_GM}" -eq 1 ]]; then
    echo "==> Building localhost/satya-ai-gm:prod..."
    podman build -f "${SCRIPT_DIR}/Containerfile.ai-gm" -t localhost/satya-ai-gm:prod "${REPO_ROOT}"
  fi
fi

CORE_QUADLETS=(
  satya.network
  satya-data.volume
  caddy-data.volume
  caddy-config.volume
  satya-server.container
  caddy.container
  litestream.container
)

for unit in "${CORE_QUADLETS[@]}"; do
  install -m 0644 "${SCRIPT_DIR}/quadlets/${unit}" "${QUADLET_DIR}/${unit}"
done

if [[ "${WITH_AI_GM}" -eq 1 ]]; then
  install -m 0644 "${SCRIPT_DIR}/quadlets/satya-ai-gm.container" "${QUADLET_DIR}/satya-ai-gm.container"
fi

echo "==> Reloading systemd user units..."
systemctl --user daemon-reload

SERVICES=(satya-server.service litestream.service caddy.service)
if [[ "${WITH_AI_GM}" -eq 1 ]]; then
  SERVICES+=(satya-ai-gm.service)
fi

echo "==> Starting/restarting Quadlet services: ${SERVICES[*]}..."
systemctl --user restart "${SERVICES[@]}"

echo ""
systemctl --user --no-pager status "${SERVICES[@]}" || true
echo ""
echo "Deployment active. Useful commands:"
echo "  systemctl --user status ${SERVICES[*]}"
echo "  journalctl --user -u satya-server.service -f"
echo "  journalctl --user -u litestream.service -n 30"
echo "  podman ps"
