import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type PortalInvoiceRow = {
    id: number;
    invoice_number: string;
    package_name: string;
    billing_period_start: string;
    billing_period_end: string;
    total_amount: string;
    status: string;
    due_date: string;
    paid_at: string | null;
};

type Props = {
    invoices: PortalInvoiceRow[];
    summary: {
        unpaid_amount: string;
        paid_amount: string;
        total_invoices: number;
    };
    pagination: PaginationMeta;
    status: string;
    search: string;
    sort: string;
    dir: string;
};

const STATUS_TABS = [
    { key: '', label: 'All' },
    { key: 'unpaid', label: 'Unpaid' },
    { key: 'overdue', label: 'Overdue' },
    { key: 'paid', label: 'Paid' },
];

export default function PortalInvoicesIndex({
    invoices,
    summary,
    pagination,
    status: initialStatus,
    search: initialSearch,
    sort: activeSort,
    dir: activeDir,
}: Props) {
    const [search, setSearch] = useState(initialSearch);
    const unpaidNum = Number(summary.unpaid_amount || 0);

    const visit = (next: { status?: string; search?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.status) params.status = next.status;
        if (next.search) params.search = next.search;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/portal/invoices', params, { preserveState: true, replace: true });
    };

    const switchStatus = (nextStatus: string) => {
        visit({ status: nextStatus, search, sort: activeSort, dir: activeDir });
    };

    const handleSearch = (e: FormEvent) => {
        e.preventDefault();
        visit({ status: initialStatus, search, sort: activeSort, dir: activeDir });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({ status: initialStatus, search: initialSearch, sort: key, dir: nextDir });
    };

    return (
        <AppLayout
            title="My Billing & Invoices"
            subtitle="Manage all your subscription invoices, download official PDFs, or pay instantly via QRIS."
            actions={
                <Link
                    href="/portal/dashboard"
                    className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700"
                >
                    &larr; Back to Dashboard
                </Link>
            }
        >
            <div className="space-y-5">
                {/* 3 Summary Cards */}
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Unpaid Balance</p>
                        <p className={`mt-1 text-xl font-bold ${unpaidNum > 0 ? 'text-rose-600' : 'text-slate-900'}`}>
                            Rp {unpaidNum.toLocaleString('id-ID')}
                        </p>
                    </div>
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">Total Paid</p>
                        <p className="mt-1 text-xl font-bold text-emerald-600">
                            Rp {Number(summary.paid_amount || 0).toLocaleString('id-ID')}
                        </p>
                    </div>
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm">
                        <p className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                            Total Recorded Invoices
                        </p>
                        <p className="mt-1 text-xl font-bold text-slate-900">{summary.total_invoices} Invoices</p>
                    </div>
                </div>

                {/* Status Pill Tabs + Search Card — matching portal/invoices/index.blade.php */}
                <div className="bg-white rounded-2xl border border-slate-200/80 p-4 shadow-sm flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                    <div className="flex flex-wrap items-center gap-1.5">
                        {STATUS_TABS.map((t) => (
                            <button
                                key={t.key || 'all'}
                                type="button"
                                onClick={() => switchStatus(t.key)}
                                className={`rounded-xl px-3.5 py-1.5 text-xs font-semibold transition cursor-pointer ${
                                    initialStatus === t.key
                                        ? 'bg-indigo-600 text-white shadow-sm'
                                        : 'bg-slate-100 text-slate-700 hover:bg-slate-200'
                                }`}
                            >
                                {t.label}
                            </button>
                        ))}
                    </div>
                    <form onSubmit={handleSearch} className="flex items-center gap-2">
                        <input
                            type="search"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder="Search invoice no or package..."
                            className="rounded-xl border border-slate-300 bg-white px-3.5 py-1.5 text-sm font-mono text-slate-900"
                        />
                        <button
                            type="submit"
                            className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-1.5 text-sm font-semibold text-white cursor-pointer"
                        >
                            Search
                        </button>
                    </form>
                </div>

                {/* Invoices Table */}
                {invoices.length === 0 ? (
                    <EmptyState
                        title="No invoices found"
                        description="No invoices match your current filter or search criteria."
                    />
                ) : (
                    <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-sm">
                                <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                    <tr>
                                        <SortableTh
                                            label="Invoice No."
                                            sortKey="invoice_number"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <SortableTh
                                            label="Package"
                                            sortKey="package_name"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <SortableTh
                                            label="Service Period"
                                            sortKey="billing_period_start"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <SortableTh
                                            label="Due Date"
                                            sortKey="due_date"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <SortableTh
                                            label="Total"
                                            sortKey="total_amount"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-6 py-3.5"
                                        />
                                        <th className="px-6 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {invoices.map((inv) => {
                                        const canPay = inv.status === 'unpaid' || inv.status === 'overdue';
                                        return (
                                            <tr key={inv.id} className="hover:bg-slate-50/70">
                                                <td className="px-6 py-3.5 font-mono text-xs font-semibold text-slate-900 whitespace-nowrap">
                                                    {inv.invoice_number}
                                                </td>
                                                <td className="px-6 py-3.5 text-slate-700">{inv.package_name}</td>
                                                <td className="px-6 py-3.5 font-mono text-xs text-slate-600 whitespace-nowrap">
                                                    {inv.billing_period_start} &ndash; {inv.billing_period_end}
                                                </td>
                                                <td className="px-6 py-3.5 font-mono text-xs text-slate-600 whitespace-nowrap">
                                                    {inv.due_date}
                                                </td>
                                                <td className="px-6 py-3.5 font-semibold text-slate-900 whitespace-nowrap">
                                                    Rp {Number(inv.total_amount).toLocaleString('id-ID')}
                                                </td>
                                                <td className="px-6 py-3.5">
                                                    <StatusBadge status={inv.status} />
                                                </td>
                                                <td className="px-6 py-3.5 text-right whitespace-nowrap">
                                                    <div className="inline-flex items-center gap-1.5">
                                                        <a
                                                            href={`/portal/invoices/${inv.id}/download`}
                                                            className="inline-flex items-center gap-1 rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                                                        >
                                                            <svg
                                                                className="h-3.5 w-3.5 text-rose-600"
                                                                fill="none"
                                                                viewBox="0 0 24 24"
                                                                stroke="currentColor"
                                                                strokeWidth={2}
                                                            >
                                                                <path
                                                                    strokeLinecap="round"
                                                                    strokeLinejoin="round"
                                                                    d="M12 10v6m0 0l-3-3m3 3l3-3m2 8H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
                                                                />
                                                            </svg>
                                                            Download PDF
                                                        </a>
                                                        <a
                                                            href={`/portal/invoices/${inv.id}/print`}
                                                            target="_blank"
                                                            rel="noreferrer"
                                                            className="rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                                                        >
                                                            Print
                                                        </a>
                                                        <Link
                                                            href={`/portal/invoices/${inv.id}`}
                                                            className={`rounded-lg px-2.5 py-1 text-xs font-semibold ${
                                                                canPay
                                                                    ? 'bg-indigo-600 text-white hover:bg-indigo-700'
                                                                    : 'bg-indigo-50 text-indigo-700 hover:bg-indigo-100'
                                                            }`}
                                                        >
                                                            {canPay ? 'Pay' : 'Details'}
                                                        </Link>
                                                    </div>
                                                </td>
                                            </tr>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                        <div className="px-5 py-3 border-t border-slate-100">
                            <Pagination
                                meta={pagination}
                                baseUrl="/portal/invoices"
                                params={{
                                    status: initialStatus,
                                    search: initialSearch,
                                    sort: activeSort,
                                    dir: activeDir,
                                }}
                            />
                        </div>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
