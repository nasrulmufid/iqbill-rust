import { router } from '@inertiajs/react';
import { useEffect, useMemo, useState } from 'react';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type HeartbeatInfo = {
    status: string;
    last_seen_at: string | null;
    age_seconds: number | null;
};

type HostMetrics = {
    os: string;
    arch: string;
    cpu_cores: number;
    app_version: string;
    storage_bytes: number;
};

type ServiceCheck = {
    name: string;
    status: string;
    detail: string;
};

type AuditLogRow = {
    id: number;
    action: string;
    auditable_type: string;
    auditable_id: number;
    ip_address: string | null;
    created_at: string | null;
};

type Snapshot = {
    status: string;
    checked_at: string;
    database_ok: boolean;
    cache_ok?: boolean;
    host?: HostMetrics;
    services?: ServiceCheck[];
    scheduler: HeartbeatInfo;
    queue_worker: HeartbeatInfo;
    queue_pending_jobs: number;
    queue_failed_jobs: number;
    routers_total: number;
    routers_reachable: number;
    pending_mikrotik_syncs: number;
    active_subscriptions: number;
    isolated_subscriptions: number;
    unpaid_invoices: number;
    overdue_invoices: number;
    open_tickets: number;
    failed_webhooks_24h: number;
    system_backups_count: number;
    recent_audits: AuditLogRow[];
};

type Props = {
    snapshot: Snapshot;
};

