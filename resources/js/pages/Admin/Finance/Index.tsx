import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import AppLayout from '../../../layouts/AppLayout';

type GatewaySummary = {
    gateway: string;
    tx_count: number;
    gross: string;
    fee: string;
    net: string;
};

type FinancePaymentRow = {
    id: number;
    payment_code: string;
    invoice_id: number;
    invoice_number: string;
    customer_name: string;
    gateway: string;
    amount: string;
    gateway_fee: string;
    net_amount: string;
    paid_at: string | null;
    recorded_by: string | null;
};

type Props = {
    totals: {
        gross_total: string;
        fee_total: string;
        net_total: string;
        tx_count: number;
    };
    by_gateway: GatewaySummary[];
    payments: FinancePaymentRow[];
    pagination: PaginationMeta;
    from: string;
    to: string;
};

function formatRupiah(v: string | number): string {
    const n = typeof v === 'number' ? v : Number.parseFloat(v || '0');
    return `Rp ${new Intl.NumberFormat('id-ID').format(Number.isFinite(n) ? n : 0)}`;
}

function gatewayLabel(gw: string): string {
    switch (gw) {
        case 'manual_cash':
            return 'Manual Cash (Counter)';
        case 'sumopod_qris':
            return 'Sumopod QRIS';
        default:
            return gw.replace(/_/g, ' ').replace(/\b\w/g, (c) => c.toUpperCase());
    }
}

export default function FinanceIndex({
    totals,
    by_gateway,
    payments,
    pagination,
    from: initialFrom,
    to: initialTo,
}: Props) {
    const [from, setFrom] = useState(initialFrom);
    const [to, setTo] = useState(initialTo);

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        router.get('/admin/finance', { from, to }, { preserveState: true, replace: true });
    };

    const resetFilter = () => {
        setFrom('');
        setTo('');
        router.get('/admin/finance', {}, { preserveState: true, replace: true });
    };

    const exportHref = `/admin/finance/export?${new URLSearchParams({
        ...(from ? { from } : {}),
        ...(to ? { to } : {}),
    }).toString()}`;

    return (
        <AppLayout
            title="Financial Reports & Aggregation"
            subtitle="Reconcile gross revenue, Sumopod QRIS gateway fees, manual cash receipts, and net earnings."
            actions={
                <a
                    href={exportHref}
                    className="rounded-xl bg-emerald-600 hover:bg-emerald-700 px-4 py-2 text-sm font-semibold text-white shadow-sm transition"
                >
                    Export Excel (.xlsx)
                </a>
            }
        >
            <div className="space-y-6">
                {/* Filter Card */}
                <form
                    onSubmit={handleFilter}
                    className="bg-white rounded-2xl border border-slate-200/80 p-4 flex flex-wrap items-end gap-3 shadow-sm"
                >
                    <div>
                        <label className="block text-xs text-slate-500">From Date</label>
                        <input
                            type="date"
                            value={from}
                            onChange={(e) => setFrom(e.target.value)}
                            className="mt-1 rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900"
                        />
                    </div>
                    <div>
                        <label className="block text-xs text-slate-500">To Date</label>
                        <input
                            type="date"
                            value={to}
                            onChange={(e) => setTo(e.target.value)}
                            className="mt-1 rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900"
                        />
                    </div>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                    >
                        Apply Filter
                    </button>
                    {(initialFrom || initialTo) && (
                        <button
                            type="button"
                            onClick={resetFilter}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                </form>

                {/* 4 KPI Cards — Legacy Order & Colors */}
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                    <div className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm">
                        <p className="text-xs text-slate-500 uppercase">Paid Transactions</p>
                        <p className="mt-1 text-2xl font-bold text-slate-900">{totals.tx_count}</p>
                    </div>
                    <div className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm">
                        <p className="text-xs text-slate-500 uppercase">Gross Revenue</p>
                        <p className="mt-1 text-2xl font-bold text-slate-900">{formatRupiah(totals.gross_total)}</p>
                    </div>
                    <div className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm">
                        <p className="text-xs text-slate-500 uppercase">Gateway Fees</p>
                        <p className="mt-1 text-2xl font-bold text-rose-600">{formatRupiah(totals.fee_total)}</p>
                    </div>
                    <div className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm">
                        <p className="text-xs text-slate-500 uppercase">Net Revenue</p>
                        <p className="mt-1 text-2xl font-bold text-emerald-600">{formatRupiah(totals.net_total)}</p>
                    </div>
                </div>

                {/* Gateway Breakdown Cards */}
                {by_gateway.length > 0 && (
                    <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                        {by_gateway.map((g) => (
                            <div
                                key={g.gateway}
                                className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm flex items-center justify-between gap-4"
                            >
                                <div>
                                    <p className="text-sm font-bold text-slate-900">{gatewayLabel(g.gateway)}</p>
                                    <p className="mt-0.5 text-xs text-slate-500">
                                        {g.tx_count} transaction(s) &middot; Gross {formatRupiah(g.gross)}
                                    </p>
                                </div>
                                <div className="text-right">
                                    <p className="text-base font-bold text-emerald-600">{formatRupiah(g.net)}</p>
                                    <p className="text-[11px] text-rose-600">Fee: {formatRupiah(g.fee)}</p>
                                </div>
                            </div>
                        ))}
                    </div>
                )}

                {/* Transactions Table */}
                {payments.length === 0 ? (
                    <EmptyState
                        title="No paid transactions found"
                        description="Adjust the date range or wait for incoming QRIS / manual cash payments."
                    />
                ) : (
                    <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-sm">
                                <thead className="bg-slate-50 text-left text-xs uppercase text-slate-500">
                                    <tr>
                                        <th className="px-6 py-3">Paid Date</th>
                                        <th className="px-6 py-3">Payment Code</th>
                                        <th className="px-6 py-3">Customer</th>
                                        <th className="px-6 py-3">Channel</th>
                                        <th className="px-6 py-3">Gross</th>
                                        <th className="px-6 py-3">Fee</th>
                                        <th className="px-6 py-3">Net</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {payments.map((p) => (
                                        <tr key={p.id} className="hover:bg-slate-50/70">
                                            <td className="px-6 py-3 font-mono text-xs text-slate-600 whitespace-nowrap">
                                                {p.paid_at ?? '-'}
                                            </td>
                                            <td className="px-6 py-3">
                                                <Link
                                                    href={`/admin/invoices/${p.invoice_id}`}
                                                    className="font-mono text-xs font-semibold text-indigo-600 hover:underline"
                                                >
                                                    {p.payment_code}
                                                </Link>
                                                <p className="font-mono text-[11px] text-slate-400">
                                                    {p.invoice_number}
                                                </p>
                                            </td>
                                            <td className="px-6 py-3 font-medium text-slate-900">{p.customer_name}</td>
                                            <td className="px-6 py-3 text-xs text-slate-600">
                                                {gatewayLabel(p.gateway)}
                                            </td>
                                            <td className="px-6 py-3 whitespace-nowrap text-slate-900">
                                                {formatRupiah(p.amount)}
                                            </td>
                                            <td className="px-6 py-3 whitespace-nowrap text-rose-600">
                                                {formatRupiah(p.gateway_fee)}
                                            </td>
                                            <td className="px-6 py-3 whitespace-nowrap font-semibold text-emerald-600">
                                                {formatRupiah(p.net_amount)}
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <div className="px-5 py-3 border-t border-slate-100">
                            <Pagination meta={pagination} baseUrl="/admin/finance" params={{ from, to }} />
                        </div>
                    </div>
                )}
            </div>
        </AppLayout>
    );
}
