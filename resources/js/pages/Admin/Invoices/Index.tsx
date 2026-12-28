import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout, { notifyCopy } from '../../../layouts/AppLayout';

type InvoiceRow = {
    id: number;
    invoice_number: string;
    customer_id: number;
    customer_code: string;
    customer_name: string;
    package_name: string;
    billing_period_start: string;
    billing_period_end: string;
    total_amount: string;
    status: string;
    latest_payment_status: string | null;
    payment_attempt_count: number;
    due_date: string;
    paid_at: string | null;
    smart_payment_url: string;
};

type Props = {
    invoices: InvoiceRow[];
    pagination: PaginationMeta;
    status: string;
    search: string;
    sort: string;
    dir: string;
};

function formatRupiah(v: string | number): string {
    const n = typeof v === 'number' ? v : Number.parseFloat(v || '0');
    return `Rp ${new Intl.NumberFormat('id-ID').format(Number.isFinite(n) ? n : 0)}`;
}

export default function InvoicesIndex({
    invoices,
    pagination,
    status: initialStatus,
    search: initialSearch,
    sort: activeSort,
    dir: activeDir,
}: Props) {
    const [status, setStatus] = useState(initialStatus);
    const [search, setSearch] = useState(initialSearch);

    const visit = (next: { status?: string; search?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.status) params.status = next.status;
        if (next.search) params.search = next.search;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/admin/invoices', params, { preserveState: true, replace: true });
    };

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        visit({ status, search, sort: activeSort, dir: activeDir });
    };

    const handleReset = () => {
        setStatus('');
        setSearch('');
        router.get('/admin/invoices', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({ status: initialStatus, search: initialSearch, sort: key, dir: nextDir });
    };

    const copyLink = (url: string) => {
        void navigator.clipboard.writeText(url).then(() => notifyCopy('Smart Payment Link copied to clipboard.'));
    };

    return (
        <AppLayout
            title="Invoices & Billing"
            subtitle="Track subscriber billing cycles, due dates, smart payment links, and manual cash settlements."
            actions={
                <form onSubmit={handleFilter} className="flex flex-wrap items-center gap-2">
                    <input
                        type="text"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search invoice #, customer, package..."
                        className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
                    <select
                        value={status}
                        onChange={(e) => setStatus(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Statuses</option>
                        <option value="unpaid">UNPAID</option>
                        <option value="paid">PAID</option>
                        <option value="overdue">OVERDUE</option>
                        <option value="cancelled">CANCELLED</option>
                    </select>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                    >
                        Filter
                    </button>
                    {(initialStatus || initialSearch) && (
                        <button
                            type="button"
                            onClick={handleReset}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                </form>
            }
        >
            {invoices.length === 0 ? (
                <EmptyState
                    title="No invoices found"
                    description="No invoices match your search or status filter."
                    action={
                        <Link
                            href="/admin/subscriptions"
                            className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700"
                        >
                            Open Subscriptions
                        </Link>
                    }
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                    <div className="overflow-x-auto">
                        <table className="min-w-full divide-y divide-slate-100 text-sm">
                            <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                <tr>
                                    <SortableTh
                                        label="Invoice"
                                        sortKey="invoice_number"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <SortableTh
                                        label="Customer"
                                        sortKey="customer_name"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <SortableTh
                                        label="Package"
                                        sortKey="package_name"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <SortableTh
                                        label="Total"
                                        sortKey="total_amount"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <SortableTh
                                        label="Due Date"
                                        sortKey="due_date"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <SortableTh
                                        label="Status"
                                        sortKey="status"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                        className="px-6 py-3"
                                    />
                                    <th className="px-6 py-3">Smart Payment Link</th>
                                    <th className="px-6 py-3 text-right">Action</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                {invoices.map((inv) => (
                                    <tr key={inv.id} className="hover:bg-slate-50/70">
                                        <td className="px-6 py-3.5 font-mono font-semibold text-slate-900 whitespace-nowrap">
                                            {inv.invoice_number}
                                        </td>
                                        <td className="px-6 py-3.5">
                                            <Link
                                                href={`/admin/customers/${inv.customer_id}`}
                                                className="font-medium text-slate-900 hover:text-indigo-600"
                                            >
                                                {inv.customer_name}
                                            </Link>
                                            <p className="font-mono text-[11px] text-slate-400">{inv.customer_code}</p>
                                        </td>
                                        <td className="px-6 py-3.5 text-xs text-slate-600">{inv.package_name}</td>
                                        <td className="px-6 py-3.5 font-semibold text-slate-900 whitespace-nowrap">
                                            {formatRupiah(inv.total_amount)}
                                        </td>
                                        <td className="px-6 py-3.5 font-mono text-xs text-slate-600 whitespace-nowrap">
                                            {inv.due_date}
                                        </td>
                                        <td className="px-6 py-3.5">
                                            <div className="flex flex-col items-start gap-1">
                                                <StatusBadge status={inv.status} />
                                                {inv.status !== 'paid' && inv.latest_payment_status && (
                                                    <span className="inline-flex items-center gap-1 text-[10px] font-medium text-slate-500">
                                                        <span>QRIS:</span>
                                                        <StatusBadge status={inv.latest_payment_status} />
                                                    </span>
                                                )}
                                            </div>
                                        </td>
                                        <td className="px-6 py-3.5">
                                            <button
                                                type="button"
                                                onClick={() => copyLink(inv.smart_payment_url)}
                                                className="rounded-lg border border-slate-300 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 transition cursor-pointer"
                                            >
                                                Copy Link
                                            </button>
                                        </td>
                                        <td className="px-6 py-3.5 text-right whitespace-nowrap">
                                            <Link
                                                href={`/admin/invoices/${inv.id}`}
                                                className="text-xs font-semibold text-indigo-600 hover:underline"
                                            >
                                                Details
                                            </Link>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                    <div className="px-5 py-3 border-t border-slate-100">
                        <Pagination
                            meta={pagination}
                            baseUrl="/admin/invoices"
                            params={{ status: initialStatus, search: initialSearch, sort: activeSort, dir: activeDir }}
                        />
                    </div>
                </div>
            )}
        </AppLayout>
    );
}
