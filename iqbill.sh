#!/usr/bin/env bash
# ==============================================================================
# IQ Bill (Laravel for Rust) — Production Linux Easy Installer & Manager
# ==============================================================================
# Features:
#   - Live status panel (Active/Inactive, bound HTTP & GoWA ports, /up health)
#   - Interactive menu & CLI subcommands (install, status, port, start, stop,
#     restart, update, logs, gowa-sync, backup, list, uninstall)
#   - Custom HTTP & Go-WhatsApp port configuration with free-port validation
#   - Automatic OS detection (Ubuntu, Debian, CentOS, RHEL, Rocky, Alma, Fedora)
#   - Automatic base dependency installation & official Docker Engine + Compose v2
#   - Multi-instance isolation via COMPOSE_PROJECT_NAME & separate volumes/ports
#   - Zero hardcoded secrets: auto-generated APP_KEY, admin & GoWA passwords
#
# Usage:
#   sudo bash iqbill.sh                           # Interactive menu
#   sudo bash iqbill.sh install [options]         # Install & deploy instance
#   sudo bash iqbill.sh status                    # Check active status & ports
#   sudo bash iqbill.sh port                      # Change custom HTTP / GoWA port
#   sudo bash iqbill.sh start|stop|restart        # Control stack lifecycle
#   sudo bash iqbill.sh update                    # Pull latest code & rebuild
#   sudo bash iqbill.sh logs [service]            # Tail container logs
#   sudo bash iqbill.sh gowa-sync                 # Sync Go-WhatsApp config to DB
#   sudo bash iqbill.sh backup                    # Trigger encrypted .iqb backup
#   sudo bash iqbill.sh list                      # List all instances on server
#   sudo bash iqbill.sh uninstall [options]       # Safe / full uninstaller
# ==============================================================================

set -Eeuo pipefail

# ------------------------------------------------------------------------------
# Constants & Defaults
# ------------------------------------------------------------------------------
readonly SCRIPT_VERSION="2.0.0-rust"
readonly APP_BRAND="IQ Bill (Laravel for Rust)"
readonly DEFAULT_INSTALL_DIR="/opt/iqbill"
readonly DEFAULT_INSTANCE_NAME="iqbill"
readonly DEFAULT_REPO_URL="${IQBILL_REPO_URL:-https://github.com/nasrulmufid/iqbill-rust.git}"
readonly DEFAULT_MYSQL_IMAGE="mysql:8.4"
readonly DEFAULT_GOWA_IMAGE="aldinokemal2104/go-whatsapp-web-multidevice:latest"
readonly LOG_DIR="/var/log/iqbill"
readonly TIMESTAMP="$(date +%Y%m%d-%H%M%S)"
readonly SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"

# Runtime CLI options
ACTION=""
SERVICE_ARG=""
INSTALL_DIR=""
INSTANCE_NAME=""
REPO_URL=""
OPT_APP_PORT=""
OPT_GOWA_PORT=""
NON_INTERACTIVE=false
AUTO_YES=false
PURGE_VOLUMES=false
PURGE_IMAGES=false
PURGE_FILES=false
PURGE_DOCKER=false

# Detected environment globals
OS_ID=""
OS_NAME=""
OS_VERSION_ID=""
OS_CODENAME=""
OS_FAMILY=""
PKG_MGR=""
ARCH=""
LOG_FILE=""
CURRENT_STEP="Initialization"
SPINNER_PID=""

# Configured deployment values
CFG_INSTANCE_NAME="$DEFAULT_INSTANCE_NAME"
CFG_APP_URL=""
CFG_TRUSTED_HOSTS=""
CFG_APP_BIND="0.0.0.0"
CFG_APP_PORT="8080"
CFG_GOWA_PORT="3000"
CFG_COMPANY_NAME="IQ Bill Net"
CFG_ADMIN_EMAIL="admin@iqbill.local"
CFG_ADMIN_PASSWORD=""
CFG_GOWA_USER="iqbill"
CFG_ENV_CREATED=false

# ------------------------------------------------------------------------------
# Terminal Colors & Output Helpers
# ------------------------------------------------------------------------------
if [[ -t 1 ]] && [[ "${TERM:-dumb}" != "dumb" ]]; then
    readonly C_RESET=$'\033[0m'
    readonly C_BOLD=$'\033[1m'
    readonly C_DIM=$'\033[2m'
    readonly C_RED=$'\033[0;31m'
    readonly C_GREEN=$'\033[0;32m'
    readonly C_YELLOW=$'\033[0;33m'
    readonly C_BLUE=$'\033[0;34m'
    readonly C_CYAN=$'\033[0;36m'
    readonly C_MAGENTA=$'\033[0;35m'
else
    readonly C_RESET=""
    readonly C_BOLD=""
    readonly C_DIM=""
    readonly C_RED=""
    readonly C_GREEN=""
    readonly C_YELLOW=""
    readonly C_BLUE=""
    readonly C_CYAN=""
    readonly C_MAGENTA=""
fi

log_raw() {
    local msg="$1"
    if [[ -n "$LOG_FILE" && -w "$(dirname "$LOG_FILE")" ]]; then
        printf '[%s] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$msg" >> "$LOG_FILE" 2>/dev/null || true
    fi
}

info()  { printf '%s[INFO]%s  %s\n' "$C_BLUE" "$C_RESET" "$1"; log_raw "INFO: $1"; }
ok()    { printf '%s[OK]%s    %s\n' "$C_GREEN" "$C_RESET" "$1"; log_raw "OK: $1"; }
warn()  { printf '%s[WARN]%s  %s\n' "$C_YELLOW" "$C_RESET" "$1"; log_raw "WARN: $1"; }
err()   { printf '%s[ERROR]%s %s\n' "$C_RED" "$C_RESET" "$1" >&2; log_raw "ERROR: $1"; }

die() {
    err "$1"
    if [[ -n "$LOG_FILE" && -f "$LOG_FILE" ]]; then
        printf '\n%sDiagnostic log:%s %s\n' "$C_YELLOW" "$C_RESET" "$LOG_FILE" >&2
        printf '%sLast 20 lines of log:%s\n' "$C_DIM" "$C_RESET" >&2
        tail -n 20 "$LOG_FILE" >&2 || true
    fi
    exit 1
}

progress_bar() {
    local current="$1"
    local total="$2"
    local width=28
    local filled=$(( current * width / total ))
    local empty=$(( width - filled ))
    local percent=$(( current * 100 / total ))
    local bar_filled="" bar_empty=""
    (( filled > 0 )) && bar_filled="$(printf '%*s' "$filled" '' | tr ' ' '#')"
    (( empty > 0 ))  && bar_empty="$(printf '%*s' "$empty" '' | tr ' ' '-')"
    printf '%s[%s%s] %3d%% (%d/%d)%s' "$C_CYAN" "$bar_filled" "$bar_empty" "$percent" "$current" "$total" "$C_RESET"
}

step_banner() {
    local num="$1"
    local total="$2"
    local title="$3"
    CURRENT_STEP="Step ${num}/${total}: ${title}"
    printf '\n%s======================================================================%s\n' "$C_CYAN" "$C_RESET"
    printf '  %s  %s%s%s\n' "$(progress_bar "$num" "$total")" "$C_BOLD" "$title" "$C_RESET"
    printf '%s======================================================================%s\n' "$C_CYAN" "$C_RESET"
    log_raw "=== ${CURRENT_STEP} ==="
}

stop_spinner() {
    if [[ -n "$SPINNER_PID" ]]; then
        kill "$SPINNER_PID" 2>/dev/null || true
        wait "$SPINNER_PID" 2>/dev/null || true
        SPINNER_PID=""
        [[ -t 1 ]] && printf '\r\033[K'
    fi
}

run_logged() {
    local desc="$1"
    shift
    log_raw "CMD: $*"

    if [[ -t 1 ]]; then
        local frames='|/-\'
        (
            local i=0
            while true; do
                printf '\r  %s[%c]%s %s...' "$C_CYAN" "${frames:i++%4:1}" "$C_RESET" "$desc"
                sleep 0.15
            done
        ) &
        SPINNER_PID=$!
    else
        info "${desc}..."
    fi

    local rc=0
    if [[ -n "$LOG_FILE" ]]; then
        "$@" >> "$LOG_FILE" 2>&1 || rc=$?
    else
        "$@" >/dev/null 2>&1 || rc=$?
    fi

    stop_spinner

    if (( rc != 0 )); then
        err "${desc} failed (exit code ${rc})."
        return "$rc"
    fi
    ok "${desc}"
    return 0
}

on_error() {
    local line_no="$1"
    local cmd="$2"
    stop_spinner
    err "Command failed at line ${line_no} during '${CURRENT_STEP}': ${cmd}"
    if [[ -n "$LOG_FILE" && -f "$LOG_FILE" ]]; then
        printf '\n%sFull log saved to:%s %s\n' "$C_YELLOW" "$C_RESET" "$LOG_FILE" >&2
        printf '%sLast 25 log lines:%s\n' "$C_DIM" "$C_RESET" >&2
        tail -n 25 "$LOG_FILE" >&2 || true
    fi
    exit 1
}

on_interrupt() {
    stop_spinner
    printf '\n'
    warn "Operation interrupted by user during '${CURRENT_STEP}'."
    exit 130
}

trap 'on_error "${LINENO}" "${BASH_COMMAND}"' ERR
trap 'on_interrupt' INT TERM
trap 'stop_spinner' EXIT

# ------------------------------------------------------------------------------
# Logging, Privilege & Prompt Helpers
# ------------------------------------------------------------------------------
init_logging() {
    local mode="${1:-manage}"
    if [[ "$EUID" -eq 0 ]]; then
        mkdir -p "$LOG_DIR"
        LOG_FILE="${LOG_DIR}/${mode}-${TIMESTAMP}.log"
    else
        LOG_FILE="/tmp/iqbill-${mode}-${TIMESTAMP}.log"
    fi
    : > "$LOG_FILE"
    chmod 600 "$LOG_FILE" 2>/dev/null || true
    log_raw "Started ${APP_BRAND} manager v${SCRIPT_VERSION} (mode=${mode})"
}

require_root() {
    if [[ "$EUID" -ne 0 ]]; then
        die "This operation requires root privileges. Please re-run with: sudo bash $0 $*"
    fi
}

prompt_value() {
    local label="$1"
    local default_val="$2"
    local __var_name="$3"

    if [[ "$NON_INTERACTIVE" == "true" ]]; then
        printf -v "$__var_name" '%s' "$default_val"
        return 0
    fi

    local input=""
    if [[ -n "$default_val" ]]; then
        read -r -p "  ${label} [${default_val}]: " input
        input="${input:-$default_val}"
    else
        read -r -p "  ${label}: " input
    fi
    printf -v "$__var_name" '%s' "$input"
}

prompt_yes_no() {
    local question="$1"
    local default_ans="${2:-y}"

    if [[ "$AUTO_YES" == "true" || "$NON_INTERACTIVE" == "true" ]]; then
        [[ "$default_ans" =~ ^[Yy]$ ]] && return 0 || return 1
    fi

    local hint="[Y/n]"
    [[ "$default_ans" =~ ^[Nn]$ ]] && hint="[y/N]"

    local reply=""
    while true; do
        read -r -p "  ${question} ${hint}: " reply
        reply="${reply:-$default_ans}"
        case "$reply" in
            [Yy]|[Yy][Ee][Ss]) return 0 ;;
            [Nn]|[Nn][Oo])     return 1 ;;
            *) warn "Please answer yes (y) or no (n)." ;;
        esac
    done
}

