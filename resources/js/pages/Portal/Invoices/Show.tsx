import { Link, router } from '@inertiajs/react';
import { useEffect, useMemo, useState } from 'react';
import QrCodeSvg from '../../../components/QrCodeSvg';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type PaymentSummary = {
    payment_code: string;
    gateway: string;
    amount: string;
    status: string;
    qris_string: string | null;
    payment_url: string | null;
    qris_expires_at: string | null;
    paid_at: string | null;
};

type PaymentHistoryRow = {
    id: number;
    attempt_number: number;
    payment_code: string;
    gateway: string;
    amount: string;
    status: string;
    paid_at: string | null;
    created_at: string;
};

type Props = {
    invoice: {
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
    };
    customer: {
        full_name: string;
        customer_code: string;
        phone_whatsapp: string;
        installation_address: string;
    };
    service: {
        service_username: string;
        package_name: string;
        speed_label: string;
        status: string;
        mikrotik_sync_status?: string;
    };
    payment: PaymentSummary | null;
    payment_history?: PaymentHistoryRow[];
    session_error?: string | null;
    company: {
        company_name: string;
        company_phone: string | null;
        company_address: string | null;
    };
};

function formatCountdown(expiresIso: string | null, nowMs: number): { label: string; expired: boolean } {
    if (!expiresIso) return { label: '', expired: false };
    const target = Date.parse(expiresIso);
    if (Number.isNaN(target)) return { label: '', expired: false };
    const diffSec = Math.floor((target - nowMs) / 1000);
    if (diffSec <= 0) return { label: '00:00:00', expired: true };
    const h = Math.floor(diffSec / 3600);
    const m = Math.floor((diffSec % 3600) / 60);
    const s = diffSec % 60;
    return {
        label: `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`,
        expired: false,
    };
}

const PORTAL_PAYMENT_HISTORY_SORT_ACCESSORS = {
    payment_code: (h: PaymentHistoryRow) => h.payment_code,
    gateway: (h: PaymentHistoryRow) => h.gateway,
    amount: (h: PaymentHistoryRow) => Number.parseFloat(h.amount || '0'),
    status: (h: PaymentHistoryRow) => h.status,
    time: (h: PaymentHistoryRow) => h.paid_at ?? h.created_at,
};

