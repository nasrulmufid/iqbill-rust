import { router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type WebhookLogRow = {
    id: number;
    svix_id: string | null;
    external_reference: string | null;
    payment_code: string | null;
    event_type: string;
    verification_method: string;
    signature_valid: boolean;
    http_status_returned: number;
    processing_status: string;
    error_message: string | null;
    created_at: string | null;
};

type Props = {
    logs: WebhookLogRow[];
    pagination: PaginationMeta;
    search: string;
    status: string;
    sort: string;
    dir: string;
};

export default function WebhooksIndex({
    logs,
    pagination,
    search: initialSearch,
    status: initialStatus,
    sort: activeSort,
    dir: activeDir,
}: Props) {
    const [search, setSearch] = useState(initialSearch);
    const [status, setStatus] = useState(initialStatus);

    const visit = (next: { search?: string; status?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.search) params.search = next.search;
        if (next.status) params.status = next.status;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/admin/webhooks', params, { preserveState: true, replace: true });
    };

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        visit({ search, status, sort: activeSort, dir: activeDir });
    };

    const handleReset = () => {
        setSearch('');
        setStatus('');
        router.get('/admin/webhooks', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({ search: initialSearch, status: initialStatus, sort: key, dir: nextDir });
    };

    return (
        <AppLayout
            title="Payment Webhook Logs"
            subtitle="Audit log of incoming Sumopod Svix HMAC and token-verified webhook events"
        >
            <form
                onSubmit={handleFilter}
                className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm"
            >
                <input
                    type="search"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Search event, payment code, ref, Svix ID, or error..."
                    className="flex-1 min-w-[220px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                />
                <select
                    value={status}
                    onChange={(e) => setStatus(e.target.value)}
                    className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                >
                    <option value="">All Statuses</option>
                    <option value="processed">Processed</option>
                    <option value="duplicate_ignored">Duplicate Ignored</option>
                    <option value="rejected_invalid_auth">Rejected Invalid Auth</option>
                    <option value="failed">Failed</option>
                </select>
                <button
                    type="submit"
                    className="rounded-xl bg-slate-900 hover:bg-slate-800 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                >
                    Filter
                </button>
                {(initialSearch || initialStatus) && (
                    <button
                        type="button"
                        onClick={handleReset}
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3.5 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                    >
                        Reset
                    </button>
                )}
            </form>

            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                <table className="min-w-full divide-y divide-slate-200 text-sm">
                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                        <tr>
                            <SortableTh
                                label="Time"
                                sortKey="created_at"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Event / Ref"
                                sortKey="event_type"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Auth"
                                sortKey="verification_method"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="HTTP"
                                sortKey="http_status"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Status"
                                sortKey="processing_status"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Error / Note"
                                sortKey="error_message"
                                activeKey={activeSort}
                                direction={activeDir}
                                onSort={handleSort}
                                className="px-4 py-3"
                            />
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                        {logs.map((l) => (
                            <tr key={l.id} className="hover:bg-slate-50/70">
                                <td className="px-4 py-3 font-mono text-[11px] text-slate-500 whitespace-nowrap">
                                    {l.created_at ?? '—'}
                                </td>
                                <td className="px-4 py-3">
                                    <p className="font-mono text-xs font-semibold text-slate-900">{l.event_type}</p>
                                    <p className="font-mono text-[11px] text-slate-500">
                                        {l.payment_code ?? l.external_reference ?? l.svix_id ?? '—'}
                                    </p>
                                </td>
                                <td className="px-4 py-3 text-xs">
                                    <span className="font-mono">{l.verification_method}</span>{' '}
                                    {l.signature_valid ? '✓' : '✗'}
                                </td>
                                <td className="px-4 py-3 font-mono text-xs">{l.http_status_returned}</td>
                                <td className="px-4 py-3">
                                    <StatusBadge status={l.processing_status} />
                                </td>
                                <td className="px-4 py-3 text-xs text-slate-500">{l.error_message ?? '—'}</td>
                            </tr>
                        ))}
                        {logs.length === 0 && (
                            <tr>
                                <td colSpan={6} className="px-4 py-8 text-center text-sm text-slate-500">
                                    No webhook events recorded yet.
                                </td>
                            </tr>
                        )}
                    </tbody>
                </table>
            </div>

            <Pagination
                meta={pagination}
                baseUrl="/admin/webhooks"
                params={{ search: initialSearch, status: initialStatus, sort: activeSort, dir: activeDir }}
            />
        </AppLayout>
    );
}