# ------------------------------------------------------------------------------
# Secret, Port, Env & Instance Helpers
# ------------------------------------------------------------------------------
generate_secret() {
    local len="${1:-24}"
    if command -v openssl >/dev/null 2>&1; then
        openssl rand -base64 "$((len * 2))" | tr -dc 'A-Za-z0-9' | head -c "$len"
    else
        tr -dc 'A-Za-z0-9' </dev/urandom | head -c "$len"
    fi
}

generate_app_key() {
    local raw=""
    if command -v openssl >/dev/null 2>&1; then
        raw="$(openssl rand -base64 32 | tr -d '\r\n')"
    else
        raw="$(head -c 32 /dev/urandom | base64 | tr -d '\r\n')"
    fi
    printf 'base64:%s' "$raw"
}

detect_public_ip() {
    local ip=""
    if command -v curl >/dev/null 2>&1; then
        for url in "https://api.ipify.org" "https://ipv4.icanhazip.com" "https://ifconfig.me/ip"; do
            ip="$(curl -4fsS --max-time 3 "$url" 2>/dev/null | tr -d '[:space:]' || true)"
            if [[ "$ip" =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]]; then
                printf '%s' "$ip"
                return 0
            fi
        done
    fi
    return 1
}

detect_local_ip() {
    local ip=""
    if command -v ip >/dev/null 2>&1; then
        ip="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{for (i=1;i<=NF;i++) if ($i=="src") {print $(i+1); exit}}' || true)"
    fi
    if [[ -z "$ip" ]] && command -v hostname >/dev/null 2>&1; then
        ip="$(hostname -I 2>/dev/null | awk '{print $1}' || true)"
    fi
    printf '%s' "${ip:-127.0.0.1}"
}

detect_server_ip() {
    local ip=""
    ip="$(detect_public_ip || true)"
    if [[ -z "$ip" ]]; then
        ip="$(detect_local_ip)"
    fi
    printf '%s' "${ip:-127.0.0.1}"
}

is_valid_port() {
    local port="$1"
    [[ "$port" =~ ^[0-9]+$ ]] && (( port >= 1 && port <= 65535 ))
}

is_port_in_use() {
    local port="$1"
    if command -v ss >/dev/null 2>&1; then
        ss -H -ltn "sport = :${port}" 2>/dev/null | grep -q .
        return $?
    elif command -v netstat >/dev/null 2>&1; then
        netstat -ltn 2>/dev/null | awk '{print $4}' | grep -Eq "[:.]${port}$"
        return $?
    fi
    return 1
}

find_next_free_port() {
    local start_port="$1"
    local p="$start_port"
    while (( p <= 65000 )); do
        if ! is_port_in_use "$p"; then
            printf '%s' "$p"
            return 0
        fi
        p=$((p + 1))
    done
    printf '%s' "$start_port"
}

set_env_var() {
    local file="$1"
    local key="$2"
    local value="$3"
    local formatted="$value"

    if [[ "$value" == *" "* || "$value" == *"#"* ]]; then
        formatted="\"${value//\"/\\\"}\""
    fi

    local tmp_file
    tmp_file="$(mktemp)"
    awk -v k="$key" -v v="$formatted" '
        BEGIN { updated = 0 }
        $0 ~ "^[[:space:]]*" k "=" {
            print k "=" v
            updated = 1
            next
        }
        { print }
        END {
            if (!updated) print k "=" v
        }
    ' "$file" > "$tmp_file"
    mv "$tmp_file" "$file"
}

get_env_var() {
    local file="$1"
    local key="$2"
    [[ -f "$file" ]] || return 0
    awk -F= -v k="$key" '
        $0 ~ "^[[:space:]]*" k "=" {
            sub("^[[:space:]]*" k "=", "")
            gsub(/^["'\'']|["'\'']$/, "")
            gsub(/\r$/, "")
            print
            exit
        }
    ' "$file"
}

sanitize_instance_name() {
    local raw="$1"
    local clean
    clean="$(printf '%s' "$raw" \
        | tr '[:upper:]' '[:lower:]' \
        | sed -E 's/[^a-z0-9_-]+/-/g; s/^[^a-z0-9]+//; s/[-_]+$//')"
    printf '%s' "${clean:-$DEFAULT_INSTANCE_NAME}"
}

is_iqbill_rust_dir() {
    local dir="$1"
    [[ -f "${dir}/docker-compose.yml" && -f "${dir}/Cargo.toml" ]]
}

resolve_target_dir() {
    if [[ -n "$INSTALL_DIR" ]]; then
        printf '%s' "$INSTALL_DIR"
        return 0
    fi
    if [[ -n "$INSTANCE_NAME" ]]; then
        local sanitized
        sanitized="$(sanitize_instance_name "$INSTANCE_NAME")"
        if [[ -d "/opt/${sanitized}" ]]; then
            printf '%s' "/opt/${sanitized}"
            return 0
        fi
    fi
    if is_iqbill_rust_dir "$SCRIPT_DIR"; then
        printf '%s' "$SCRIPT_DIR"
        return 0
    fi
    if is_iqbill_rust_dir "$DEFAULT_INSTALL_DIR"; then
        printf '%s' "$DEFAULT_INSTALL_DIR"
        return 0
    fi
    printf '%s' "$DEFAULT_INSTALL_DIR"
}

resolve_instance_name_from_dir() {
    local dir="$1"
    local name=""

    if [[ -n "$INSTANCE_NAME" ]]; then
        name="$INSTANCE_NAME"
    elif [[ -f "${dir}/.env" ]]; then
        name="$(get_env_var "${dir}/.env" "COMPOSE_PROJECT_NAME")"
    fi

    if [[ -z "$name" && -n "$dir" ]]; then
        name="$(basename "$dir")"
    fi

    sanitize_instance_name "${name:-$DEFAULT_INSTANCE_NAME}"
}

compose_cmd() {
    local dir="$1"
    shift
    (cd "$dir" && docker compose "$@")
}

# ------------------------------------------------------------------------------
# Live Status & Port Inspection Helpers
# ------------------------------------------------------------------------------
get_container_state() {
    local cname="$1"
    if ! command -v docker >/dev/null 2>&1; then
        printf 'no-docker'
        return 0
    fi
    docker inspect -f '{{.State.Status}}' "$cname" 2>/dev/null || printf 'missing'
}

get_container_health() {
    local cname="$1"
    if ! command -v docker >/dev/null 2>&1; then
        printf 'none'
        return 0
    fi
    docker inspect -f '{{if .State.Health}}{{.State.Health.Status}}{{else}}none{{end}}' "$cname" 2>/dev/null || printf 'none'
}

get_live_mapped_port() {
    local cname="$1"
    local container_port="$2"
    if ! command -v docker >/dev/null 2>&1; then
        return 0
    fi
    docker port "$cname" "${container_port}/tcp" 2>/dev/null | head -n 1 || true
}

format_service_badge() {
    local svc="$1"
    local state="$2"
    local health="$3"
    if [[ "$state" == "running" ]]; then
        if [[ "$health" == "healthy" || "$health" == "none" ]]; then
            printf '%s%s:UP%s' "$C_GREEN" "$svc" "$C_RESET"
        elif [[ "$health" == "starting" ]]; then
            printf '%s%s:STARTING%s' "$C_YELLOW" "$svc" "$C_RESET"
        else
            printf '%s%s:UNHEALTHY%s' "$C_RED" "$svc" "$C_RESET"
        fi
    elif [[ "$state" == "missing" || "$state" == "no-docker" ]]; then
        printf '%s%s:NONE%s' "$C_DIM" "$svc" "$C_RESET"
    else
        printf '%s%s:%s%s' "$C_RED" "$svc" "${state^^}" "$C_RESET"
    fi
}

print_live_status_panel() {
    local target_dir
    target_dir="$(resolve_target_dir)"
    local instance
    instance="$(resolve_instance_name_from_dir "$target_dir")"
    local env_file="${target_dir}/.env"

    local docker_status="${C_RED}NOT INSTALLED${C_RESET}"
    local has_docker=false
    if command -v docker >/dev/null 2>&1; then
        has_docker=true
        local dver
        dver="$(docker version --format '{{.Server.Version}}' 2>/dev/null || docker --version 2>/dev/null | awk '{print $3}' | tr -d ',')"
        if docker compose version >/dev/null 2>&1; then
            local cver
            cver="$(docker compose version --short 2>/dev/null || echo 'v2')"
            docker_status="${C_GREEN}INSTALLED${C_RESET} (Engine ${dver:-ok}, Compose ${cver})"
        else
            docker_status="${C_YELLOW}ENGINE ONLY${C_RESET} (Compose plugin missing)"
        fi
    fi

    local mysql_state app_state queue_state sched_state gowa_state
    local mysql_health app_health queue_health sched_health
    mysql_state="$(get_container_state "${instance}_mysql")"
    mysql_health="$(get_container_health "${instance}_mysql")"
    app_state="$(get_container_state "${instance}_app")"
    app_health="$(get_container_health "${instance}_app")"
    queue_state="$(get_container_state "${instance}_queue")"
    queue_health="$(get_container_health "${instance}_queue")"
    sched_state="$(get_container_state "${instance}_scheduler")"
    sched_health="$(get_container_health "${instance}_scheduler")"
    gowa_state="$(get_container_state "${instance}_gowa")"

    local running_count=0
    [[ "$mysql_state" == "running" ]] && running_count=$((running_count + 1))
    [[ "$app_state" == "running" ]] && running_count=$((running_count + 1))
    [[ "$queue_state" == "running" ]] && running_count=$((running_count + 1))
    [[ "$sched_state" == "running" ]] && running_count=$((running_count + 1))
    [[ "$gowa_state" == "running" ]] && running_count=$((running_count + 1))

    local cfg_port cfg_bind cfg_url cfg_gowa_port cfg_gowa_bind
    cfg_port="$(get_env_var "$env_file" "APP_PORT")"
    cfg_bind="$(get_env_var "$env_file" "APP_HOST_BIND")"
    cfg_url="$(get_env_var "$env_file" "APP_URL")"
    cfg_gowa_port="$(get_env_var "$env_file" "GOWA_HOST_PORT")"
    cfg_gowa_bind="$(get_env_var "$env_file" "GOWA_HOST_BIND")"
    cfg_port="${cfg_port:-8080}"
    cfg_bind="${cfg_bind:-0.0.0.0}"
    cfg_gowa_port="${cfg_gowa_port:-3000}"
    cfg_gowa_bind="${cfg_gowa_bind:-127.0.0.1}"

    local live_app_binding live_gowa_binding
    live_app_binding="$(get_live_mapped_port "${instance}_app" "8000")"
    live_gowa_binding="$(get_live_mapped_port "${instance}_gowa" "3000")"

    local app_badge=""
    local http_probe="${C_DIM}-${C_RESET}"
    if [[ ! -f "${target_dir}/docker-compose.yml" ]]; then
        app_badge="${C_DIM}○ NOT INSTALLED${C_RESET}"
    elif [[ "$has_docker" == "false" ]]; then
        app_badge="${C_YELLOW}○ DOCKER NOT INSTALLED${C_RESET}"
    elif (( running_count == 5 )) && [[ "$app_health" == "healthy" || "$app_health" == "none" ]]; then
        app_badge="${C_BOLD}${C_GREEN}● ACTIVE (RUNNING 5/5)${C_RESET}"
        if command -v curl >/dev/null 2>&1 && curl -fsS --max-time 3 "http://127.0.0.1:${cfg_port}/up" >/dev/null 2>&1; then
            http_probe="${C_GREEN}HTTP 200 OK (/up)${C_RESET}"
        else
            http_probe="${C_YELLOW}No response on 127.0.0.1:${cfg_port}/up${C_RESET}"
        fi
    elif (( running_count > 0 )); then
        app_badge="${C_BOLD}${C_YELLOW}◐ PARTIAL / STARTING (${running_count}/5 running)${C_RESET}"
        if [[ "$app_state" == "running" ]] && command -v curl >/dev/null 2>&1 && curl -fsS --max-time 3 "http://127.0.0.1:${cfg_port}/up" >/dev/null 2>&1; then
            http_probe="${C_GREEN}HTTP 200 OK (/up)${C_RESET}"
        fi
    else
        app_badge="${C_BOLD}${C_RED}○ INACTIVE (STOPPED)${C_RESET}"
    fi

    printf '%s----------------------------------------------------------------------%s\n' "$C_DIM" "$C_RESET"
    printf '  App Status    : %s\n' "$app_badge"
    printf '  Instance      : %s%s%s (%s)\n' "$C_BOLD" "$instance" "$C_RESET" "$target_dir"
    printf '  Docker Engine : %s\n' "$docker_status"
    if [[ -f "$env_file" || -n "$live_app_binding" ]]; then
        printf '  HTTP Port     : %s%s%s (bind %s:%s -> container :8000)\n' \
            "$C_BOLD$C_CYAN" "${live_app_binding:-${cfg_bind}:${cfg_port}}" "$C_RESET" "$cfg_bind" "$cfg_port"
        printf '  App URL       : %s\n' "${cfg_url:-http://$(detect_server_ip):${cfg_port}}"
        printf '  Health Probe  : %s\n' "$http_probe"
        printf '  Go-WhatsApp   : %s (internal: http://gowa:3000)\n' "${live_gowa_binding:-${cfg_gowa_bind}:${cfg_gowa_port}}"
    else
        printf '  HTTP Port     : %sNot configured yet (default: 8080)%s\n' "$C_DIM" "$C_RESET"
    fi
    if [[ "$has_docker" == "true" && -f "${target_dir}/docker-compose.yml" ]]; then
        printf '  Services      : %s  %s  %s  %s  %s\n' \
            "$(format_service_badge "mysql" "$mysql_state" "$mysql_health")" \
            "$(format_service_badge "app" "$app_state" "$app_health")" \
            "$(format_service_badge "queue" "$queue_state" "$queue_health")" \
            "$(format_service_badge "scheduler" "$sched_state" "$sched_health")" \
            "$(format_service_badge "gowa" "$gowa_state" "none")"
    fi
    printf '%s----------------------------------------------------------------------%s\n' "$C_DIM" "$C_RESET"
}