export default function PortalInvoiceShow({
    invoice,
    customer,
    service,
    payment: initialPayment,
    payment_history = [],
    session_error: initialError = null,
    company,
}: Props) {
    const [payment, setPayment] = useState<PaymentSummary | null>(initialPayment);
    const [sessionError, setSessionError] = useState<string | null>(initialError);
    const [creatingSession, setCreatingSession] = useState(false);
    const [checking, setChecking] = useState(false);
    const [nowMs, setNowMs] = useState(() => Date.now());
    const [historySearch, setHistorySearch] = useState('');
    const [historyStatus, setHistoryStatus] = useState('');

    const filteredPaymentHistory = useMemo(() => {
        const q = historySearch.trim().toLowerCase();
        return payment_history.filter((h) => {
            if (historyStatus && h.status !== historyStatus) return false;
            if (!q) return true;
            return h.payment_code.toLowerCase().includes(q) || h.gateway.toLowerCase().includes(q);
        });
    }, [payment_history, historySearch, historyStatus]);

    const {
        sortedItems: sortedPaymentHistory,
        sortKey: histSortKey,
        sortDir: histSortDir,
        toggleSort: toggleHistSort,
    } = useClientSort(filteredPaymentHistory, PORTAL_PAYMENT_HISTORY_SORT_ACCESSORS);

    const isPaid = invoice.status === 'paid';
    const countdown = formatCountdown(payment?.qris_expires_at ?? null, nowMs);

    useEffect(() => {
        if (isPaid) return;
        const tick = setInterval(() => setNowMs(Date.now()), 1000);
        return () => clearInterval(tick);
    }, [isPaid]);

    // Automatic 4-second status polling while unpaid
    useEffect(() => {
        if (isPaid) return;
        const poll = setInterval(() => {
            void fetch(`/portal/invoices/${invoice.id}/status`, {
                headers: { Accept: 'application/json' },
            })
                .then((res) => (res.ok ? res.json() : null))
                .then((data: { invoice_status?: string } | null) => {
                    if (data?.invoice_status === 'paid') {
                        router.reload();
                    }
                })
                .catch(() => {});
        }, 4000);
        return () => clearInterval(poll);
    }, [invoice.id, isPaid]);

    const generateSession = (forceNew = false) => {
        setCreatingSession(true);
        setSessionError(null);
        const xsrf = document.cookie
            .split('; ')
            .find((c) => c.startsWith('XSRF-TOKEN='))
            ?.split('=')[1];
        void fetch(`/portal/invoices/${invoice.id}/session`, {
            method: 'POST',
            headers: {
                Accept: 'application/json',
                'Content-Type': 'application/json',
                ...(xsrf ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) } : {}),
            },
            body: JSON.stringify({ force_new: forceNew }),
        })
            .then(async (res) => {
                const json = (await res.json().catch(() => ({}))) as Record<string, string | null>;
                if (!res.ok) {
                    setSessionError(json.message ?? 'Unable to generate QRIS payment session.');
                    return;
                }
                setPayment({
                    payment_code: String(json.payment_code ?? ''),
                    gateway: 'sumopod_qris',
                    amount: String(json.amount ?? invoice.total_amount),
                    status: 'pending',
                    qris_string: json.qris_string ?? null,
                    payment_url: json.payment_url ?? null,
                    qris_expires_at: json.qris_expires_at ?? null,
                    paid_at: null,
                });
            })
            .catch(() => setSessionError('Network error while creating QRIS session.'))
            .finally(() => setCreatingSession(false));
    };

    const checkStatusNow = () => {
        setChecking(true);
        void fetch(`/portal/invoices/${invoice.id}/status`, {
            headers: { Accept: 'application/json' },
        })
            .then((res) => (res.ok ? res.json() : null))
            .then((data: { invoice_status?: string } | null) => {
                if (data?.invoice_status === 'paid') {
                    router.reload();
                }
            })
            .finally(() => setChecking(false));
    };

    return (
        <AppLayout
            title={`Invoice ${invoice.invoice_number}`}
            subtitle={`Billing period ${invoice.billing_period_start} – ${invoice.billing_period_end}`}
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/portal/invoices"
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-2 text-xs font-medium text-slate-700"
                    >
                        ← All Invoices
                    </Link>
                    <Link
                        href={`/portal/invoices/${invoice.id}/print`}
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-2 text-xs font-medium text-slate-700"
                    >
                        Print
                    </Link>
                    <a
                        href={`/portal/invoices/${invoice.id}/download`}
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-3.5 py-2 text-xs font-semibold text-white"
                    >
                        Download PDF
                    </a>
                </div>
            }
        >
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                {/* Left 2 cols: Invoice Details + Payment History */}
                <div className="lg:col-span-2 space-y-6">
                    <div className="rounded-2xl bg-white border border-slate-200/80 p-6 shadow-sm space-y-5">
                        <div className="flex items-center justify-between border-b border-slate-100 pb-4">
                            <div>
                                <p className="text-xs text-slate-500">Invoice Number</p>
                                <p className="font-mono text-base font-bold text-slate-900">{invoice.invoice_number}</p>
                            </div>
                            <StatusBadge status={invoice.status} />
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 text-xs">
                            <div className="rounded-xl bg-slate-50 p-4 space-y-1">
                                <p className="font-semibold text-slate-700 uppercase tracking-wide text-[10px]">
                                    Billed To
                                </p>
                                <p className="text-sm font-bold text-slate-900">{customer.full_name}</p>
                                <p className="font-mono text-slate-500">{customer.customer_code}</p>
                                <p className="text-slate-600">{customer.installation_address}</p>
                            </div>
                            <div className="rounded-xl bg-slate-50 p-4 space-y-1">
                                <p className="font-semibold text-slate-700 uppercase tracking-wide text-[10px]">
                                    Internet Plan
                                </p>
                                <p className="text-sm font-bold text-slate-900">{service.package_name}</p>
                                <p className="text-indigo-700 font-medium">{service.speed_label}</p>
                                <p className="font-mono text-slate-600">PPPoE: {service.service_username}</p>
                            </div>
                        </div>

                        <div className="border-t border-slate-100 pt-4 space-y-2 text-sm">
                            <div className="flex justify-between text-slate-600">
                                <span>Monthly Subscription</span>
                                <span className="font-mono">Rp {Number(invoice.subtotal).toLocaleString('id-ID')}</span>
                            </div>
                            {Number(invoice.tax_amount) > 0 && (
                                <div className="flex justify-between text-slate-600">
                                    <span>Tax / VAT</span>
                                    <span className="font-mono">
                                        Rp {Number(invoice.tax_amount).toLocaleString('id-ID')}
                                    </span>
                                </div>
                            )}
                            {Number(invoice.gateway_fee_charged) > 0 && (
                                <div className="flex justify-between text-slate-600">
                                    <span>Payment Gateway Fee</span>
                                    <span className="font-mono">
                                        Rp {Number(invoice.gateway_fee_charged).toLocaleString('id-ID')}
                                    </span>
                                </div>
                            )}
                            <div className="flex justify-between border-t border-slate-200 pt-3 text-base font-bold text-slate-900">
                                <span>Total Due</span>
                                <span className="font-mono text-indigo-700">
                                    Rp {Number(invoice.total_amount).toLocaleString('id-ID')}
                                </span>
                            </div>
                        </div>
                    </div>

                    {payment_history.length > 0 && (
                        <div className="rounded-2xl bg-white border border-slate-200/80 shadow-sm overflow-hidden">
                            <div className="border-b border-slate-100 px-5 py-3.5 flex flex-wrap items-center justify-between gap-2">
                                <h3 className="text-sm font-semibold text-slate-900">Payment Transaction History</h3>
                                <div className="flex flex-wrap items-center gap-2">
                                    <input
                                        type="search"
                                        value={historySearch}
                                        onChange={(e) => setHistorySearch(e.target.value)}
                                        placeholder="Filter code or method..."
                                        className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-900"
                                    />
                                    <select
                                        value={historyStatus}
                                        onChange={(e) => setHistoryStatus(e.target.value)}
                                        className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800"
                                    >
                                        <option value="">All Status</option>
                                        <option value="pending">Pending</option>
                                        <option value="paid">Paid</option>
                                        <option value="cancelled">Cancelled</option>
                                        <option value="expired">Expired</option>
                                        <option value="failed">Failed</option>
                                    </select>
                                </div>
                            </div>
                            <div className="overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-xs">
                                    <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                                        <tr>
                                            <SortableTh
                                                label="Code"
                                                sortKey="payment_code"
                                                activeKey={histSortKey}
                                                direction={histSortDir}
                                                onSort={toggleHistSort}
                                                className="px-4 py-2.5"
                                            />
                                            <SortableTh
                                                label="Method"
                                                sortKey="gateway"
                                                activeKey={histSortKey}
                                                direction={histSortDir}
                                                onSort={toggleHistSort}
                                                className="px-4 py-2.5"
                                            />
                                            <SortableTh
                                                label="Amount"
                                                sortKey="amount"
                                                activeKey={histSortKey}
                                                direction={histSortDir}
                                                onSort={toggleHistSort}
                                                className="px-4 py-2.5"
                                            />
                                            <SortableTh
                                                label="Status"
                                                sortKey="status"
                                                activeKey={histSortKey}
                                                direction={histSortDir}
                                                onSort={toggleHistSort}
                                                className="px-4 py-2.5"
                                            />
                                            <SortableTh
                                                label="Time"
                                                sortKey="time"
                                                activeKey={histSortKey}
                                                direction={histSortDir}
                                                onSort={toggleHistSort}
                                                className="px-4 py-2.5"
                                            />
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {sortedPaymentHistory.map((h) => (
                                            <tr key={h.id} className="hover:bg-slate-50/70">
                                                <td className="px-4 py-2.5 font-mono font-medium text-slate-900">
                                                    {h.payment_code}
                                                </td>
                                                <td className="px-4 py-2.5 uppercase text-slate-600">{h.gateway}</td>
                                                <td className="px-4 py-2.5 font-mono">
                                                    Rp {Number(h.amount).toLocaleString('id-ID')}
                                                </td>
                                                <td className="px-4 py-2.5">
                                                    <StatusBadge status={h.status} />
                                                </td>
                                                <td className="px-4 py-2.5 font-mono text-slate-500">
                                                    {h.paid_at ?? h.created_at}
                                                </td>
                                            </tr>
                                        ))}
                                        {sortedPaymentHistory.length === 0 && (
                                            <tr>
                                                <td colSpan={5} className="px-4 py-5 text-center text-slate-500">
                                                    No payment transactions match your filter.
                                                </td>
                                            </tr>
                                        )}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    )}
                </div>

                {/* Right Col: Official Paid Receipt OR Live QRIS Payment Box */}
                <div className="space-y-4">
                    {isPaid ? (
                        <div className="rounded-2xl bg-white border border-emerald-200 p-6 shadow-sm text-center space-y-4">
                            <div className="mx-auto inline-flex h-16 w-16 items-center justify-center rounded-full bg-emerald-50 text-emerald-600 ring-8 ring-emerald-50/70">
                                <svg
                                    className="h-9 w-9"
                                    fill="none"
                                    viewBox="0 0 24 24"
                                    strokeWidth={2.2}
                                    stroke="currentColor"
                                >
                                    <path strokeLinecap="round" strokeLinejoin="round" d="m4.5 12.75 6 6 9-13.5" />
                                </svg>
                            </div>
                            <div>
                                <h3 className="text-base font-bold text-slate-900">Official Payment Confirmed</h3>
                                <p className="mt-1 text-xs text-slate-500">
                                    Paid at <span className="font-mono">{invoice.paid_at ?? '-'}</span>
                                </p>
                            </div>
                            {service.mikrotik_sync_status && service.mikrotik_sync_status !== 'synced' && (
                                <div className="rounded-xl bg-amber-50 border border-amber-200 p-3 text-xs text-amber-800">
                                    Service restoration is syncing to router ({service.mikrotik_sync_status}).
                                </div>
                            )}
                            <div className="flex flex-col gap-2">
                                <a
                                    href={`/portal/invoices/${invoice.id}/download`}
                                    className="w-full rounded-xl bg-emerald-600 hover:bg-emerald-700 px-4 py-2.5 text-xs font-semibold text-white"
                                >
                                    Download PDF Receipt
                                </a>
                                <Link
                                    href={`/portal/invoices/${invoice.id}/print`}
                                    className="w-full rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-semibold text-slate-700"
                                >
                                    Print Official Receipt
                                </Link>
                            </div>
                        </div>
                    ) : (
                        <div className="rounded-2xl bg-white border border-slate-200/80 p-6 shadow-sm space-y-4 text-center">
                            <div className="flex items-center justify-between text-left">
                                <div>
                                    <h3 className="text-sm font-bold text-slate-900">Pay via QRIS</h3>
                                    <p className="text-[11px] text-slate-500">Auto-verifies every 4 seconds</p>
                                </div>
                                <span className="inline-flex items-center gap-1.5 rounded-full bg-indigo-50 px-2.5 py-0.5 text-[10px] font-semibold text-indigo-700">
                                    <span className="h-1.5 w-1.5 rounded-full bg-indigo-500 animate-pulse" />
                                    Live Polling
                                </span>
                            </div>

                            {invoice.status === 'overdue' && (
                                <div className="rounded-xl bg-rose-50 border border-rose-200 p-3 text-xs text-rose-800 text-left">
                                    Tagihan ini sudah melewati jatuh tempo (<strong>{invoice.due_date}</strong>), namun
                                    Anda tetap dapat membayarnya via QRIS di bawah agar layanan aktif kembali otomatis.
                                </div>
                            )}

                            {sessionError && (
                                <div className="rounded-xl bg-amber-50 border border-amber-200 p-3 text-xs text-amber-900 text-left">
                                    {sessionError}
                                </div>
                            )}

                            {payment?.qris_string && !countdown.expired ? (
                                <div className="flex flex-col items-center space-y-3">
                                    <QrCodeSvg value={payment.qris_string} size={220} alt="QRIS Payment Code" />
                                    <p className="font-mono text-xs text-slate-500">{payment.payment_code}</p>
                                    {countdown.label && (
                                        <div className="inline-flex items-center gap-1.5 rounded-full bg-amber-50 border border-amber-200 px-3 py-1 text-xs font-mono font-semibold text-amber-800">
                                            Expires in {countdown.label}
                                        </div>
                                    )}
                                </div>
                            ) : (
                                <div className="rounded-xl border border-dashed border-slate-300 bg-slate-50 p-6 text-xs text-slate-500 space-y-3">
                                    <p>
                                        {countdown.expired
                                            ? 'Previous QRIS session has expired. Generate a fresh QRIS code below.'
                                            : 'Click below to generate a dynamic QRIS payment session.'}
                                    </p>
                                    <button
                                        type="button"
                                        onClick={() => generateSession(false)}
                                        disabled={creatingSession}
                                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                                    >
                                        {creatingSession ? 'Generating QRIS...' : 'Generate New QRIS Session'}
                                    </button>
                                </div>
                            )}

                            {payment?.payment_url && !countdown.expired && (
                                <a
                                    href={payment.payment_url}
                                    target="_blank"
                                    rel="noreferrer"
                                    className="block w-full rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2.5 text-xs font-semibold text-white"
                                >
                                    Open Payment Checkout Page ↗
                                </a>
                            )}

                            <div className="flex items-center gap-2">
                                <button
                                    type="button"
                                    onClick={checkStatusNow}
                                    disabled={checking}
                                    className="flex-1 rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-2 text-xs font-semibold text-slate-700 cursor-pointer"
                                >
                                    {checking ? 'Checking...' : 'Check Status Now'}
                                </button>
                                {payment && (
                                    <button
                                        type="button"
                                        onClick={() => generateSession(true)}
                                        disabled={creatingSession}
                                        className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3 py-2 text-xs font-semibold text-indigo-700 cursor-pointer"
                                    >
                                        Renew QR
                                    </button>
                                )}
                            </div>

                            {company.company_phone && (
                                <p className="text-[11px] text-slate-400">
                                    Need help? Billing CS: {company.company_phone}
                                </p>
                            )}
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
