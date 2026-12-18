import { router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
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
    status: string;
};

export default function WebhooksIndex({ logs, pagination, status: initialStatus }: Props) {
    const [status, setStatus] = useState(initialStatus);

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        router.get('/admin/webhooks', { status }, { preserveState: true, replace: true });
    };

    return (
        <AppLayout
            title="Payment Webhook Logs"
            subtitle="Audit log of incoming Sumopod Svix HMAC and token-verified webhook events"
        >
            <form onSubmit={handleFilter} className="flex items-center gap-2">
                <select
                    value={status}
                    onChange={(e) => setStatus(e.target.value)}
                    className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm"
                >
                    <option value="">All Statuses</option>
                    <option value="processed">Processed</option>
                    <option value="duplicate_ignored">Duplicate Ignored</option>
                    <option value="rejected_invalid_auth">Rejected Invalid Auth</option>
                    <option value="failed">Failed</option>
                </select>
                <button
                    type="submit"
                    className="rounded-xl bg-slate-900 hover:bg-slate-800 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                >
                    Filter
                </button>
            </form>

            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                <table className="min-w-full divide-y divide-slate-200 text-sm">
                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                        <tr>
                            <th className="px-4 py-3">Time</th>
                            <th className="px-4 py-3">Event / Ref</th>
                            <th className="px-4 py-3">Auth</th>
                            <th className="px-4 py-3">HTTP</th>
                            <th className="px-4 py-3">Status</th>
                            <th className="px-4 py-3">Error / Note</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                        {logs.map((l) => (
                            <tr key={l.id}>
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

            <Pagination meta={pagination} baseUrl="/admin/webhooks" params={{ status }} />
        </AppLayout>
    );
}
