import { Link, router } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import AppLayout from '../../../layouts/AppLayout';

type UsageRow = {
    subscription_id: number;
    service_username: string;
    customer_name: string;
    router_name: string;
    address: string | null;
    rx_bytes: number;
    tx_bytes: number;
    total_bytes: number;
    uptime_seconds: number;
    recorded_date: string;
    last_recorded_at: string;
};

type Props = {
    logs: UsageRow[];
    selected_date: string;
    usage_tracking_enabled: boolean;
};

function formatBytes(bytes: number): string {
    if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
    if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    return `${bytes} B`;
}

function formatUptime(sec: number): string {
    if (sec <= 0) return '-';
    const d = Math.floor(sec / 86400);
    const h = Math.floor((sec % 86400) / 3600);
    const m = Math.floor((sec % 3600) / 60);
    return d > 0 ? `${d}d ${h}h ${m}m` : `${h}h ${m}m`;
}

const USAGE_SORT_ACCESSORS = {
    subscriber: (r: UsageRow) => r.customer_name,
    router: (r: UsageRow) => r.router_name,
    rx_bytes: (r: UsageRow) => r.rx_bytes,
    tx_bytes: (r: UsageRow) => r.tx_bytes,
    total_bytes: (r: UsageRow) => r.total_bytes,
    uptime_seconds: (r: UsageRow) => r.uptime_seconds,
};

export default function MikrotikUsage({ logs, selected_date, usage_tracking_enabled }: Props) {
    const [date, setDate] = useState(selected_date);
    const [search, setSearch] = useState('');
    const [routerFilter, setRouterFilter] = useState('');

    const routerNames = useMemo(() => Array.from(new Set(logs.map((r) => r.router_name))).sort(), [logs]);

    const filteredLogs = useMemo(() => {
        const q = search.trim().toLowerCase();
        return logs.filter((row) => {
            if (routerFilter && row.router_name !== routerFilter) return false;
            if (!q) return true;
            return (
                row.customer_name.toLowerCase().includes(q) ||
                row.service_username.toLowerCase().includes(q) ||
                row.router_name.toLowerCase().includes(q) ||
                (row.address ?? '').toLowerCase().includes(q)
            );
        });
    }, [logs, search, routerFilter]);

    const { sortedItems: sortedLogs, sortKey, sortDir, toggleSort } = useClientSort(filteredLogs, USAGE_SORT_ACCESSORS);

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        router.get('/admin/mikrotik/usage', { date }, { preserveState: true });
    };

    return (
        <AppLayout
            title="PPPoE Bandwidth Usage"
            subtitle="Periodic recording of active PPPoE session Rx/Tx byte counters every 5 minutes."
            actions={
                <button
                    type="button"
                    onClick={() => router.post('/admin/mikrotik/usage/sync')}
                    className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                >
                    Sync Now
                </button>
            }
        >
            {!usage_tracking_enabled && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-amber-200 bg-amber-50 px-5 py-3.5 text-xs text-amber-900">
                    <span>
                        Automated PPPoE usage tracking is currently disabled in System Settings. You can still trigger a
                        manual sync above.
                    </span>
                    <Link href="/admin/settings/payment" className="font-semibold text-indigo-700 hover:underline">
                        Open System Settings →
                    </Link>
                </div>
            )}

            <form
                onSubmit={handleFilter}
                className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm"
            >
                <input
                    type="date"
                    value={date}
                    onChange={(e) => setDate(e.target.value)}
                    className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                />
                <button
                    type="submit"
                    className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                >
                    Show Date
                </button>
                <input
                    type="search"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Filter subscriber, PPPoE username, IP..."
                    className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                />
                {routerNames.length > 0 && (
                    <select
                        value={routerFilter}
                        onChange={(e) => setRouterFilter(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Routers</option>
                        {routerNames.map((name) => (
                            <option key={name} value={name}>
                                {name}
                            </option>
                        ))}
                    </select>
                )}
                {(search || routerFilter) && (
                    <button
                        type="button"
                        onClick={() => {
                            setSearch('');
                            setRouterFilter('');
                        }}
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                    >
                        Reset
                    </button>
                )}
            </form>

            {sortedLogs.length === 0 ? (
                <EmptyState
                    title={logs.length === 0 ? 'No Usage Logs for Selected Date' : 'No Matching Usage Logs'}
                    description={
                        logs.length === 0
                            ? `No PPPoE traffic records found for ${selected_date}. Click "Sync Now" to poll active sessions.`
                            : 'Adjust your search keyword or router filter to view bandwidth records.'
                    }
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-100 text-xs">
                        <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                            <tr>
                                <SortableTh
                                    label="Subscriber & PPPoE"
                                    sortKey="subscriber"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Router / IP"
                                    sortKey="router"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Download (RX)"
                                    sortKey="rx_bytes"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Upload (TX)"
                                    sortKey="tx_bytes"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Total Traffic"
                                    sortKey="total_bytes"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Max Uptime"
                                    sortKey="uptime_seconds"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-4 py-3"
                                />
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedLogs.map((row) => (
                                <tr key={`${row.subscription_id}-${row.router_name}`} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-3">
                                        <p className="font-semibold text-slate-900">{row.customer_name}</p>
                                        <p className="font-mono text-slate-500">{row.service_username}</p>
                                    </td>
                                    <td className="px-4 py-3">
                                        <p className="text-slate-700">{row.router_name}</p>
                                        <p className="font-mono text-slate-400">{row.address ?? '-'}</p>
                                    </td>
                                    <td className="px-4 py-3 font-mono text-emerald-700">
                                        ↓ {formatBytes(row.rx_bytes)}
                                    </td>
                                    <td className="px-4 py-3 font-mono text-sky-700">↑ {formatBytes(row.tx_bytes)}</td>
                                    <td className="px-4 py-3 font-mono font-bold text-slate-900">
                                        {formatBytes(row.total_bytes)}
                                    </td>
                                    <td className="px-4 py-3 font-mono text-slate-600">
                                        {formatUptime(row.uptime_seconds)}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}
        </AppLayout>
    );
}