# ------------------------------------------------------------------------------
# Step 1: OS Detection, Architecture & System Preflight
# ------------------------------------------------------------------------------
check_os_and_preflight() {
    [[ -r /etc/os-release ]] || die "Cannot detect Linux distribution (/etc/os-release not found)."
    # shellcheck source=/dev/null
    source /etc/os-release

    OS_ID="${ID:-unknown}"
    OS_NAME="${PRETTY_NAME:-$OS_ID}"
    OS_VERSION_ID="${VERSION_ID:-}"
    OS_CODENAME="${VERSION_CODENAME:-${UBUNTU_CODENAME:-}}"

    local raw_arch
    raw_arch="$(uname -m)"
    case "$raw_arch" in
        x86_64|amd64)  ARCH="amd64" ;;
        aarch64|arm64) ARCH="arm64" ;;
        *) die "Unsupported CPU architecture: ${raw_arch}. Supported: x86_64 (amd64), aarch64 (arm64)." ;;
    esac

    case "$OS_ID" in
        ubuntu|debian)
            OS_FAMILY="debian"
            PKG_MGR="apt"
            ;;
        centos|rhel|rocky|almalinux|ol)
            OS_FAMILY="rhel"
            if command -v dnf >/dev/null 2>&1; then
                PKG_MGR="dnf"
            else
                PKG_MGR="yum"
            fi
            ;;
        fedora)
            OS_FAMILY="fedora"
            PKG_MGR="dnf"
            ;;
        *)
            if [[ "${ID_LIKE:-}" == *debian* ]]; then
                OS_FAMILY="debian"
                PKG_MGR="apt"
            elif [[ "${ID_LIKE:-}" == *rhel* || "${ID_LIKE:-}" == *fedora* ]]; then
                OS_FAMILY="rhel"
                PKG_MGR="$(command -v dnf >/dev/null 2>&1 && echo dnf || echo yum)"
            else
                die "Unsupported Linux distribution '${OS_NAME}' (${OS_ID}). Supported: Ubuntu, Debian, CentOS, RHEL, Rocky, AlmaLinux, Fedora."
            fi
            ;;
    esac

    ok "Detected OS          : ${OS_NAME} (${OS_ID} ${OS_VERSION_ID}, family=${OS_FAMILY})"
    ok "Detected Architecture: ${raw_arch} (${ARCH})"
    ok "Package Manager      : ${PKG_MGR}"

    # Disk space check (Rust + Node Docker multi-stage build needs sufficient disk)
    local avail_kb avail_gb
    avail_kb="$(df -Pk / | awk 'NR==2 {print $4}')"
    avail_gb=$(( avail_kb / 1024 / 1024 ))
    if (( avail_gb < 3 )); then
        die "Insufficient free disk space on /: ${avail_gb} GB available (minimum 3 GB required, 8+ GB recommended for Docker Rust build)."
    elif (( avail_gb < 8 )); then
        warn "Free disk space on / is ${avail_gb} GB (8+ GB recommended for smooth Docker Rust builds)."
    else
        ok "Available disk space : ${avail_gb} GB"
    fi

    # RAM & Swap check
    if [[ -r /proc/meminfo ]]; then
        local mem_mb swap_mb
        mem_mb="$(awk '/MemTotal:/ {printf "%d", $2/1024}' /proc/meminfo)"
        swap_mb="$(awk '/SwapTotal:/ {printf "%d", $2/1024}' /proc/meminfo)"
        if (( mem_mb < 1800 && swap_mb < 1024 )); then
            warn "Detected ${mem_mb} MB RAM and ${swap_mb} MB swap. Rust release compilation in Docker recommends >= 2 GB RAM (or 2 GB swap)."
        else
            ok "Detected memory      : ${mem_mb} MB RAM / ${swap_mb} MB Swap"
        fi
    fi

    # Internet connectivity check
    if command -v curl >/dev/null 2>&1; then
        if curl -fsSL --max-time 8 --head https://download.docker.com >/dev/null 2>&1; then
            ok "Outbound HTTPS check : reachable (download.docker.com)"
        else
            warn "Could not reach https://download.docker.com (will retry during package installation)."
        fi
    fi
}

# ------------------------------------------------------------------------------
# Step 2: Install Base System Prerequisites
# ------------------------------------------------------------------------------
install_base_prerequisites() {
    if [[ "$PKG_MGR" == "apt" ]]; then
        export DEBIAN_FRONTEND=noninteractive
        run_logged "Updating APT package index" apt-get update -y
        run_logged "Installing base prerequisites (curl, ca-certificates, gnupg, git, openssl, iproute2)" \
            apt-get install -y --no-install-recommends \
                ca-certificates \
                curl \
                gnupg \
                git \
                lsb-release \
                openssl \
                iproute2 \
                tar
        if [[ -z "$OS_CODENAME" ]] && command -v lsb_release >/dev/null 2>&1; then
            OS_CODENAME="$(lsb_release -cs)"
        fi
    else
        if [[ "$PKG_MGR" == "dnf" ]]; then
            run_logged "Installing DNF plugins and base prerequisites" \
                dnf install -y dnf-plugins-core ca-certificates curl git openssl iproute tar
        else
            run_logged "Installing YUM utils and base prerequisites" \
                yum install -y yum-utils ca-certificates curl git openssl iproute tar
        fi
    fi
}

# ------------------------------------------------------------------------------
# Step 3 & 4: Official Docker Engine, Buildx & Compose v2 Installation
# ------------------------------------------------------------------------------
docker_is_fully_installed() {
    command -v docker >/dev/null 2>&1 \
        && docker compose version >/dev/null 2>&1 \
        && docker buildx version >/dev/null 2>&1
}

install_docker_debian_ubuntu() {
    export DEBIAN_FRONTEND=noninteractive
    local repo_distro="$OS_ID"
    [[ "$repo_distro" != "ubuntu" && "$repo_distro" != "debian" ]] && repo_distro="debian"
    [[ -n "$OS_CODENAME" ]] || die "Unable to determine distribution codename for ${OS_NAME}."

    run_logged "Removing conflicting legacy Docker packages (if any)" \
        bash -c 'for pkg in docker.io docker-doc docker-compose docker-compose-v2 podman-docker containerd runc; do apt-get remove -y "$pkg" 2>/dev/null || true; done'

    install -m 0755 -d /etc/apt/keyrings
    run_logged "Downloading official Docker GPG key (${repo_distro})" \
        curl -fsSL "https://download.docker.com/linux/${repo_distro}/gpg" -o /etc/apt/keyrings/docker.asc
    chmod a+r /etc/apt/keyrings/docker.asc

    cat > /etc/apt/sources.list.d/docker.list <<EOF
deb [arch=${ARCH} signed-by=/etc/apt/keyrings/docker.asc] https://download.docker.com/linux/${repo_distro} ${OS_CODENAME} stable
EOF
    ok "Configured official Docker APT repository (${repo_distro}/${OS_CODENAME}, ${ARCH})"

    run_logged "Refreshing APT index with Docker repository" apt-get update -y
    run_logged "Installing Docker Engine, CLI, containerd, Buildx & Compose v2" \
        apt-get install -y \
            docker-ce \
            docker-ce-cli \
            containerd.io \
            docker-buildx-plugin \
            docker-compose-plugin
}

install_docker_rhel_fedora() {
    local repo_url="https://download.docker.com/linux/centos/docker-ce.repo"
    if [[ "$OS_ID" == "fedora" ]]; then
        repo_url="https://download.docker.com/linux/fedora/docker-ce.repo"
    elif [[ "$OS_ID" == "rhel" ]]; then
        repo_url="https://download.docker.com/linux/rhel/docker-ce.repo"
    fi

    run_logged "Removing conflicting legacy Docker/Podman packages (if any)" \
        bash -c "$PKG_MGR remove -y docker docker-client docker-client-latest docker-common docker-latest docker-latest-logrotate docker-logrotate docker-engine podman runc 2>/dev/null || true"

    if [[ "$PKG_MGR" == "dnf" ]]; then
        if dnf config-manager --help 2>&1 | grep -q -- '--add-repo'; then
            run_logged "Adding official Docker DNF repository" dnf config-manager --add-repo "$repo_url"
        else
            run_logged "Adding official Docker DNF5 repository" dnf config-manager addrepo --from-repofile="$repo_url" --overwrite
        fi
    else
        run_logged "Adding official Docker YUM repository" yum-config-manager --add-repo "$repo_url"
    fi

    run_logged "Installing Docker Engine, CLI, containerd, Buildx & Compose v2" \
        "$PKG_MGR" install -y \
            docker-ce \
            docker-ce-cli \
            containerd.io \
            docker-buildx-plugin \
            docker-compose-plugin
}

