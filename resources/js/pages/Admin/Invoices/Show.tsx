import { Link, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout, { notifyCopy } from '../../../layouts/AppLayout';
import type { SharedProps } from '../../../types';

type InvoiceDetail = {
    id: number;
    invoice_number: string;
    public_token: string;
    billing_period_start: string;
    billing_period_end: string;
    subtotal: string;
    tax_amount: string;
    gateway_fee_charged: string;
    total_amount: string;
    status: string;
    due_date: string;
    paid_at: string | null;
    cancelled_reason: string | null;
    smart_payment_url: string;
};

type PaymentRow = {
    id: number;
    attempt_number: number;
    payment_code: string;
    external_reference: string | null;
    gateway: string;
    amount: string;
    gateway_fee: string;
    net_amount: string;
    status: string;
    paid_at: string | null;
};

type Props = {
    invoice: InvoiceDetail;
    customer: {
        id: number;
        customer_code: string;
        full_name: string;
        phone_whatsapp: string;
        installation_address: string;
    };
    subscription: {
        id: number;
        service_username: string;
        status: string;
        next_billing_date: string;
        package_name: string;
        router_name: string;
    };
    payments: PaymentRow[];
};

const PAYMENT_ATTEMPT_SORT_ACCESSORS = {
    attempt_number: (p: PaymentRow) => p.attempt_number,
    payment_code: (p: PaymentRow) => p.payment_code,
    gateway: (p: PaymentRow) => p.gateway,
    amount: (p: PaymentRow) => Number.parseFloat(p.amount || '0'),
    status: (p: PaymentRow) => p.status,
    paid_at: (p: PaymentRow) => p.paid_at,
};

export default function InvoiceShow({ invoice, customer, subscription, payments }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const isPayable = invoice.status !== 'paid' && invoice.status !== 'cancelled';
    const canMarkPaid = (auth.user?.role === 'super_admin' || auth.user?.role === 'finance') && isPayable;
    const hasPendingSumopod = isPayable && payments.some((p) => p.gateway === 'sumopod_qris' && p.status === 'pending');
    const paidCashPayment =
        invoice.status === 'paid'
            ? [...payments].reverse().find((p) => p.gateway === 'manual_cash' && p.status === 'paid')
            : undefined;
    const canVoidCash = auth.user?.role === 'super_admin' && Boolean(paidCashPayment);
    const latestAttempt = payments.length > 0 ? payments[payments.length - 1] : null;

    const [voidModalOpen, setVoidModalOpen] = useState(false);
    const [paymentSearch, setPaymentSearch] = useState('');
    const [paymentStatus, setPaymentStatus] = useState('');
    const voidForm = useForm({ reason: '' });

    const filteredPayments = useMemo(() => {
        const q = paymentSearch.trim().toLowerCase();
        return payments.filter((p) => {
            if (paymentStatus && p.status !== paymentStatus) return false;
            if (!q) return true;
            return (
                p.payment_code.toLowerCase().includes(q) ||
                (p.external_reference ?? '').toLowerCase().includes(q) ||
                p.gateway.toLowerCase().includes(q)
            );
        });
    }, [payments, paymentSearch, paymentStatus]);

    const {
        sortedItems: sortedPayments,
        sortKey: paySortKey,
        sortDir: paySortDir,
        toggleSort: togglePaySort,
    } = useClientSort(filteredPayments, PAYMENT_ATTEMPT_SORT_ACCESSORS);

    const handleManualPayment = () => {
        if (
            window.confirm(
                `Record manual cash payment for ${invoice.invoice_number} (Rp ${Number(invoice.total_amount).toLocaleString('id-ID')})?`,
            )
        ) {
            router.post(`/admin/invoices/${invoice.id}/manual-payment`);
        }
    };

    const handleSyncPayment = () => {
        router.post(`/admin/invoices/${invoice.id}/sync-payment`);
    };

    const handleResetPayment = () => {
        if (
            window.confirm(
                `Mark the pending Sumopod QRIS session as CANCELLED so Smart Pay Link generates a fresh QR code for ${invoice.invoice_number}?`,
            )
        ) {
            router.post(`/admin/invoices/${invoice.id}/reset-payment`);
        }
    };

    const handleVoidCashSubmit = (e: FormEvent) => {
        e.preventDefault();
        voidForm.post(`/admin/invoices/${invoice.id}/void-cash-payment`, {
            preserveScroll: true,
            onSuccess: () => {
                setVoidModalOpen(false);
                voidForm.reset();
            },
        });
    };

    return (
        <AppLayout
            title={invoice.invoice_number}
            subtitle={`Billing Period: ${invoice.billing_period_start} → ${invoice.billing_period_end}`}
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/admin/invoices"
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-xs font-medium text-slate-700"
                    >
                        ← Back to Invoices
                    </Link>
                    <button
                        type="button"
                        onClick={() =>
                            void navigator.clipboard
                                .writeText(invoice.smart_payment_url)
                                .then(() => notifyCopy('Smart Payment Link copied!'))
                        }
                        className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3 py-2 text-xs font-semibold text-indigo-700 cursor-pointer"
                    >
                        Copy Smart Pay Link
                    </button>
                    {hasPendingSumopod && (
                        <>
                            <button
                                type="button"
                                onClick={handleSyncPayment}
                                className="rounded-xl border border-amber-200 bg-amber-50 hover:bg-amber-100 px-3 py-2 text-xs font-semibold text-amber-800 cursor-pointer"
                            >
                                Sync Sumopod Status
                            </button>
                            <button
                                type="button"
                                onClick={handleResetPayment}
                                className="rounded-xl border border-rose-200 bg-rose-50 hover:bg-rose-100 px-3 py-2 text-xs font-semibold text-rose-700 cursor-pointer"
                            >
                                Reset QRIS Link
                            </button>
                        </>
                    )}
                    {canVoidCash && (
                        <button
                            type="button"
                            onClick={() => setVoidModalOpen(true)}
                            className="rounded-xl border border-rose-200 bg-rose-50 hover:bg-rose-100 px-3.5 py-2 text-xs font-semibold text-rose-700 cursor-pointer"
                        >
                            Void Cash Payment
                        </button>
                    )}
                    {canMarkPaid && (
                        <button
                            type="button"
                            onClick={handleManualPayment}
                            className="rounded-xl bg-emerald-600 hover:bg-emerald-700 px-3.5 py-2 text-xs font-semibold text-white shadow-sm cursor-pointer"
                        >
                            Mark Paid (Cash)
                        </button>
                    )}
                </div>
            }
        >
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-3">
                    <div className="flex items-center justify-between">
                        <h2 className="text-sm font-semibold text-slate-900">Invoice Summary</h2>
                        <StatusBadge status={invoice.status} />
                    </div>
                    <dl className="space-y-2 text-sm">
                        <div className="flex justify-between">
                            <dt className="text-slate-500">Subtotal</dt>
                            <dd className="font-medium">Rp {Number(invoice.subtotal).toLocaleString('id-ID')}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-slate-500">Tax</dt>
                            <dd className="font-medium">Rp {Number(invoice.tax_amount).toLocaleString('id-ID')}</dd>
                        </div>
                        <div className="flex justify-between">
                            <dt className="text-slate-500">Gateway Fee</dt>
                            <dd className="font-medium">
                                Rp {Number(invoice.gateway_fee_charged).toLocaleString('id-ID')}
                            </dd>
                        </div>
                        <div className="flex justify-between border-t border-slate-100 pt-2 text-base font-bold">
                            <dt>Total</dt>
                            <dd className="text-emerald-700">
                                Rp {Number(invoice.total_amount).toLocaleString('id-ID')}
                            </dd>
                        </div>
                        <div className="flex justify-between text-xs pt-1">
                            <dt className="text-slate-500">Due Date</dt>
                            <dd className="font-mono">{invoice.due_date}</dd>
                        </div>
                        {invoice.paid_at && (
                            <div className="flex justify-between text-xs">
                                <dt className="text-slate-500">Paid At</dt>
                                <dd className="font-mono">{invoice.paid_at}</dd>
                            </div>
                        )}
                    </dl>
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <h2 className="text-sm font-semibold text-slate-900">Customer</h2>
                    <Link
                        href={`/admin/customers/${customer.id}`}
                        className="text-sm font-semibold text-emerald-700 hover:underline"
                    >
                        {customer.full_name}
                    </Link>
                    <p className="text-xs font-mono text-slate-500">{customer.customer_code}</p>
                    <p className="text-xs text-slate-600">{customer.phone_whatsapp}</p>
                    <p className="text-xs text-slate-600">{customer.installation_address}</p>
                </div>

                <div className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-2">
                    <div className="flex items-center justify-between">
                        <h2 className="text-sm font-semibold text-slate-900">Subscription</h2>
                        <StatusBadge status={subscription.status} />
                    </div>
                    <p className="text-sm font-medium text-slate-900">{subscription.package_name}</p>
                    <p className="text-xs font-mono text-slate-600">PPPoE: {subscription.service_username}</p>
                    <p className="text-xs text-slate-600">Router: {subscription.router_name}</p>
                    <p className="text-xs text-slate-600">
                        Active Until: <span className="font-mono">{subscription.next_billing_date}</span>
                    </p>
                </div>
            </div>

            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                <div className="px-5 py-3.5 border-b border-slate-200 flex flex-wrap items-center justify-between gap-2">
                    <div>
                        <h2 className="text-sm font-semibold text-slate-900">Payment Attempts</h2>
                        {isPayable &&
                            latestAttempt &&
                            (latestAttempt.status === 'cancelled' ||
                                latestAttempt.status === 'expired' ||
                                latestAttempt.status === 'failed') && (
                                <p className="text-xs text-slate-500 mt-0.5">
                                    Latest gateway attempt was {latestAttempt.status}. Opening the Smart Pay Link will
                                    automatically generate a fresh QRIS session.
                                </p>
                            )}
                    </div>
                    {payments.length > 0 && (
                        <div className="flex flex-wrap items-center gap-2">
                            <input
                                type="search"
                                value={paymentSearch}
                                onChange={(e) => setPaymentSearch(e.target.value)}
                                placeholder="Filter code, ref, channel..."
                                className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-900"
                            />
                            <select
                                value={paymentStatus}
                                onChange={(e) => setPaymentStatus(e.target.value)}
                                className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800"
                            >
                                <option value="">All Statuses</option>
                                <option value="pending">Pending</option>
                                <option value="paid">Paid</option>
                                <option value="cancelled">Cancelled</option>
                                <option value="expired">Expired</option>
                                <option value="failed">Failed</option>
                            </select>
                        </div>
                    )}
                </div>
                <div className="overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-200 text-sm">
                        <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                            <tr>
                                <SortableTh
                                    label="#"
                                    sortKey="attempt_number"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Payment Code / Ref"
                                    sortKey="payment_code"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Channel"
                                    sortKey="gateway"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Amount"
                                    sortKey="amount"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Status"
                                    sortKey="status"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Paid At"
                                    sortKey="paid_at"
                                    activeKey={paySortKey}
                                    direction={paySortDir}
                                    onSort={togglePaySort}
                                    className="px-4 py-3"
                                />
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedPayments.map((p) => (
                                <tr key={p.id} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-3 text-xs text-slate-500">{p.attempt_number}</td>
                                    <td className="px-4 py-3 font-mono text-xs">
                                        <p className="font-semibold text-slate-900">{p.payment_code}</p>
                                        {p.external_reference && (
                                            <p className="text-[11px] text-slate-400">{p.external_reference}</p>
                                        )}
                                    </td>
                                    <td className="px-4 py-3 text-xs text-slate-600">{p.gateway}</td>
                                    <td className="px-4 py-3 font-medium">
                                        Rp {Number(p.amount).toLocaleString('id-ID')}
                                    </td>
                                    <td className="px-4 py-3">
                                        <StatusBadge status={p.status} />
                                    </td>
                                    <td className="px-4 py-3 font-mono text-xs text-slate-600">{p.paid_at ?? '—'}</td>
                                </tr>
                            ))}
                            {sortedPayments.length === 0 && (
                                <tr>
                                    <td colSpan={6} className="px-4 py-6 text-center text-xs text-slate-500">
                                        {payments.length === 0
                                            ? 'No payment attempts recorded yet.'
                                            : 'No payment attempts match your filter.'}
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            </div>

            <Modal
                open={voidModalOpen}
                onClose={() => setVoidModalOpen(false)}
                title="Void Manual Cash Payment"
                subtitle={`Rollback ${paidCashPayment?.payment_code ?? ''} on ${invoice.invoice_number}`}
                maxWidth="lg"
                headerTone="shaded"
            >
                <form onSubmit={handleVoidCashSubmit} className="space-y-4">
                    <div className="rounded-xl border border-rose-200 bg-rose-50/80 p-3.5 text-xs text-rose-900 space-y-1">
                        <p className="font-semibold">What this action will rollback:</p>
                        <ul className="list-disc pl-4 space-y-0.5">
                            <li>
                                Cash payment{' '}
                                <span className="font-mono font-semibold">{paidCashPayment?.payment_code}</span> will be
                                marked <span className="font-semibold">CANCELLED</span> and removed from Finance revenue
                                totals.
                            </li>
                            <li>
                                Invoice <span className="font-mono font-semibold">{invoice.invoice_number}</span> will
                                revert to <span className="font-semibold">UNPAID / OVERDUE</span>.
                            </li>
                            <li>
                                Subscription active period (
                                <span className="font-mono">{subscription.next_billing_date}</span>) and isolation state
                                will be rolled back to their pre-payment state.
                            </li>
                        </ul>
                    </div>

                    <div>
                        <label htmlFor="void-cash-reason" className="block text-xs font-semibold text-slate-700 mb-1.5">
                            Reason for voiding <span className="text-rose-600">*</span>
                        </label>
                        <textarea
                            id="void-cash-reason"
                            rows={3}
                            required
                            minLength={3}
                            maxLength={255}
                            value={voidForm.data.reason}
                            onChange={(e) => voidForm.setData('reason', e.target.value)}
                            placeholder="Example: Wrong customer selected during Receive Cash (should be Customer A)"
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 focus:border-rose-500 focus:outline-none"
                        />
                        {voidForm.errors.reason && (
                            <p className="mt-1 text-xs text-rose-600">{voidForm.errors.reason}</p>
                        )}
                    </div>

                    <div className="flex justify-end gap-2 pt-2 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setVoidModalOpen(false)}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-semibold text-slate-700 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={voidForm.processing}
                            className="rounded-xl bg-rose-600 hover:bg-rose-700 disabled:opacity-50 px-4 py-2 text-xs font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {voidForm.processing ? 'Voiding...' : 'Confirm Void Cash Payment'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