function formatMb(bytes: number): string {
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

const AUDIT_SORT_ACCESSORS = {
    action: (a: AuditLogRow) => a.action,
    resource: (a: AuditLogRow) => `${a.auditable_type} #${a.auditable_id}`,
    created_at: (a: AuditLogRow) => a.created_at,
};

export default function MonitoringIndex({ snapshot: initial }: Props) {
    const [snapshot, setSnapshot] = useState<Snapshot>(initial);
    const [refreshing, setRefreshing] = useState(false);
    const [auditSearch, setAuditSearch] = useState('');

    const filteredAudits = useMemo(() => {
        const q = auditSearch.trim().toLowerCase();
        if (!q) return snapshot.recent_audits;
        return snapshot.recent_audits.filter(
            (a) =>
                a.action.toLowerCase().includes(q) ||
                a.auditable_type.toLowerCase().includes(q) ||
                String(a.auditable_id).includes(q),
        );
    }, [snapshot.recent_audits, auditSearch]);

    const {
        sortedItems: sortedAudits,
        sortKey: auditSortKey,
        sortDir: auditSortDir,
        toggleSort: toggleAuditSort,
    } = useClientSort(filteredAudits, AUDIT_SORT_ACCESSORS);

    const refreshMetrics = () => {
        setRefreshing(true);
        void fetch('/api/admin/metrics', { headers: { Accept: 'application/json' } })
            .then((res) => (res.ok ? res.json() : null))
            .then((data: Snapshot | null) => {
                if (data) setSnapshot(data);
            })
            .finally(() => setRefreshing(false));
    };

    useEffect(() => {
        const timer = setInterval(refreshMetrics, 15000);
        return () => clearInterval(timer);
    }, []);

    return (
        <AppLayout
            title="System Health & Monitoring"
            subtitle="Runtime host posture, external service connectivity, queue workers, and scheduler heartbeats"
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <a
                        href="/api/health"
                        target="_blank"
                        rel="noreferrer"
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-2 text-xs font-mono font-semibold text-slate-700"
                    >
                        GET /api/health →
                    </a>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/monitoring/ping-worker')}
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-3 py-2 text-xs font-semibold text-white cursor-pointer"
                    >
                        Ping Worker
                    </button>
                    <button
                        type="button"
                        onClick={refreshMetrics}
                        disabled={refreshing}
                        className="rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-60 px-3 py-2 text-xs font-semibold text-white cursor-pointer"
                    >
                        {refreshing ? 'Refreshing...' : 'Refresh'}
                    </button>
                </div>
            }
        >
            {/* Host Runtime & Heartbeat Cards */}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <div className="flex items-center justify-between">
                        <p className="text-xs font-medium text-slate-500">Runtime &amp; Storage</p>
                        <StatusBadge status={snapshot.status} />
                    </div>
                    <p className="text-sm font-bold text-slate-900 uppercase">
                        {snapshot.host ? `${snapshot.host.os} / ${snapshot.host.arch}` : 'Rust Server'}
                    </p>
                    <p className="text-xs text-slate-500">
                        {snapshot.host
                            ? `${snapshot.host.cpu_cores} CPU Cores · Storage ${formatMb(snapshot.host.storage_bytes)}`
                            : `Checked ${snapshot.checked_at}`}
                    </p>
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <div className="flex items-center justify-between">
                        <p className="text-xs font-medium text-slate-500">Scheduler Heartbeat</p>
                        <StatusBadge status={snapshot.scheduler.status} />
                    </div>
                    <p className="text-sm font-bold text-slate-900">
                        {snapshot.scheduler.age_seconds !== null
                            ? `${snapshot.scheduler.age_seconds}s ago`
                            : 'No heartbeat recorded'}
                    </p>
                    {snapshot.scheduler.status !== 'healthy' && (
                        <code className="block rounded-lg bg-slate-900 px-2.5 py-1.5 font-mono text-[10px] text-emerald-300">
                            laravel schedule:work
                        </code>
                    )}
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <div className="flex items-center justify-between">
                        <p className="text-xs font-medium text-slate-500">Queue Worker</p>
                        <StatusBadge status={snapshot.queue_worker.status} />
                    </div>
                    <p className="text-sm font-bold text-slate-900">
                        Pending: {snapshot.queue_pending_jobs} · Failed: {snapshot.queue_failed_jobs}
                    </p>
                    {snapshot.queue_failed_jobs > 0 ? (
                        <button
                            type="button"
                            onClick={() => router.post('/admin/monitoring/flush-failed-jobs')}
                            className="text-xs font-semibold text-rose-600 hover:underline cursor-pointer"
                        >
                            Clear Failed Jobs
                        </button>
                    ) : (
                        snapshot.queue_worker.status !== 'healthy' && (
                            <code className="block rounded-lg bg-slate-900 px-2.5 py-1.5 font-mono text-[10px] text-emerald-300">
                                laravel queue:work
                            </code>
                        )
                    )}
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <p className="text-xs font-medium text-slate-500">MikroTik Fleet</p>
                    <p className="text-lg font-bold text-slate-900">
                        {snapshot.routers_reachable} / {snapshot.routers_total} Online
                    </p>
                    <p className="text-xs text-slate-500">
                        Pending Syncs:{' '}
                        <span className="font-semibold text-indigo-700">{snapshot.pending_mikrotik_syncs}</span>
                    </p>
                </div>
            </div>

            {/* Integrated Service Connectivity Grid */}
            {snapshot.services && snapshot.services.length > 0 && (
                <div className="space-y-3">
                    <h2 className="text-sm font-bold text-slate-900">Integrated Service Connectivity</h2>
                    <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                        {snapshot.services.map((svc) => (
                            <div
                                key={svc.name}
                                className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm flex items-start justify-between gap-3"
                            >
                                <div className="min-w-0">
                                    <p className="text-xs font-bold text-slate-900">{svc.name}</p>
                                    <p className="mt-1 text-xs text-slate-500 truncate">{svc.detail}</p>
                                </div>
                                <StatusBadge status={svc.status} />
                            </div>
                        ))}
                    </div>
                </div>
            )}

            {/* Operational Counters */}
            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-4">
                {[
                    { label: 'Active Subs', value: snapshot.active_subscriptions, tone: 'text-emerald-700' },
                    { label: 'Isolated Subs', value: snapshot.isolated_subscriptions, tone: 'text-rose-700' },
                    { label: 'Unpaid Invoices', value: snapshot.unpaid_invoices, tone: 'text-amber-700' },
                    { label: 'Overdue Invoices', value: snapshot.overdue_invoices, tone: 'text-rose-700' },
                    { label: 'Open Tickets', value: snapshot.open_tickets, tone: 'text-indigo-700' },
                    { label: 'Failed Webhooks (24h)', value: snapshot.failed_webhooks_24h, tone: 'text-slate-800' },
                ].map((m) => (
                    <div key={m.label} className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                        <p className="text-xs text-slate-500">{m.label}</p>
                        <p className={`mt-1 text-2xl font-bold font-mono ${m.tone}`}>{m.value}</p>
                    </div>
                ))}
            </div>

            {/* Recent Audit Activity */}
            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                <div className="border-b border-slate-100 px-5 py-3.5 flex flex-wrap items-center justify-between gap-2">
                    <h2 className="text-sm font-bold text-slate-900">Recent Audit Activity</h2>
                    <div className="flex flex-wrap items-center gap-3">
                        <input
                            type="search"
                            value={auditSearch}
                            onChange={(e) => setAuditSearch(e.target.value)}
                            placeholder="Filter action or resource..."
                            className="rounded-xl border border-slate-300 bg-white px-3 py-1 text-xs text-slate-900"
                        />
                        <span className="text-xs text-slate-500">
                            System Backups Stored: {snapshot.system_backups_count}
                        </span>
                    </div>
                </div>
                <table className="min-w-full divide-y divide-slate-100 text-xs">
                    <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                        <tr>
                            <SortableTh
                                label="Action"
                                sortKey="action"
                                activeKey={auditSortKey}
                                direction={auditSortDir}
                                onSort={toggleAuditSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Resource"
                                sortKey="resource"
                                activeKey={auditSortKey}
                                direction={auditSortDir}
                                onSort={toggleAuditSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Timestamp"
                                sortKey="created_at"
                                activeKey={auditSortKey}
                                direction={auditSortDir}
                                onSort={toggleAuditSort}
                                className="px-4 py-3"
                            />
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                        {sortedAudits.map((a) => (
                            <tr key={a.id} className="hover:bg-slate-50/70">
                                <td className="px-4 py-2.5 font-mono text-indigo-700 font-medium">{a.action}</td>
                                <td className="px-4 py-2.5 text-slate-600">
                                    {a.auditable_type} #{a.auditable_id}
                                </td>
                                <td className="px-4 py-2.5 font-mono text-slate-500">{a.created_at ?? '-'}</td>
                            </tr>
                        ))}
                        {sortedAudits.length === 0 && (
                            <tr>
                                <td colSpan={3} className="px-4 py-6 text-center text-slate-500">
                                    {snapshot.recent_audits.length === 0
                                        ? 'No audit logs recorded yet.'
                                        : 'No audit entries match your filter.'}
                                </td>
                            </tr>
                        )}
                    </tbody>
                </table>
            </div>
        </AppLayout>
    );
}