ensure_docker_running() {
    if command -v systemctl >/dev/null 2>&1; then
        run_logged "Enabling and starting docker.service" systemctl enable --now docker
    elif command -v service >/dev/null 2>&1; then
        run_logged "Starting docker service" service docker start
    fi

    local attempts=0
    while ! docker info >/dev/null 2>&1; do
        attempts=$((attempts + 1))
        (( attempts > 20 )) && die "Docker daemon did not become ready after 20 seconds."
        sleep 1
    done
    ok "Docker daemon is active and responding."
}

ensure_docker_installed() {
    if docker_is_fully_installed; then
        ok "Docker Engine, Buildx, and Compose v2 plugin are already installed."
        ensure_docker_running
        return 0
    fi

    info "Docker Engine / Compose v2 not found. Installing latest official Docker Engine..."
    if [[ "$OS_FAMILY" == "debian" ]]; then
        install_docker_debian_ubuntu
    else
        install_docker_rhel_fedora
    fi
    ensure_docker_running
}

verify_docker_installation() {
    local docker_ver compose_ver buildx_ver
    docker_ver="$(docker --version)" || die "docker --version failed."
    compose_ver="$(docker compose version)" || die "docker compose version failed."
    buildx_ver="$(docker buildx version)" || die "docker buildx version failed."

    ok "Verified: ${docker_ver}"
    ok "Verified: ${compose_ver}"
    ok "Verified: ${buildx_ver}"

    if [[ -n "${SUDO_USER:-}" && "${SUDO_USER}" != "root" ]]; then
        if ! id -nG "$SUDO_USER" 2>/dev/null | grep -qw docker; then
            usermod -aG docker "$SUDO_USER" 2>/dev/null || true
            info "Added '${SUDO_USER}' to the 'docker' group (effective on next login)."
        fi
    fi
}

# ------------------------------------------------------------------------------
# Step 5: Prepare Application Source Directory
# ------------------------------------------------------------------------------
prepare_application_source() {
    if [[ -n "$INSTANCE_NAME" ]]; then
        CFG_INSTANCE_NAME="$(sanitize_instance_name "$INSTANCE_NAME")"
    elif [[ -n "$INSTALL_DIR" && -f "${INSTALL_DIR}/.env" ]]; then
        CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$INSTALL_DIR")"
    elif is_iqbill_rust_dir "$SCRIPT_DIR" && [[ -f "${SCRIPT_DIR}/.env" ]]; then
        CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$SCRIPT_DIR")"
    else
        local suggested_instance="$DEFAULT_INSTANCE_NAME"
        if command -v docker >/dev/null 2>&1 && docker ps -a --format '{{.Names}}' 2>/dev/null | grep -qx "${DEFAULT_INSTANCE_NAME}_app"; then
            local idx=2
            while docker ps -a --format '{{.Names}}' 2>/dev/null | grep -qx "${DEFAULT_INSTANCE_NAME}_${idx}_app"; do
                idx=$((idx + 1))
            done
            suggested_instance="${DEFAULT_INSTANCE_NAME}_${idx}"
            info "Existing instance '${DEFAULT_INSTANCE_NAME}' detected -> suggesting '${suggested_instance}' for multi-instance isolation."
        fi
        prompt_value "Unique instance name (lowercase, e.g. iqbill, iqbill_cabang2)" "$suggested_instance" CFG_INSTANCE_NAME
        CFG_INSTANCE_NAME="$(sanitize_instance_name "$CFG_INSTANCE_NAME")"
    fi
    ok "Instance name        : ${CFG_INSTANCE_NAME}"

    if [[ -z "$INSTALL_DIR" ]]; then
        if is_iqbill_rust_dir "$SCRIPT_DIR"; then
            local script_existing_proj=""
            script_existing_proj="$(get_env_var "${SCRIPT_DIR}/.env" "COMPOSE_PROJECT_NAME")"
            if [[ -z "$script_existing_proj" || "$script_existing_proj" == "$CFG_INSTANCE_NAME" ]]; then
                INSTALL_DIR="$SCRIPT_DIR"
                info "Detected local IQ Bill (Rust) repository at ${INSTALL_DIR}"
            else
                local default_new_dir="/opt/${CFG_INSTANCE_NAME}"
                info "Current directory already belongs to instance '${script_existing_proj}'."
                prompt_value "Installation directory for new instance '${CFG_INSTANCE_NAME}'" "$default_new_dir" INSTALL_DIR
            fi
        else
            local default_dir="$DEFAULT_INSTALL_DIR"
            [[ "$CFG_INSTANCE_NAME" != "$DEFAULT_INSTANCE_NAME" ]] && default_dir="/opt/${CFG_INSTANCE_NAME}"
            prompt_value "Installation directory for '${CFG_INSTANCE_NAME}'" "$default_dir" INSTALL_DIR
        fi
    fi

    if is_iqbill_rust_dir "$INSTALL_DIR"; then
        ok "Using existing IQ Bill (Rust) source at ${INSTALL_DIR}"
        return 0
    fi

    if [[ -d "$INSTALL_DIR" ]] && [[ -n "$(ls -A "$INSTALL_DIR" 2>/dev/null || true)" ]]; then
        die "Directory ${INSTALL_DIR} exists and is not empty, but does not contain an IQ Bill Rust project (Cargo.toml + docker-compose.yml)."
    fi

    # If run from a local IQ Bill Rust repo and deploying a second instance into /opt/<name>, copy cleanly or clone
    if is_iqbill_rust_dir "$SCRIPT_DIR" && [[ "$INSTALL_DIR" != "$SCRIPT_DIR" ]] && [[ -z "$REPO_URL" ]]; then
        if prompt_yes_no "Copy source from local repository (${SCRIPT_DIR}) into ${INSTALL_DIR}?" "y"; then
            mkdir -p "$INSTALL_DIR"
            run_logged "Copying application source to ${INSTALL_DIR}" \
                bash -c "tar --exclude='.git' --exclude='target' --exclude='node_modules' --exclude='iqbill' --exclude='.env' --exclude='storage/app/*' -C '${SCRIPT_DIR}' -cf - . | tar -C '${INSTALL_DIR}' -xf -"
            ok "Copied IQ Bill source to ${INSTALL_DIR}"
            return 0
        fi
    fi

    local repo="${REPO_URL:-$DEFAULT_REPO_URL}"
    prompt_value "Git repository URL" "$repo" repo
    [[ -n "$repo" ]] || die "Git repository URL cannot be empty."

    mkdir -p "$(dirname "$INSTALL_DIR")"
    run_logged "Cloning IQ Bill repository into ${INSTALL_DIR}" git clone --depth 1 "$repo" "$INSTALL_DIR"

    is_iqbill_rust_dir "$INSTALL_DIR" || die "Cloned repository at ${INSTALL_DIR} is missing Cargo.toml or docker-compose.yml."
    ok "Application source ready at ${INSTALL_DIR}"
}

