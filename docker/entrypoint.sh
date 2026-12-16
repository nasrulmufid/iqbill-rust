#!/bin/sh
set -eu

cd /app

ROLE="${CONTAINER_ROLE:-app}"

# Ensure runtime writable directories exist with proper non-root ownership
mkdir -p \
    /app/storage/app \
    /app/storage/app/backups \
    /app/storage/logs

chown -R iqbill:iqbill /app/storage

# Remove Vite dev hot file if accidentally copied into the container
rm -f /app/public/hot

if [ "${APP_ENV:-production}" = "production" ] && [ -z "${APP_KEY:-}" ]; then
    echo "[entrypoint] ERROR: APP_KEY must be set in .env when running in production." >&2
    exit 1
fi

db_conn="${DB_CONNECTION:-mysql}"

run_migrations_with_retry() {
    max_attempts=30
    attempt=1

    while [ "$attempt" -le "$max_attempts" ]; do
        if gosu iqbill /usr/local/bin/iqbil-rust migrate --force; then
            return 0
        fi
        if [ "$db_conn" = "sqlite" ]; then
            return 1
        fi
        echo "[entrypoint] Database not ready for migrations yet (${db_conn}); retrying... (${attempt}/${max_attempts})" >&2
        attempt=$((attempt + 1))
        sleep 2
    done

    echo "[entrypoint] ERROR: Timed out running database migrations (${db_conn})." >&2
    return 1
}

if [ "$ROLE" = "app" ]; then
    if [ "${AUTO_MIGRATE:-true}" = "true" ]; then
        echo "[entrypoint] Running database migrations (${db_conn})..."
        run_migrations_with_retry
    fi

    if [ "${AUTO_SEED:-true}" = "true" ]; then
        user_count="$(gosu iqbill /usr/local/bin/iqbil-rust system:db-ready 2>/dev/null | tr -dc '0-9' || true)"
        if [ "$user_count" = "0" ]; then
            echo "[entrypoint] Database has no users; running initial database seeder..."
            gosu iqbill /usr/local/bin/iqbil-rust db:seed --force
        fi
    fi

    if [ "${GOWA_AUTO_SYNC:-true}" = "true" ] && [ -n "${GOWA_API_URL:-}" ]; then
        echo "[entrypoint] Syncing Go-WhatsApp (GOWA) configuration..."
        if [ "${GOWA_FORCE_SYNC:-false}" = "true" ]; then
            gosu iqbill /usr/local/bin/iqbil-rust gowa:sync-config --force || true
        else
            gosu iqbill /usr/local/bin/iqbil-rust gowa:sync-config || true
        fi
    fi

    chown -R iqbill:iqbill /app/storage
    echo "[entrypoint] Starting IQ Bill HTTP server on ${SERVER_HOST:-0.0.0.0}:${SERVER_PORT:-8000}..."
    exec gosu iqbill /usr/local/bin/iqbil-rust
fi

# Worker & scheduler wait until the app container completes initial migrations
wait_for_migrations() {
    max_attempts=45
    attempt=1

    while [ "$attempt" -le "$max_attempts" ]; do
        if gosu iqbill /usr/local/bin/iqbil-rust system:db-ready >/dev/null 2>&1; then
            return 0
        fi
        echo "[entrypoint] Waiting for database migrations before starting ${ROLE}... (${attempt}/${max_attempts})"
        attempt=$((attempt + 1))
        sleep 2
    done

    echo "[entrypoint] ERROR: Timed out waiting for database migrations." >&2
    exit 1
}

wait_for_migrations
chown -R iqbill:iqbill /app/storage

if [ "$ROLE" = "queue" ]; then
    echo "[entrypoint] Starting IQ Bill queue worker (queues=${QUEUE_WORK_QUEUES:-default}, concurrency=${QUEUE_CONCURRENCY:-4})..."
    exec gosu iqbill /usr/local/bin/iqbil-rust queue:work \
        --queue="${QUEUE_WORK_QUEUES:-default}" \
        --concurrency="${QUEUE_CONCURRENCY:-4}" \
        --sleep="${QUEUE_SLEEP:-3}" \
        --max-time="${QUEUE_MAX_TIME:-3600}"
elif [ "$ROLE" = "scheduler" ]; then
    echo "[entrypoint] Starting IQ Bill task scheduler..."
    exec gosu iqbill /usr/local/bin/iqbil-rust schedule:work
else
    echo "[entrypoint] Running custom command: $*"
    exec gosu iqbill "$@"
fi
