import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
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

export default function MikrotikUsage({ logs, selected_date, usage_tracking_enabled }: Props) {
    const [date, setDate] = useState(selected_date);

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
                className="flex flex-wrap items-center gap-3 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm"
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
            </form>

            {logs.length === 0 ? (
                <EmptyState
                    title="No Usage Logs for Selected Date"
                    description={`No PPPoE traffic records found for ${selected_date}. Click "Sync Usage Now" to poll active sessions.`}
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-100 text-xs">
                        <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                            <tr>
                                <th className="px-4 py-3">Subscriber &amp; PPPoE</th>
                                <th className="px-4 py-3">Router / IP</th>
                                <th className="px-4 py-3">Download (RX)</th>
                                <th className="px-4 py-3">Upload (TX)</th>
                                <th className="px-4 py-3">Total Traffic</th>
                                <th className="px-4 py-3">Max Uptime</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {logs.map((row) => (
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