# ------------------------------------------------------------------------------
# Step 6: Configure Production .env & Custom Ports
# ------------------------------------------------------------------------------
configure_environment() {
    local env_file="${INSTALL_DIR}/.env"
    local template_file="${INSTALL_DIR}/.env.example"

    [[ -f "$template_file" ]] || die "Missing .env.example in ${INSTALL_DIR}."

    if [[ -f "$env_file" ]]; then
        warn "Existing ${env_file} detected."
        if ! prompt_yes_no "Keep existing .env and skip regenerating secrets?" "y"; then
            cp "$env_file" "${env_file}.bak.${TIMESTAMP}"
            chmod 600 "${env_file}.bak.${TIMESTAMP}"
            ok "Backed up previous .env to ${env_file}.bak.${TIMESTAMP}"
        else
            CFG_INSTANCE_NAME="$(get_env_var "$env_file" "COMPOSE_PROJECT_NAME")"
            CFG_APP_URL="$(get_env_var "$env_file" "APP_URL")"
            CFG_APP_BIND="$(get_env_var "$env_file" "APP_HOST_BIND")"
            CFG_APP_PORT="$(get_env_var "$env_file" "APP_PORT")"
            CFG_GOWA_PORT="$(get_env_var "$env_file" "GOWA_HOST_PORT")"
            CFG_ADMIN_EMAIL="$(get_env_var "$env_file" "ADMIN_EMAIL")"
            CFG_GOWA_USER="$(get_env_var "$env_file" "GOWA_BASIC_AUTH_USER")"

            CFG_INSTANCE_NAME="$(sanitize_instance_name "${CFG_INSTANCE_NAME:-$DEFAULT_INSTANCE_NAME}")"
            CFG_APP_BIND="${CFG_APP_BIND:-0.0.0.0}"
            CFG_APP_PORT="${CFG_APP_PORT:-8080}"
            CFG_GOWA_PORT="${CFG_GOWA_PORT:-3000}"
            CFG_GOWA_USER="${CFG_GOWA_USER:-iqbill}"

            if [[ -n "$OPT_APP_PORT" ]] && is_valid_port "$OPT_APP_PORT"; then
                CFG_APP_PORT="$OPT_APP_PORT"
                set_env_var "$env_file" "APP_PORT" "$CFG_APP_PORT"
            fi
            if [[ -n "$OPT_GOWA_PORT" ]] && is_valid_port "$OPT_GOWA_PORT"; then
                CFG_GOWA_PORT="$OPT_GOWA_PORT"
                set_env_var "$env_file" "GOWA_HOST_PORT" "$CFG_GOWA_PORT"
            fi

            ok "Preserved existing ${env_file} (instance=${CFG_INSTANCE_NAME}, port=${CFG_APP_PORT})."
            return 0
        fi
    fi

    local server_ip
    server_ip="$(detect_server_ip)"

    # HTTP port selection with free-port conflict check
    local suggested_port="${OPT_APP_PORT:-8080}"
    if is_port_in_use "$suggested_port"; then
        local free_port
        free_port="$(find_next_free_port $((suggested_port + 1)))"
        warn "Port ${suggested_port} is already in use -> suggesting free port ${free_port}."
        suggested_port="$free_port"
    fi

    if [[ -n "$OPT_APP_PORT" ]] && is_valid_port "$OPT_APP_PORT" && ! is_port_in_use "$OPT_APP_PORT"; then
        CFG_APP_PORT="$OPT_APP_PORT"
    else
        while true; do
            prompt_value "Custom HTTP port for IQ Bill web app" "$suggested_port" CFG_APP_PORT
            if ! is_valid_port "$CFG_APP_PORT"; then
                warn "Invalid port '${CFG_APP_PORT}'. Enter a number between 1 and 65535."
                continue
            fi
            if is_port_in_use "$CFG_APP_PORT"; then
                warn "Port ${CFG_APP_PORT} is currently in use on this host."
                if prompt_yes_no "Use port ${CFG_APP_PORT} anyway?" "n"; then
                    break
                fi
                suggested_port="$(find_next_free_port $((CFG_APP_PORT + 1)))"
                continue
            fi
            break
        done
    fi

    prompt_value "Host bind address (0.0.0.0 for LAN/public, 127.0.0.1 for Nginx/Caddy/Cloudflare Tunnel)" "0.0.0.0" CFG_APP_BIND

    local default_url="http://${server_ip}:${CFG_APP_PORT}"
    [[ "$CFG_APP_PORT" == "80" ]] && default_url="http://${server_ip}"
    prompt_value "Public Application URL (e.g. https://billing.isp-anda.id or ${default_url})" "$default_url" CFG_APP_URL
    CFG_APP_URL="${CFG_APP_URL%/}"

    local default_trusted_hosts=""
    if [[ "$CFG_APP_URL" != *"://${server_ip}"* && "$server_ip" != "127.0.0.1" ]]; then
        default_trusted_hosts="$server_ip"
    fi
    prompt_value "Additional trusted hosts (comma-separated, e.g. ${server_ip} or *, leave blank for APP_URL only)" "$default_trusted_hosts" CFG_TRUSTED_HOSTS

    # Go-WhatsApp loopback host port
    local suggested_gowa_port="${OPT_GOWA_PORT:-3000}"
    if is_port_in_use "$suggested_gowa_port"; then
        local free_gowa
        free_gowa="$(find_next_free_port $((suggested_gowa_port + 1)))"
        warn "Port ${suggested_gowa_port} is already in use -> suggesting Go-WhatsApp port ${free_gowa}."
        suggested_gowa_port="$free_gowa"
    fi

    if [[ -n "$OPT_GOWA_PORT" ]] && is_valid_port "$OPT_GOWA_PORT" && ! is_port_in_use "$OPT_GOWA_PORT"; then
        CFG_GOWA_PORT="$OPT_GOWA_PORT"
    else
        while true; do
            prompt_value "Go-WhatsApp (GOWA) host loopback port (127.0.0.1)" "$suggested_gowa_port" CFG_GOWA_PORT
            if ! is_valid_port "$CFG_GOWA_PORT"; then
                warn "Invalid port '${CFG_GOWA_PORT}'."
                continue
            fi
            if [[ "$CFG_GOWA_PORT" == "$CFG_APP_PORT" ]]; then
                warn "Go-WhatsApp port cannot be identical to App HTTP port (${CFG_APP_PORT})."
                suggested_gowa_port="$(find_next_free_port $((CFG_GOWA_PORT + 1)))"
                continue
            fi
            if is_port_in_use "$CFG_GOWA_PORT"; then
                warn "Port ${CFG_GOWA_PORT} is currently in use on this host."
                if prompt_yes_no "Use port ${CFG_GOWA_PORT} anyway?" "n"; then
                    break
                fi
                suggested_gowa_port="$(find_next_free_port $((CFG_GOWA_PORT + 1)))"
                continue
            fi
            break
        done
    fi

    prompt_value "ISP / Company Name" "IQ Bill Net" CFG_COMPANY_NAME
    prompt_value "Initial Super Admin Email" "admin@iqbill.local" CFG_ADMIN_EMAIL
    prompt_value "Go-WhatsApp Basic Auth Username" "iqbill" CFG_GOWA_USER

    local secure_cookie="false"
    if [[ "$CFG_APP_URL" == https://* ]]; then
        secure_cookie="true"
        info "HTTPS APP_URL detected -> enabling SESSION_SECURE_COOKIE=true"
    else
        secure_cookie="false"
        info "HTTP APP_URL detected -> setting SESSION_SECURE_COOKIE=false (enable true after adding HTTPS)"
    fi

    local app_key gowa_pass db_pass db_root_pass cookie_slug
    app_key="$(generate_app_key)"
    gowa_pass="$(generate_secret 24)"
    db_pass="$(generate_secret 24)"
    db_root_pass="$(generate_secret 28)"
    CFG_ADMIN_PASSWORD="$(generate_secret 16)"
    cookie_slug="$(printf '%s' "$CFG_INSTANCE_NAME" | tr '-' '_')"

    cp "$template_file" "$env_file"
    set_env_var "$env_file" "COMPOSE_PROJECT_NAME" "$CFG_INSTANCE_NAME"
    set_env_var "$env_file" "APP_ENV" "production"
    set_env_var "$env_file" "APP_DEBUG" "false"
    set_env_var "$env_file" "APP_KEY" "$app_key"
    set_env_var "$env_file" "APP_URL" "$CFG_APP_URL"
    set_env_var "$env_file" "APP_TRUSTED_HOSTS" "$CFG_TRUSTED_HOSTS"
    set_env_var "$env_file" "APP_HOST_BIND" "$CFG_APP_BIND"
    set_env_var "$env_file" "APP_PORT" "$CFG_APP_PORT"
    set_env_var "$env_file" "SERVER_HOST" "0.0.0.0"
    set_env_var "$env_file" "SERVER_PORT" "8000"
    set_env_var "$env_file" "MYSQL_IMAGE" "$DEFAULT_MYSQL_IMAGE"
    set_env_var "$env_file" "DB_CONNECTION" "mysql"
    set_env_var "$env_file" "DB_HOST" "mysql"
    set_env_var "$env_file" "DB_PORT" "3306"
    set_env_var "$env_file" "DB_DATABASE" "iqbill"
    set_env_var "$env_file" "DB_USERNAME" "iqbill"
    set_env_var "$env_file" "DB_PASSWORD" "$db_pass"
    set_env_var "$env_file" "DB_ROOT_PASSWORD" "$db_root_pass"
    set_env_var "$env_file" "DB_MAX_CONNECTIONS" "20"
    set_env_var "$env_file" "DATABASE_URL" "mysql://iqbill:${db_pass}@mysql:3306/iqbill"
    set_env_var "$env_file" "SESSION_DRIVER" "database"
    set_env_var "$env_file" "SESSION_ENCRYPT" "true"
    set_env_var "$env_file" "SESSION_COOKIE" "${cookie_slug}_session"
    set_env_var "$env_file" "SESSION_SECURE_COOKIE" "$secure_cookie"
    set_env_var "$env_file" "CACHE_STORE" "database"
    set_env_var "$env_file" "QUEUE_CONNECTION" "database"
    set_env_var "$env_file" "ISP_COMPANY_NAME" "$CFG_COMPANY_NAME"
    set_env_var "$env_file" "ADMIN_EMAIL" "$CFG_ADMIN_EMAIL"
    set_env_var "$env_file" "ADMIN_PASSWORD" "$CFG_ADMIN_PASSWORD"
    set_env_var "$env_file" "ADMIN_REQUIRE_PASSWORD_CHANGE" "true"
    set_env_var "$env_file" "GOWA_IMAGE" "$DEFAULT_GOWA_IMAGE"
    set_env_var "$env_file" "GOWA_API_URL" "http://gowa:3000"
    set_env_var "$env_file" "GOWA_BASIC_AUTH_USER" "$CFG_GOWA_USER"
    set_env_var "$env_file" "GOWA_BASIC_AUTH_PASSWORD" "$gowa_pass"
    set_env_var "$env_file" "GOWA_DEVICE_ID" "$CFG_INSTANCE_NAME"
    set_env_var "$env_file" "GOWA_HOST_BIND" "127.0.0.1"
    set_env_var "$env_file" "GOWA_HOST_PORT" "$CFG_GOWA_PORT"
    set_env_var "$env_file" "GOWA_AUTO_SYNC" "true"
    set_env_var "$env_file" "AUTO_MIGRATE" "true"
    set_env_var "$env_file" "AUTO_SEED" "true"

    chmod 600 "$env_file"
    CFG_ENV_CREATED=true
    ok "Generated secure ${env_file} (chmod 600) for instance '${CFG_INSTANCE_NAME}'."
}

# ------------------------------------------------------------------------------
# Step 7-9: Validate, Build, Launch & Verify Health
# ------------------------------------------------------------------------------
validate_stack() {
    run_logged "Validating Docker Compose configuration (${CFG_INSTANCE_NAME})" \
        compose_cmd "$INSTALL_DIR" config --quiet
}

build_and_start_stack() {
    run_logged "Pulling MySQL 8.4 & Go-WhatsApp (GOWA) runtime images" \
        compose_cmd "$INSTALL_DIR" pull mysql gowa
    run_logged "Building IQ Bill Rust + React production image (first build may take several minutes)" \
        compose_cmd "$INSTALL_DIR" build app
    run_logged "Starting IQ Bill containers (${CFG_INSTANCE_NAME})" \
        compose_cmd "$INSTALL_DIR" up -d --remove-orphans
}

wait_for_stack_health() {
    local timeout_sec=180
    local elapsed=0
    local prefix="${CFG_INSTANCE_NAME:-iqbill}"
    local health_containers=(
        "${prefix}_mysql"
        "${prefix}_app"
        "${prefix}_queue"
        "${prefix}_scheduler"
    )

    info "Waiting for instance '${prefix}' containers to become healthy (timeout: ${timeout_sec}s)..."

    while (( elapsed < timeout_sec )); do
        local all_ready=true
        local summary=""
        local cname

        for cname in "${health_containers[@]}"; do
            local state health svc
            svc="${cname#"${prefix}_"}"
            state="$(get_container_state "$cname")"
            health="$(get_container_health "$cname")"

            if [[ "$state" == "exited" || "$state" == "dead" ]]; then
                [[ -t 1 ]] && printf '\n'
                err "Container '${cname}' exited unexpectedly (status: ${state})."
                docker logs --tail 40 "$cname" >> "$LOG_FILE" 2>&1 || true
                die "Container '${cname}' failed to start. Inspect via: docker compose -f ${INSTALL_DIR}/docker-compose.yml logs ${svc}"
            fi

            if [[ "$state" != "running" || ( "$health" != "healthy" && "$health" != "none" ) ]]; then
                all_ready=false
            fi
            summary+="${svc}:${health} "
        done

        local gowa_state
        gowa_state="$(get_container_state "${prefix}_gowa")"
        [[ "$gowa_state" != "running" ]] && all_ready=false
        summary+="gowa:${gowa_state}"

        if [[ -t 1 ]]; then
            printf '\r  [%3ds/%ds] %s   ' "$elapsed" "$timeout_sec" "$summary"
        fi

        if [[ "$all_ready" == "true" ]]; then
            [[ -t 1 ]] && printf '\n'
            ok "All 5 IQ Bill containers for instance '${prefix}' are healthy and running!"
            break
        fi

        sleep 3
        elapsed=$((elapsed + 3))
    done

    if (( elapsed >= timeout_sec )); then
        [[ -t 1 ]] && printf '\n'
        compose_cmd "$INSTALL_DIR" ps >> "$LOG_FILE" 2>&1 || true
        die "Timed out waiting for containers to report healthy after ${timeout_sec}s."
    fi

    if curl -fsS --max-time 10 "http://127.0.0.1:${CFG_APP_PORT}/up" >/dev/null 2>&1; then
        ok "HTTP health check passed: http://127.0.0.1:${CFG_APP_PORT}/up"
    else
        warn "Containers are running, but http://127.0.0.1:${CFG_APP_PORT}/up did not respond yet. Verify via: sudo bash $0 logs app"
    fi
}

print_install_summary() {
    printf '\n%s======================================================================%s\n' "$C_GREEN" "$C_RESET"
    printf '%s  IQ BILL (LARAVEL FOR RUST) DEPLOYMENT COMPLETE%s\n' "$C_BOLD$C_GREEN" "$C_RESET"
    printf '%s======================================================================%s\n' "$C_GREEN" "$C_RESET"
    printf '  Instance Name         : %s%s%s\n' "$C_BOLD" "$CFG_INSTANCE_NAME" "$C_RESET"
    printf '  Application URL       : %s%s%s\n' "$C_BOLD" "$CFG_APP_URL" "$C_RESET"
    if [[ -n "$CFG_TRUSTED_HOSTS" ]]; then
        printf '  Extra Trusted Hosts   : %s\n' "$CFG_TRUSTED_HOSTS"
    fi
    printf '  Host HTTP Port        : %s:%s -> container :8000\n' "$CFG_APP_BIND" "$CFG_APP_PORT"
    printf '  Database              : MySQL 8.4 (Docker volume: %s_mysql_data)\n' "$CFG_INSTANCE_NAME"
    printf '  Install Directory     : %s\n' "$INSTALL_DIR"
    printf '  Super Admin Email     : %s\n' "$CFG_ADMIN_EMAIL"
    if [[ "$CFG_ENV_CREATED" == "true" && -n "$CFG_ADMIN_PASSWORD" ]]; then
        printf '  Initial Temp Password : %s%s%s\n' "$C_BOLD$C_YELLOW" "$CFG_ADMIN_PASSWORD" "$C_RESET"
        printf '  %sSecurity Notice       : Mandatory password change will be enforced on first login.%s\n' "$C_YELLOW" "$C_RESET"
    else
        printf '  Initial Password      : (preserved from existing %s/.env)\n' "$INSTALL_DIR"
    fi
    printf '  Go-WhatsApp Internal  : http://gowa:3000 (isolated per instance)\n'
    printf '  Go-WhatsApp Host Bind : 127.0.0.1:%s (user: %s)\n' "$CFG_GOWA_PORT" "$CFG_GOWA_USER"
    printf '  Installation Log      : %s\n' "$LOG_FILE"
    printf '%s======================================================================%s\n' "$C_GREEN" "$C_RESET"
    printf '\n  Next steps:\n'
    printf '    1. Open %s and sign in as Super Admin.\n' "$CFG_APP_URL"
    printf '    2. Complete the mandatory first-login Super Admin password change.\n'
    printf '    3. Go to Admin -> Go-WhatsApp Device and scan the QR code.\n'
    printf '    4. Configure MikroTik routers & Sumopod QRIS payment settings.\n\n'
}

# ------------------------------------------------------------------------------
# Core Operations: Install, Status, Change Port, Start/Stop/Restart, Update, Logs
# ------------------------------------------------------------------------------
do_install() {
    init_logging "install"
    require_root "$@"

    printf '\n%s%s — Production Linux Easy Installer%s\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$C_RESET"
    printf '%sBilling RT/RW Net & Management PPPoE MikroTik (Axum + Tokio + React)%s\n' "$C_DIM" "$C_RESET"

    step_banner 1 9 "Checking OS Version, Architecture & System Preflight"
    check_os_and_preflight

    step_banner 2 9 "Installing Base System Prerequisites"
    install_base_prerequisites

    step_banner 3 9 "Installing Official Docker Engine, Buildx & Compose v2"
    ensure_docker_installed

    step_banner 4 9 "Verifying Docker Engine & Official Plugins"
    verify_docker_installation

    step_banner 5 9 "Preparing IQ Bill Application Source"
    prepare_application_source

    step_banner 6 9 "Configuring Production .env & Custom Ports"
    configure_environment

    step_banner 7 9 "Validating Docker Compose Stack Configuration"
    validate_stack

    step_banner 8 9 "Building & Launching Production Containers"
    build_and_start_stack

    step_banner 9 9 "Verifying Container Health & Finalizing Setup"
    wait_for_stack_health
    print_install_summary
}

do_status() {
    local target_dir
    target_dir="$(resolve_target_dir)"
    local instance
    instance="$(resolve_instance_name_from_dir "$target_dir")"

    printf '\n%s%s — Live Status & Port Information (%s)%s\n\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$instance" "$C_RESET"
    print_live_status_panel

    if command -v docker >/dev/null 2>&1 && [[ -f "${target_dir}/docker-compose.yml" ]]; then
        printf '\n  %sDocker Compose Containers:%s\n\n' "$C_BOLD" "$C_RESET"
        compose_cmd "$target_dir" ps
        printf '\n'
    elif [[ ! -f "${target_dir}/docker-compose.yml" ]]; then
        warn "No docker-compose.yml found at ${target_dir}. Run install first."
        printf '\n'
    fi
}

do_change_port() {
    init_logging "port"
    require_root "$@"

    local target_dir
    target_dir="$(resolve_target_dir)"
    local env_file="${target_dir}/.env"

    [[ -f "${target_dir}/docker-compose.yml" && -f "$env_file" ]] \
        || die "IQ Bill installation not found at ${target_dir} (missing docker-compose.yml or .env)."

    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$target_dir")"
    local cur_app_port cur_app_bind cur_app_url cur_gowa_port
    cur_app_port="$(get_env_var "$env_file" "APP_PORT")"
    cur_app_bind="$(get_env_var "$env_file" "APP_HOST_BIND")"
    cur_app_url="$(get_env_var "$env_file" "APP_URL")"
    cur_gowa_port="$(get_env_var "$env_file" "GOWA_HOST_PORT")"
    cur_app_port="${cur_app_port:-8080}"
    cur_app_bind="${cur_app_bind:-0.0.0.0}"
    cur_gowa_port="${cur_gowa_port:-3000}"

    printf '\n%s%s — Change Custom Port (%s)%s\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$CFG_INSTANCE_NAME" "$C_RESET"
    printf '  Current HTTP Bind/Port : %s:%s\n' "$cur_app_bind" "$cur_app_port"
    printf '  Current App URL        : %s\n' "${cur_app_url:-not set}"
    printf '  Current GoWA Host Port : 127.0.0.1:%s\n\n' "$cur_gowa_port"

    local new_app_port="${OPT_APP_PORT:-}"
    local new_app_bind="$cur_app_bind"
    local new_gowa_port="${OPT_GOWA_PORT:-}"
    local new_app_url="$cur_app_url"

    if [[ -z "$new_app_port" ]]; then
        while true; do
            prompt_value "New HTTP port for IQ Bill app" "$cur_app_port" new_app_port
            if ! is_valid_port "$new_app_port"; then
                warn "Invalid port '${new_app_port}'. Enter 1-65535."
                continue
            fi
            if [[ "$new_app_port" != "$cur_app_port" ]] && is_port_in_use "$new_app_port"; then
                warn "Port ${new_app_port} is already in use by another process!"
                if ! prompt_yes_no "Force assign port ${new_app_port} anyway?" "n"; then
                    continue
                fi
            fi
            break
        done
    fi

    prompt_value "Host bind address (0.0.0.0 or 127.0.0.1)" "$cur_app_bind" new_app_bind

    if [[ -z "$new_gowa_port" ]]; then
        while true; do
            prompt_value "Go-WhatsApp host loopback port (127.0.0.1)" "$cur_gowa_port" new_gowa_port
            if ! is_valid_port "$new_gowa_port"; then
                warn "Invalid port '${new_gowa_port}'."
                continue
            fi
            if [[ "$new_gowa_port" == "$new_app_port" ]]; then
                warn "Go-WhatsApp port cannot match App HTTP port (${new_app_port})."
                continue
            fi
            if [[ "$new_gowa_port" != "$cur_gowa_port" ]] && is_port_in_use "$new_gowa_port"; then
                warn "Port ${new_gowa_port} is already in use!"
                if ! prompt_yes_no "Force assign port ${new_gowa_port} anyway?" "n"; then
                    continue
                fi
            fi
            break
        done
    fi

    # Suggest updated APP_URL if current URL contained the old port
    local suggested_url="$cur_app_url"
    if [[ "$cur_app_url" == *":${cur_app_port}" ]]; then
        suggested_url="${cur_app_url%":${cur_app_port}"}:${new_app_port}"
    fi
    prompt_value "Application URL (APP_URL)" "${suggested_url:-http://$(detect_server_ip):${new_app_port}}" new_app_url
    new_app_url="${new_app_url%/}"

    cp "$env_file" "${env_file}.bak.${TIMESTAMP}"
    chmod 600 "${env_file}.bak.${TIMESTAMP}"

    set_env_var "$env_file" "APP_PORT" "$new_app_port"
    set_env_var "$env_file" "APP_HOST_BIND" "$new_app_bind"
    set_env_var "$env_file" "APP_URL" "$new_app_url"
    set_env_var "$env_file" "GOWA_HOST_PORT" "$new_gowa_port"
    if [[ "$new_app_url" == https://* ]]; then
        set_env_var "$env_file" "SESSION_SECURE_COOKIE" "true"
    else
        set_env_var "$env_file" "SESSION_SECURE_COOKIE" "false"
    fi
    chmod 600 "$env_file"

    ok "Updated ${env_file} (HTTP=${new_app_bind}:${new_app_port}, GoWA=127.0.0.1:${new_gowa_port})."

    run_logged "Applying new port bindings via Docker Compose" \
        compose_cmd "$target_dir" up -d --force-recreate app gowa

    sleep 3
    if curl -fsS --max-time 8 "http://127.0.0.1:${new_app_port}/up" >/dev/null 2>&1; then
        ok "IQ Bill is now active on ${new_app_bind}:${new_app_port} (HTTP 200 OK at /up)!"
    else
        warn "Containers restarted, please verify port ${new_app_port} with: sudo bash $0 status"
    fi
}

do_service_control() {
    local op="$1"
    init_logging "$op"
    require_root "$op"

    local target_dir
    target_dir="$(resolve_target_dir)"
    [[ -f "${target_dir}/docker-compose.yml" ]] || die "No docker-compose.yml found at ${target_dir}."
    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$target_dir")"

    case "$op" in
        start)
            run_logged "Starting IQ Bill instance '${CFG_INSTANCE_NAME}'" compose_cmd "$target_dir" up -d
            ;;
        stop)
            run_logged "Stopping IQ Bill instance '${CFG_INSTANCE_NAME}'" compose_cmd "$target_dir" stop
            ;;
        restart)
            run_logged "Restarting IQ Bill instance '${CFG_INSTANCE_NAME}'" compose_cmd "$target_dir" restart
            ;;
    esac
    do_status
}

do_update() {
    init_logging "update"
    require_root "update"

    local target_dir
    target_dir="$(resolve_target_dir)"
    [[ -f "${target_dir}/docker-compose.yml" ]] || die "No docker-compose.yml found at ${target_dir}."
    INSTALL_DIR="$target_dir"
    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$target_dir")"
    CFG_APP_PORT="$(get_env_var "${target_dir}/.env" "APP_PORT")"
    CFG_APP_PORT="${CFG_APP_PORT:-8080}"

    printf '\n%s%s — Update & Rebuild (%s)%s\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$CFG_INSTANCE_NAME" "$C_RESET"

    if [[ -d "${target_dir}/.git" ]]; then
        run_logged "Pulling latest source changes (git pull --ff-only)" \
            git -C "$target_dir" pull --ff-only
    else
        warn "${target_dir} is not a git clone; rebuilding directly from local files."
    fi

    run_logged "Pulling latest Go-WhatsApp image" compose_cmd "$target_dir" pull gowa
    run_logged "Rebuilding IQ Bill Rust + React image" compose_cmd "$target_dir" build app
    run_logged "Recreating containers with updated image" compose_cmd "$target_dir" up -d --remove-orphans
    wait_for_stack_health
}

do_logs() {
    local target_dir
    target_dir="$(resolve_target_dir)"
    [[ -f "${target_dir}/docker-compose.yml" ]] || die "No docker-compose.yml found at ${target_dir}."

    local svc="${SERVICE_ARG:-}"
    if [[ -z "$svc" && "$NON_INTERACTIVE" != "true" && -t 0 ]]; then
        printf '\n  Select service log to tail:\n'
        printf '    1) All services\n'
        printf '    2) mysql (MySQL 8.4 database)\n'
        printf '    3) app (HTTP server & migrations)\n'
        printf '    4) queue (background jobs)\n'
        printf '    5) scheduler (cron tasks)\n'
        printf '    6) gowa (Go-WhatsApp)\n'
        local pick=""
        read -r -p "  Choice [1-6, default 1]: " pick
        case "${pick:-1}" in
            1) svc="" ;;
            2) svc="mysql" ;;
            3) svc="app" ;;
            4) svc="queue" ;;
            5) svc="scheduler" ;;
            6) svc="gowa" ;;
            *) svc="" ;;
        esac
    fi

    info "Streaming logs (press Ctrl+C to stop)..."
    if [[ -n "$svc" ]]; then
        (cd "$target_dir" && docker compose logs -f --tail 100 "$svc") || true
    else
        (cd "$target_dir" && docker compose logs -f --tail 100) || true
    fi
}

do_gowa_sync() {
    init_logging "gowa-sync"
    require_root "gowa-sync"

    local target_dir
    target_dir="$(resolve_target_dir)"
    [[ -f "${target_dir}/docker-compose.yml" ]] || die "No docker-compose.yml found at ${target_dir}."
    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$target_dir")"

    run_logged "Syncing Go-WhatsApp settings into database (${CFG_INSTANCE_NAME})" \
        compose_cmd "$target_dir" exec -T app gosu iqbill /usr/local/bin/iqbil-rust gowa:sync-config --force
}

backup_instance_database() {
    local target_dir="$1"
    local prefix="$2"
    local label="${3:-backup}"
    local env_file="${target_dir}/.env"
    local db_conn="mysql"
    if [[ -f "$env_file" ]]; then
        db_conn="$(get_env_var "$env_file" "DB_CONNECTION")"
        db_conn="${db_conn:-mysql}"
    fi

    if [[ "$db_conn" == "sqlite" ]]; then
        local app_container="${prefix}_app"
        local host_backup="/root/${prefix}-${label}-${TIMESTAMP}.sqlite"
        if docker ps --format '{{.Names}}' | grep -qx "$app_container" \
            && docker exec "$app_container" sh -c 'sqlite3 /app/storage/app/database.sqlite ".backup /tmp/iqbill-backup.sqlite"' >> "$LOG_FILE" 2>&1 \
            && docker cp "${app_container}:/tmp/iqbill-backup.sqlite" "$host_backup" >> "$LOG_FILE" 2>&1; then
            docker exec "$app_container" rm -f /tmp/iqbill-backup.sqlite >/dev/null 2>&1 || true
            chmod 600 "$host_backup"
            ok "Hot SQLite database backup saved to: ${host_backup}"
            return 0
        fi
        rm -f "$host_backup"
        warn "Direct SQLite hot backup failed (check ${LOG_FILE})."
        return 1
    fi

    local mysql_container="${prefix}_mysql"
    local host_backup="/root/${prefix}-${label}-${TIMESTAMP}.sql.gz"
    if docker ps --format '{{.Names}}' | grep -qx "$mysql_container"; then
        if docker exec "$mysql_container" sh -c 'mysqldump --single-transaction --routines --triggers --quick -u"$MYSQL_USER" -p"$MYSQL_PASSWORD" "$MYSQL_DATABASE"' 2>> "$LOG_FILE" \
            | gzip -c > "$host_backup"; then
            chmod 600 "$host_backup"
            ok "MySQL database backup saved to: ${host_backup}"
            return 0
        fi
        rm -f "$host_backup"
        warn "MySQL mysqldump backup failed (check ${LOG_FILE})."
        return 1
    fi

    warn "Container ${mysql_container} is not running; skipped direct MySQL dump."
    return 1
}

do_backup() {
    init_logging "backup"
    require_root "backup"

    local target_dir
    target_dir="$(resolve_target_dir)"
    [[ -f "${target_dir}/docker-compose.yml" ]] || die "No docker-compose.yml found at ${target_dir}."
    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$target_dir")"

    printf '\n%s%s — Manual Backup (%s)%s\n\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$CFG_INSTANCE_NAME" "$C_RESET"
    local app_container="${CFG_INSTANCE_NAME}_app"

    if docker ps --format '{{.Names}}' | grep -qx "$app_container"; then
        backup_instance_database "$target_dir" "$CFG_INSTANCE_NAME" "db" || true

        if prompt_yes_no "Also trigger encrypted IQ Bill .iqb auto-backup command (sends to Telegram if configured)?" "y"; then
            run_logged "Running system:auto-backup --force" \
                compose_cmd "$target_dir" exec -T app gosu iqbill /usr/local/bin/iqbil-rust system:auto-backup --force || true
        fi
    else
        die "Container ${app_container} is not running."
    fi
}

do_list() {
    printf '\n%s%s — Deployed Docker Instances on This Server%s\n\n' "$C_BOLD$C_CYAN" "$APP_BRAND" "$C_RESET"

    if ! command -v docker >/dev/null 2>&1; then
        err "Docker Engine is not installed."
        return 1
    fi

    local rows=""
    rows="$(docker ps -a --filter 'label=com.docker.compose.service=app' \
        --format '{{.Label "com.docker.compose.project"}}|{{.Names}}|{{.Status}}|{{.Ports}}|{{.Label "com.docker.compose.project.working_dir"}}' 2>/dev/null || true)"

    if [[ -z "$rows" ]]; then
        info "No IQ Bill (Rust) Docker instances detected on this server."
        printf '\n'
        return 0
    fi

    printf '  %-18s %-22s %-24s %-24s %s\n' "INSTANCE" "APP CONTAINER" "STATUS" "PORTS" "DIRECTORY"
    printf '  %-18s %-22s %-24s %-24s %s\n' "------------------" "----------------------" "------------------------" "------------------------" "-------------------------"

    local proj cname status ports workdir found=0
    while IFS='|' read -r proj cname status ports workdir; do
        [[ -z "$proj" ]] && continue
        if [[ -f "${workdir}/Cargo.toml" || "$cname" == *iqbill* || "$proj" == *iqbill* ]]; then
            printf '  %-18s %-22s %-24s %-24s %s\n' "$proj" "$cname" "$status" "${ports:--}" "${workdir:--}"
            found=1
        fi
    done <<< "$rows"

    if (( found == 0 )); then
        info "No IQ Bill (Rust) Docker instances detected on this server."
    fi
    printf '\n'
}

# ------------------------------------------------------------------------------
# Uninstaller Pipeline
# ------------------------------------------------------------------------------
purge_docker_engine() {
    check_os_and_preflight

    if command -v systemctl >/dev/null 2>&1; then
        run_logged "Stopping docker.service and containerd.service" \
            systemctl stop docker.service docker.socket containerd.service || true
    fi

    if [[ "$PKG_MGR" == "apt" ]]; then
        export DEBIAN_FRONTEND=noninteractive
        run_logged "Purging Docker Engine & official plugins via APT" \
            apt-get purge -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin docker-ce-rootless-extras || true
        run_logged "Autoremoving unused APT packages" apt-get autoremove -y || true
        rm -rf /var/lib/docker /var/lib/containerd /etc/apt/sources.list.d/docker.list /etc/apt/sources.list.d/docker.sources /etc/apt/keyrings/docker.asc
    else
        run_logged "Removing Docker Engine & official plugins via ${PKG_MGR}" \
            "$PKG_MGR" remove -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin docker-ce-rootless-extras || true
        rm -rf /var/lib/docker /var/lib/containerd /etc/yum.repos.d/docker-ce.repo
    fi
    ok "Docker Engine and its data directories have been removed."
}

do_uninstall() {
    init_logging "uninstall"
    require_root "uninstall"

    printf '\n%s%s — Production Linux Uninstaller%s\n' "$C_BOLD$C_RED" "$APP_BRAND" "$C_RESET"

    step_banner 1 5 "Locating Installation & Confirming Uninstall Options"
    if [[ -n "$INSTANCE_NAME" ]]; then
        INSTANCE_NAME="$(sanitize_instance_name "$INSTANCE_NAME")"
    fi

    if [[ -z "$INSTALL_DIR" ]]; then
        local detected_dir
        detected_dir="$(resolve_target_dir)"
        prompt_value "IQ Bill installation directory to uninstall" "$detected_dir" INSTALL_DIR
    fi

    CFG_INSTANCE_NAME="$(resolve_instance_name_from_dir "$INSTALL_DIR")"
    info "Target instance  : ${CFG_INSTANCE_NAME}"
    info "Target directory : ${INSTALL_DIR}"

    if [[ "$AUTO_YES" != "true" ]]; then
        if prompt_yes_no "Delete persistent Docker volumes for '${CFG_INSTANCE_NAME}' (MySQL database, backups, WhatsApp session)?" "n"; then
            PURGE_VOLUMES=true
        fi
        if prompt_yes_no "Remove IQ Bill Docker images for '${CFG_INSTANCE_NAME}'?" "y"; then
            PURGE_IMAGES=true
        fi
        if [[ -d "$INSTALL_DIR" ]] && prompt_yes_no "Delete application directory (${INSTALL_DIR})?" "n"; then
            PURGE_FILES=true
        fi
        if prompt_yes_no "Also uninstall Docker Engine & plugins from this server? (Affects ALL Docker apps!)" "n"; then
            PURGE_DOCKER=true
        fi

        printf '\n%s  Uninstall Plan:%s\n' "$C_BOLD" "$C_RESET"
        printf '    - Target instance                           : %s\n' "$CFG_INSTANCE_NAME"
        printf '    - Stop & remove instance containers/networks: YES\n'
        printf '    - Purge Docker volumes (MySQL & WA session) : %s\n' "$PURGE_VOLUMES"
        printf '    - Remove instance Docker images             : %s\n' "$PURGE_IMAGES"
        printf '    - Delete directory %-24s : %s\n' "(${INSTALL_DIR})" "$PURGE_FILES"
        printf '    - Purge Docker Engine from host             : %s\n\n' "$PURGE_DOCKER"

        local confirm_text=""
        read -r -p "  Type 'UNINSTALL' to proceed (anything else cancels): " confirm_text
        if [[ "$confirm_text" != "UNINSTALL" ]]; then
            warn "Uninstall aborted by user."
            return 0
        fi
    fi

    local app_container="${CFG_INSTANCE_NAME}_app"
    local mysql_container="${CFG_INSTANCE_NAME}_mysql"

    step_banner 2 5 "Pre-Uninstall Database Backup Check"
    if [[ "$PURGE_VOLUMES" == "true" ]] && command -v docker >/dev/null 2>&1 \
        && ( docker ps --format '{{.Names}}' | grep -qx "$mysql_container" || docker ps --format '{{.Names}}' | grep -qx "$app_container" ); then
        if prompt_yes_no "Create a database backup before wiping volumes?" "y"; then
            backup_instance_database "$INSTALL_DIR" "$CFG_INSTANCE_NAME" "pre-uninstall" || true
        fi
    else
        info "Skipping database backup."
    fi

    step_banner 3 5 "Stopping & Removing Instance Containers, Networks & Volumes"
    if command -v docker >/dev/null 2>&1 && [[ -f "${INSTALL_DIR}/docker-compose.yml" ]]; then
        local down_args=(down --remove-orphans)
        [[ "$PURGE_VOLUMES" == "true" ]] && down_args+=(-v)
        [[ "$PURGE_IMAGES" == "true" ]] && down_args+=(--rmi local)

        run_logged "Running docker compose ${down_args[*]} (${CFG_INSTANCE_NAME})" \
            compose_cmd "$INSTALL_DIR" "${down_args[@]}" || true

        if [[ "$PURGE_IMAGES" == "true" ]]; then
            local gowa_img mysql_img
            gowa_img="$(get_env_var "${INSTALL_DIR}/.env" "GOWA_IMAGE")"
            gowa_img="${gowa_img:-$DEFAULT_GOWA_IMAGE}"
            if [[ -z "$(docker ps -a --filter "ancestor=${gowa_img}" -q 2>/dev/null || true)" ]]; then
                run_logged "Removing unused Go-WhatsApp image (${gowa_img})" docker rmi -f "$gowa_img" || true
            else
                info "Keeping Go-WhatsApp image (${gowa_img}) because another instance still uses it."
            fi

            mysql_img="$(get_env_var "${INSTALL_DIR}/.env" "MYSQL_IMAGE")"
            mysql_img="${mysql_img:-$DEFAULT_MYSQL_IMAGE}"
            if [[ -z "$(docker ps -a --filter "ancestor=${mysql_img}" -q 2>/dev/null || true)" ]]; then
                run_logged "Removing unused MySQL image (${mysql_img})" docker rmi -f "$mysql_img" || true
            else
                info "Keeping MySQL image (${mysql_img}) because another instance still uses it."
            fi
        fi
    elif command -v docker >/dev/null 2>&1; then
        info "docker-compose.yml not found in ${INSTALL_DIR}; cleaning up ${CFG_INSTANCE_NAME}_* containers if present."
        local svc c
        for svc in mysql app queue scheduler gowa; do
            c="${CFG_INSTANCE_NAME}_${svc}"
            if docker ps -a --format '{{.Names}}' | grep -qx "$c"; then
                run_logged "Removing container ${c}" docker rm -f "$c" || true
            fi
        done
    else
        info "Docker is not installed; skipping container teardown."
    fi

    step_banner 4 5 "Cleaning Up Application Directory"
    if [[ "$PURGE_FILES" == "true" && -d "$INSTALL_DIR" ]]; then
        local resolved_dir
        resolved_dir="$(cd "$INSTALL_DIR" && pwd -P)"
        if [[ "$resolved_dir" == "/" || "$resolved_dir" == "/root" || "$resolved_dir" == "/home" || "$resolved_dir" == "/opt" ]]; then
            warn "Refusing to delete unsafe directory path: ${resolved_dir}"
        else
            cd /
            run_logged "Removing application directory ${resolved_dir}" rm -rf "$resolved_dir"
        fi
    else
        info "Application files at ${INSTALL_DIR} were kept."
    fi

    step_banner 5 5 "Optional Docker Engine Removal"
    if [[ "$PURGE_DOCKER" == "true" ]]; then
        purge_docker_engine
    else
        info "Docker Engine and plugins were kept intact."
    fi

    printf '\n%s======================================================================%s\n' "$C_GREEN" "$C_RESET"
    printf '%s  IQ BILL UNINSTALL COMPLETED (%s)%s\n' "$C_BOLD$C_GREEN" "$CFG_INSTANCE_NAME" "$C_RESET"
    printf '%s======================================================================%s\n' "$C_GREEN" "$C_RESET"
    printf '  Uninstall Log : %s\n' "$LOG_FILE"
    printf '%s======================================================================%s\n\n' "$C_GREEN" "$C_RESET"
}

# ------------------------------------------------------------------------------
# Usage, CLI Parser & Interactive Menu
# ------------------------------------------------------------------------------
show_help() {
    cat <<EOF
${APP_BRAND} — Production Linux Easy Installer & Operations Manager (v${SCRIPT_VERSION})

Usage:
  sudo bash $0                                  Open interactive menu with live status
  sudo bash $0 install [options]                Install dependencies, Docker & deploy IQ Bill
  sudo bash $0 status [--dir|--instance]        Show Active/Inactive status, ports & container health
  sudo bash $0 port [--port N --gowa-port N]    Change custom HTTP / Go-WhatsApp port
  sudo bash $0 start|stop|restart               Start, stop, or restart containers
  sudo bash $0 update                           Pull latest code, rebuild & migrate
  sudo bash $0 logs [mysql|app|queue|scheduler|gowa]  Stream container logs
  sudo bash $0 gowa-sync                        Force sync Go-WhatsApp config from .env to DB
  sudo bash $0 backup                           Run MySQL/SQLite dump & encrypted .iqb backup
  sudo bash $0 list                             List all IQ Bill Docker instances on this server
  sudo bash $0 uninstall [options]              Stop and uninstall an IQ Bill instance

Options:
  --instance NAME        Unique instance / Compose project name (e.g. iqbill, iqbill_cabang2)
  --dir PATH             Installation directory (default: current repo or /opt/<instance>)
  --repo URL             Git repository URL when installing into a fresh directory
  --port PORT            Custom host HTTP port for IQ Bill web app (default: 8080)
  --gowa-port PORT       Custom host loopback port for Go-WhatsApp (default: 3000)
  --non-interactive      Use defaults and auto-generated secrets without prompting
  --yes, -y              Skip interactive confirmation prompts
  --purge-volumes        [uninstall] Remove Docker volumes (MySQL DB & WhatsApp session)
  --purge-images         [uninstall] Remove Docker images for this instance
  --purge-files          [uninstall] Delete this instance's installation directory
  --purge-docker         [uninstall] Completely uninstall Docker Engine & plugins
  -h, --help             Show this help message

Examples:
  sudo bash $0 install --port 8080 --gowa-port 3000
  sudo bash $0 install --instance iqbill_cabang2 --dir /opt/iqbill_cabang2 --port 8081 --gowa-port 3001
  sudo bash $0 port --port 9000
  sudo bash $0 status
EOF
}

parse_args() {
    if (( $# > 0 )); then
        case "$1" in
            install|uninstall|status|list|port|start|stop|restart|update|logs|gowa-sync|backup)
                ACTION="$1"
                shift
                if [[ "$ACTION" == "logs" && $# -gt 0 && "$1" != --* && "$1" != -* ]]; then
                    SERVICE_ARG="$1"
                    shift
                fi
                ;;
            -h|--help)
                show_help
                exit 0
                ;;
        esac
    fi

    while (( $# > 0 )); do
        case "$1" in
            --instance)
                [[ $# -ge 2 ]] || die "Option --instance requires a name argument."
                INSTANCE_NAME="$2"
                shift 2
                ;;
            --dir)
                [[ $# -ge 2 ]] || die "Option --dir requires a path argument."
                INSTALL_DIR="$2"
                shift 2
                ;;
            --repo)
                [[ $# -ge 2 ]] || die "Option --repo requires a URL argument."
                REPO_URL="$2"
                shift 2
                ;;
            --port)
                [[ $# -ge 2 ]] || die "Option --port requires a port number."
                is_valid_port "$2" || die "Invalid --port value: $2"
                OPT_APP_PORT="$2"
                shift 2
                ;;
            --gowa-port)
                [[ $# -ge 2 ]] || die "Option --gowa-port requires a port number."
                is_valid_port "$2" || die "Invalid --gowa-port value: $2"
                OPT_GOWA_PORT="$2"
                shift 2
                ;;
            --non-interactive)
                NON_INTERACTIVE=true
                AUTO_YES=true
                shift
                ;;
            --yes|-y)
                AUTO_YES=true
                shift
                ;;
            --purge-volumes)
                PURGE_VOLUMES=true
                shift
                ;;
            --purge-images)
                PURGE_IMAGES=true
                shift
                ;;
            --purge-files)
                PURGE_FILES=true
                shift
                ;;
            --purge-docker)
                PURGE_DOCKER=true
                shift
                ;;
            -h|--help)
                show_help
                exit 0
                ;;
            *)
                die "Unknown argument: $1 (run with --help for usage)"
                ;;
        esac
    done
}

pause_menu() {
    if [[ -t 0 ]]; then
        printf '\n'
        read -r -p "  Press [Enter] to return to menu..." _
    fi
}

interactive_menu() {
    while true; do
        printf '\n%s======================================================================%s\n' "$C_CYAN" "$C_RESET"
        printf '%s  IQ Bill (Laravel for Rust) — Easy Installer & Operations Manager%s\n' "$C_BOLD$C_CYAN" "$C_RESET"
        printf '%s  Billing RT/RW Net & Management PPPoE MikroTik | v%s%s\n' "$C_DIM" "$SCRIPT_VERSION" "$C_RESET"
        printf '%s======================================================================%s\n' "$C_CYAN" "$C_RESET"

        print_live_status_panel

        printf '  %s1)%s Install / Deploy IQ Bill (Auto OS -> Dependencies -> Docker -> Build)\n' "$C_BOLD" "$C_RESET"
        printf '  %s2)%s Check Detailed Status, Ports & Container Health\n' "$C_BOLD" "$C_RESET"
        printf '  %s3)%s Change Custom Port (HTTP Web Port / Go-WhatsApp Port)\n' "$C_BOLD" "$C_RESET"
        printf '  %s4)%s Start Application Stack\n' "$C_BOLD" "$C_RESET"
        printf '  %s5)%s Stop Application Stack\n' "$C_BOLD" "$C_RESET"
        printf '  %s6)%s Restart Application Stack\n' "$C_BOLD" "$C_RESET"
        printf '  %s7)%s Update & Rebuild Application (git pull + rebuild + migrate)\n' "$C_BOLD" "$C_RESET"
        printf '  %s8)%s View Live Container Logs\n' "$C_BOLD" "$C_RESET"
        printf '  %s9)%s Sync Go-WhatsApp Config / Run Manual Backup\n' "$C_BOLD" "$C_RESET"
        printf '  %s10)%s List All IQ Bill Instances on This Server\n' "$C_BOLD" "$C_RESET"
        printf '  %s11)%s Uninstall IQ Bill Instance (Safe / Complete Cleanup)\n' "$C_RED$C_BOLD" "$C_RESET"
        printf '  %s0)%s Exit\n\n' "$C_DIM" "$C_RESET"

        local choice=""
        read -r -p "  Select an option [0-11]: " choice
        case "$choice" in
            1)  do_install; pause_menu ;;
            2)  do_status; pause_menu ;;
            3)  do_change_port; pause_menu ;;
            4)  do_service_control "start"; pause_menu ;;
            5)  do_service_control "stop"; pause_menu ;;
            6)  do_service_control "restart"; pause_menu ;;
            7)  do_update; pause_menu ;;
            8)  do_logs; pause_menu ;;
            9)
                printf '\n  Maintenance Actions:\n'
                printf '    1) Force Sync Go-WhatsApp Config (.env -> DB)\n'
                printf '    2) Run Hot SQLite & Encrypted .iqb Backup\n'
                local sub=""
                read -r -p "  Select [1-2]: " sub
                case "$sub" in
                    1) do_gowa_sync ;;
                    2) do_backup ;;
                    *) warn "Cancelled." ;;
                esac
                pause_menu
                ;;
            10) do_list; pause_menu ;;
            11) do_uninstall; pause_menu ;;
            0)  info "Goodbye."; exit 0 ;;
            *)  warn "Invalid menu selection: ${choice}" ;;
        esac
    done
}

main() {
    parse_args "$@"

    case "$ACTION" in
        install)   do_install ;;
        uninstall) do_uninstall ;;
        status)    do_status ;;
        port)      do_change_port ;;
        start)     do_service_control "start" ;;
        stop)      do_service_control "stop" ;;
        restart)   do_service_control "restart" ;;
        update)    do_update ;;
        logs)      do_logs ;;
        gowa-sync) do_gowa_sync ;;
        backup)    do_backup ;;
        list)      do_list ;;
        "")        interactive_menu ;;
    esac
}

main "$@"
