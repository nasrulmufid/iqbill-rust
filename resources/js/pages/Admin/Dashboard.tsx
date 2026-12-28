import { Link, router } from '@inertiajs/react';
import { useMemo, useState } from 'react';
import { SortableTh, useClientSort } from '../../components/SortableTable';
import StatusBadge from '../../components/StatusBadge';
import AppLayout, { notifyCopy } from '../../layouts/AppLayout';

type MonthlyRevenuePoint = {
    key: string;
    label: string;
    gross: number;
    fee: number;
    net: number;
    tx_count: number;
};

type MonthlyCustomerPoint = {
    key: string;
    label: string;
    count: number;
};

type RecentInvoiceRow = {
    id: number;
    invoice_number: string;
    customer_name: string;
    customer_code: string;
    total_amount: string;
    status: string;
    due_date: string;
    smart_payment_url: string;
};

type DashboardProps = {
    metrics: {
        total_customers: number;
        active_subscriptions: number;
        isolated_subscriptions: number;
        pending_installation: number;
        unpaid_invoices: number;
        overdue_invoices: number;
        paid_invoices_count: number;
        unpaid_total: number;
        overdue_total: number;
        open_tickets: number;
        active_routers: number;
        offline_routers_count: number;
        pending_sync_count: number;
        active_packages: number;
        paid_gross: number;
        paid_fee: number;
        paid_net: number;
        paid_count: number;
    };
    monthly_revenue: MonthlyRevenuePoint[];
    monthly_new_customers: MonthlyCustomerPoint[];
    recent_invoices: RecentInvoiceRow[];
    automation: {
        scheduler_status: string;
        worker_status: string;
        failed_jobs: number;
        needs_attention: boolean;
    };
    manual_scheduler: {
        can_run_network_tasks: boolean;
        due_reminders_today: number;
        unpaid_and_overdue_total: number;
        pending_sync_count: number;
    };
};

type SchedulerTaskKey =
    | 'generate_invoices'
    | 'send_reminders'
    | 'resend_all_reminders'
    | 'isolate_overdue'
    | 'sync_pppoe_usage'
    | 'reconcile_mikrotik';

function formatRp(val: number): string {
    return `Rp ${Math.round(val).toLocaleString('id-ID')}`;
}

function compactRp(val: number): string {
    if (val >= 1_000_000_000) return `${(val / 1_000_000_000).toFixed(1)}B`;
    if (val >= 1_000_000) return `${(val / 1_000_000).toFixed(1)}M`;
    if (val >= 1_000) return `${Math.round(val / 1_000)}K`;
    return String(Math.round(val));
}

const RECENT_INVOICE_SORT_ACCESSORS = {
    invoice_number: (inv: RecentInvoiceRow) => inv.invoice_number,
    customer_name: (inv: RecentInvoiceRow) => inv.customer_name,
    total_amount: (inv: RecentInvoiceRow) => Number.parseFloat(inv.total_amount || '0'),
    status: (inv: RecentInvoiceRow) => inv.status,
};

export default function AdminDashboard({
    metrics,
    monthly_revenue,
    monthly_new_customers,
    recent_invoices,
    automation,
    manual_scheduler,
}: DashboardProps) {
    const [revMode, setRevMode] = useState<'net' | 'gross'>('net');
    const [revRange, setRevRange] = useState<6 | 12>(6);
    const [custRange, setCustRange] = useState<6 | 12>(6);
    const [hoveredRev, setHoveredRev] = useState<MonthlyRevenuePoint | null>(null);
    const [hoveredCust, setHoveredCust] = useState<MonthlyCustomerPoint | null>(null);
    const [runningTask, setRunningTask] = useState<SchedulerTaskKey | null>(null);
    const [invoiceSearch, setInvoiceSearch] = useState('');
    const [invoiceStatus, setInvoiceStatus] = useState('');

    const filteredRecentInvoices = useMemo(() => {
        const q = invoiceSearch.trim().toLowerCase();
        return recent_invoices.filter((inv) => {
            if (invoiceStatus && inv.status !== invoiceStatus) return false;
            if (!q) return true;
            return (
                inv.invoice_number.toLowerCase().includes(q) ||
                inv.customer_name.toLowerCase().includes(q) ||
                inv.customer_code.toLowerCase().includes(q)
            );
        });
    }, [recent_invoices, invoiceSearch, invoiceStatus]);

    const {
        sortedItems: sortedRecentInvoices,
        sortKey: invSortKey,
        sortDir: invSortDir,
        toggleSort: toggleInvSort,
    } = useClientSort(filteredRecentInvoices, RECENT_INVOICE_SORT_ACCESSORS);

    const revSlice = monthly_revenue.slice(-revRange);
    const revValues = revSlice.map((p) => (revMode === 'net' ? p.net : p.gross));
    const revMax = Math.max(1, ...revValues);
    const revPeriodTotal = revValues.reduce((a, b) => a + b, 0);
    const revPeriodTx = revSlice.reduce((a, b) => a + b.tx_count, 0);
    const revThisMonth = revValues.at(-1) ?? 0;
    const revPrevMonth = revValues.at(-2) ?? 0;
    const revMomPct = revPrevMonth > 0 ? ((revThisMonth - revPrevMonth) / revPrevMonth) * 100 : null;
    const revAvg = revSlice.length > 0 ? revPeriodTotal / revSlice.length : 0;
    const revPeak = revSlice.reduce<MonthlyRevenuePoint | null>((best, p) => {
        const val = revMode === 'net' ? p.net : p.gross;
        const bestVal = best ? (revMode === 'net' ? best.net : best.gross) : -1;
        return val > bestVal ? p : best;
    }, null);

    const custSlice = monthly_new_customers.slice(-custRange);
    const custMax = Math.max(1, ...custSlice.map((p) => p.count));
    const custPeriodTotal = custSlice.reduce((a, b) => a + b.count, 0);
    const custThisMonth = custSlice.at(-1)?.count ?? 0;
    const custPrevMonth = custSlice.at(-2)?.count ?? 0;
    const custDiff = custThisMonth - custPrevMonth;
    const custAvg = custSlice.length > 0 ? custPeriodTotal / custSlice.length : 0;
    const custPeak = custSlice.reduce<MonthlyCustomerPoint | null>(
        (best, p) => (!best || p.count > best.count ? p : best),
        null,
    );

    const copyPaymentLink = (url: string) => {
        void navigator.clipboard.writeText(url).then(() => notifyCopy('Smart Payment Link copied!'));
    };

    const runSchedulerTask = (task: SchedulerTaskKey, confirmText: string) => {
        if (runningTask !== null) return;
        if (!window.confirm(confirmText)) return;
        setRunningTask(task);
        router.post(
            '/admin/scheduler/run',
            { task },
            {
                preserveScroll: true,
                onFinish: () => setRunningTask(null),
            },
        );
    };

    const openTotal = metrics.unpaid_total + metrics.overdue_total;

    return (
        <AppLayout
            title="Operations Dashboard"
            subtitle="Real-time ISP billing revenue, MikroTik PPPoE fleet health, and customer growth"
            actions={
                <>
                    <Link
                        href="/admin/customers"
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-3.5 py-2 text-xs font-semibold text-white shadow-xs"
                    >
                        + Subscription
                    </Link>
                    <Link
                        href="/admin/invoices"
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3.5 py-2 text-xs font-semibold text-slate-700 shadow-xs"
                    >
                        View All Invoices
                    </Link>
                </>
            }
        >
            {(metrics.offline_routers_count > 0 || metrics.pending_sync_count > 0) && (
                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-2xl border border-amber-200 bg-amber-50 px-5 py-3.5 text-sm text-amber-900">
                    <div>
                        <p className="font-semibold">MikroTik Network Attention Required</p>
                        <p className="text-xs text-amber-800 mt-0.5">
                            {metrics.offline_routers_count} router(s) unverified/offline · {metrics.pending_sync_count}{' '}
                            subscription(s) awaiting MikroTik provisioning sync.
                        </p>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                        <Link
                            href="/admin/routers"
                            className="rounded-xl border border-amber-300 bg-white px-3 py-1.5 text-xs font-semibold text-amber-900 hover:bg-amber-100"
                        >
                            View Router Queue
                        </Link>
                        {metrics.pending_sync_count > 0 && (
                            <button
                                type="button"
                                onClick={() => router.post('/admin/mikrotik/reconcile-pending')}
                                className="rounded-xl bg-amber-600 hover:bg-amber-700 px-3 py-1.5 text-xs font-semibold text-white cursor-pointer"
                            >
                                Sync Pending Now
                            </button>
                        )}
                    </div>
                </div>
            )}

            {automation.needs_attention && (
                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-2xl border border-indigo-200 bg-indigo-50/70 px-5 py-3.5 text-sm text-indigo-950">
                    <div>
                        <p className="font-semibold">System Automation Notice</p>
                        <p className="text-xs text-indigo-800 mt-0.5">
                            Scheduler: <span className="font-semibold uppercase">{automation.scheduler_status}</span> ·
                            Queue Worker: <span className="font-semibold uppercase">{automation.worker_status}</span> ·
                            Failed Jobs: <span className="font-semibold">{automation.failed_jobs}</span>
                        </p>
                    </div>
                    <Link
                        href="/admin/monitoring"
                        className="shrink-0 rounded-xl bg-indigo-600 hover:bg-indigo-700 px-3 py-1.5 text-xs font-semibold text-white"
                    >
                        Check System Health →
                    </Link>
                </div>
            )}

            {/* 4 Financial & Operational KPI Cards */}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <div className="flex items-start justify-between gap-3">
                        <div>
                            <p className="text-xs font-medium text-slate-500">Net Revenue Collected</p>
                            <p className="mt-1.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                                {formatRp(metrics.paid_net)}
                            </p>
                        </div>
                        <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-emerald-50 text-emerald-600 shrink-0">
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.8}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M2.25 18.75a60.07 60.07 0 0 1 15.797 2.101c.727.198 1.453-.342 1.453-1.096V18.75M3.75 4.5v.75A.75.75 0 0 1 3 6h-.75m0 0v-.375c0-.621.504-1.125 1.125-1.125H20.25M2.25 6v9m18-10.5v.75c0 .414.336.75.75.75h.75m-1.5-1.5h.375c.621 0 1.125.504 1.125 1.125v9.75c0 .621-.504 1.125-1.125 1.125h-.375m1.5-1.5H21a.75.75 0 0 0-.75.75v.75m0 0H3.75"
                                />
                            </svg>
                        </div>
                    </div>
                    <div className="mt-3 pt-3 border-t border-slate-100 flex items-center justify-between text-xs text-slate-500">
                        <span>Gross: {formatRp(metrics.paid_gross)}</span>
                        <span className="font-semibold text-emerald-700">{metrics.paid_count} paid</span>
                    </div>
                </div>

                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <div className="flex items-start justify-between gap-3">
                        <div>
                            <p className="text-xs font-medium text-slate-500">Unpaid &amp; Overdue</p>
                            <p className="mt-1.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                                {formatRp(openTotal)}
                            </p>
                        </div>
                        <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-50 text-amber-600 shrink-0">
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.8}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M12 6v6h4.5m4.5 0a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z"
                                />
                            </svg>
                        </div>
                    </div>
                    <div className="mt-3 pt-3 border-t border-slate-100 flex items-center gap-2 text-xs">
                        <span className="rounded-full bg-amber-50 px-2 py-0.5 font-semibold text-amber-700">
                            {metrics.unpaid_invoices} Unpaid
                        </span>
                        <span className="rounded-full bg-rose-50 px-2 py-0.5 font-semibold text-rose-700">
                            {metrics.overdue_invoices} Overdue
                        </span>
                    </div>
                </div>

                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <div className="flex items-start justify-between gap-3">
                        <div>
                            <p className="text-xs font-medium text-slate-500">Active Subscriptions</p>
                            <p className="mt-1.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                                {metrics.active_subscriptions}
                            </p>
                        </div>
                        <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-indigo-50 text-indigo-600 shrink-0">
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.8}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M8.288 15.038a5.25 5.25 0 0 1 7.424 0M5.106 11.856c3.807-3.808 9.98-3.808 13.788 0M1.924 8.674c5.565-5.565 14.587-5.565 20.152 0M12.53 18.22l-.53.53-.53-.53a.75.75 0 0 1 1.06 0Z"
                                />
                            </svg>
                        </div>
                    </div>
                    <div className="mt-3 pt-3 border-t border-slate-100 flex items-center justify-between text-xs text-slate-500">
                        <span className="text-rose-600 font-medium">{metrics.isolated_subscriptions} Isolated</span>
                        <span>{metrics.pending_installation} Pending Install</span>
                    </div>
                </div>

                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <div className="flex items-start justify-between gap-3">
                        <div>
                            <p className="text-xs font-medium text-slate-500">Active Routers &amp; Tickets</p>
                            <p className="mt-1.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                                {metrics.active_routers} <span className="text-sm font-medium text-slate-400">NAS</span>
                            </p>
                        </div>
                        <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-sky-50 text-sky-600 shrink-0">
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.8}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M5.25 14.25h13.5m-13.5 0a3 3 0 0 1-3-3m3 3a3 3 0 1 0 0 6h13.5a3 3 0 1 0 0-6m-16.5-3a3 3 0 0 1 3-3h13.5a3 3 0 0 1 3 3"
                                />
                            </svg>
                        </div>
                    </div>
                    <div className="mt-3 pt-3 border-t border-slate-100 flex items-center justify-between text-xs">
                        <Link href="/admin/routers" className="font-semibold text-indigo-600 hover:underline">
                            Manage Routers →
                        </Link>
                        <Link href="/admin/tickets" className="text-slate-600 hover:text-indigo-600">
                            {metrics.open_tickets} Open Tickets
                        </Link>
                    </div>
                </div>
            </div>

            {/* Manual Scheduler & Resend Reminders */}
            <section className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-4">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 pb-3.5">
                    <div>
                        <h3 className="text-sm font-semibold text-slate-900">
                            Scheduler Manual &amp; Kirim Ulang Reminder
                        </h3>
                        <p className="text-xs text-slate-500 mt-0.5">
                            Jalankan tugas terjadwal secara instan atau kirim ulang pengingat WhatsApp tanpa menunggu
                            jadwal cron.
                        </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2 text-[11px]">
                        <span
                            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 font-semibold ${
                                automation.scheduler_status === 'healthy'
                                    ? 'bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200'
                                    : 'bg-amber-50 text-amber-800 ring-1 ring-amber-200'
                            }`}
                        >
                            Scheduler: {automation.scheduler_status.toUpperCase()}
                        </span>
                        <span
                            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 font-semibold ${
                                automation.worker_status === 'healthy'
                                    ? 'bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200'
                                    : 'bg-amber-50 text-amber-800 ring-1 ring-amber-200'
                            }`}
                        >
                            Worker: {automation.worker_status.toUpperCase()}
                        </span>
                        <Link
                            href="/admin/monitoring"
                            className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2.5 py-1 font-semibold text-slate-700"
                        >
                            Monitoring →
                        </Link>
                    </div>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-3">
                    {/* 1. Scheduled Daily Reminders */}
                    <div className="flex flex-col justify-between rounded-xl border border-slate-200/80 bg-slate-50/50 p-4 gap-3">
                        <div className="space-y-1.5">
                            <div className="flex items-center justify-between gap-2">
                                <h4 className="text-xs font-bold text-slate-900">Kirim Reminder Jadwal Hari Ini</h4>
                                <span className="rounded-md bg-indigo-50 px-2 py-0.5 font-mono text-[10px] font-semibold text-indigo-700 ring-1 ring-indigo-200">
                                    08:30 WIB
                                </span>
                            </div>
                            <p className="text-[11px] text-slate-500">
                                Kirim WA pengingat tagihan sesuai jadwal harian (H-7, H-3, H-1, jatuh tempo hari ini,
                                &amp; H+1).
                            </p>
                            <p className="text-[11px] font-semibold text-indigo-700">
                                {manual_scheduler.due_reminders_today} tagihan cocok jadwal hari ini
                            </p>
                        </div>
                        <button
                            type="button"
                            disabled={runningTask !== null}
                            onClick={() =>
                                runSchedulerTask(
                                    'send_reminders',
                                    `Jalankan scheduler reminder hari ini? (${manual_scheduler.due_reminders_today} tagihan cocok jadwal H-7/H-3/H-1/Hari Ini/H+1)`,
                                )
                            }
                            className="w-full rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-white shadow-xs cursor-pointer"
                        >
                            {runningTask === 'send_reminders' ? 'Menjalankan...' : 'Jalankan Reminder Hari Ini'}
                        </button>
                    </div>

                    {/* 2. Resend All Unpaid/Overdue Reminders */}
                    <div className="flex flex-col justify-between rounded-xl border border-emerald-200/90 bg-emerald-50/40 p-4 gap-3">
                        <div className="space-y-1.5">
                            <div className="flex items-center justify-between gap-2">
                                <h4 className="text-xs font-bold text-slate-900">
                                    Kirim Ulang Reminder (Semua Belum Lunas)
                                </h4>
                                <span className="rounded-md bg-emerald-100 px-2 py-0.5 font-mono text-[10px] font-semibold text-emerald-800">
                                    Manual
                                </span>
                            </div>
                            <p className="text-[11px] text-slate-600">
                                Kirim ulang pengingat tagihan WA ke seluruh pelanggan yang masih berstatus Unpaid /
                                Overdue.
                            </p>
                            <p className="text-[11px] font-semibold text-emerald-700">
                                {manual_scheduler.unpaid_and_overdue_total} tagihan Unpaid &amp; Overdue
                            </p>
                        </div>
                        <button
                            type="button"
                            disabled={runningTask !== null || manual_scheduler.unpaid_and_overdue_total === 0}
                            onClick={() =>
                                runSchedulerTask(
                                    'resend_all_reminders',
                                    `Kirim ulang pengingat WhatsApp ke semua ${manual_scheduler.unpaid_and_overdue_total} tagihan yang masih Unpaid / Overdue?`,
                                )
                            }
                            className="w-full rounded-xl bg-emerald-600 hover:bg-emerald-700 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-white shadow-xs cursor-pointer"
                        >
                            {runningTask === 'resend_all_reminders'
                                ? 'Mengirim ke Antrean...'
                                : 'Kirim Ulang Semua Reminder'}
                        </button>
                    </div>

                    {/* 3. Generate Due Invoices */}
                    <div className="flex flex-col justify-between rounded-xl border border-slate-200/80 bg-slate-50/50 p-4 gap-3">
                        <div className="space-y-1.5">
                            <div className="flex items-center justify-between gap-2">
                                <h4 className="text-xs font-bold text-slate-900">Generate Invoice Bulanan (H-7)</h4>
                                <span className="rounded-md bg-slate-200/70 px-2 py-0.5 font-mono text-[10px] font-semibold text-slate-700">
                                    07:00 WIB
                                </span>
                            </div>
                            <p className="text-[11px] text-slate-500">
                                Terbitkan invoice baru untuk pelanggan aktif mendekati jatuh tempo &amp; kirim WA
                                tagihan terbit.
                            </p>
                        </div>
                        <button
                            type="button"
                            disabled={runningTask !== null}
                            onClick={() =>
                                runSchedulerTask(
                                    'generate_invoices',
                                    'Jalankan scheduler generate invoice bulanan (H-7) sekarang?',
                                )
                            }
                            className="w-full rounded-xl border border-slate-300 bg-white hover:bg-slate-100 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-slate-800 cursor-pointer"
                        >
                            {runningTask === 'generate_invoices' ? 'Menjalankan...' : 'Jalankan Generate Invoice'}
                        </button>
                    </div>

                    {manual_scheduler.can_run_network_tasks && (
                        <>
                            {/* 4. Isolate Overdue Subscriptions */}
                            <div className="flex flex-col justify-between rounded-xl border border-rose-200/80 bg-rose-50/30 p-4 gap-3">
                                <div className="space-y-1.5">
                                    <div className="flex items-center justify-between gap-2">
                                        <h4 className="text-xs font-bold text-slate-900">
                                            Isolir Pelanggan Jatuh Tempo
                                        </h4>
                                        <span className="rounded-md bg-rose-100 px-2 py-0.5 font-mono text-[10px] font-semibold text-rose-800">
                                            23:59 WIB / Tiap Jam
                                        </span>
                                    </div>
                                    <p className="text-[11px] text-slate-600">
                                        Tandai invoice lewat tempo sebagai Overdue &amp; isolir pelanggan auto-isolate
                                        yang melewati masa tenggang.
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    disabled={runningTask !== null}
                                    onClick={() =>
                                        runSchedulerTask(
                                            'isolate_overdue',
                                            'Jalankan scheduler isolir otomatis sekarang? Pelanggan yang melewati masa tenggang akan diisolir di MikroTik dan menerima notifikasi WA.',
                                        )
                                    }
                                    className="w-full rounded-xl border border-rose-300 bg-white hover:bg-rose-50 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-rose-700 cursor-pointer"
                                >
                                    {runningTask === 'isolate_overdue' ? 'Menjalankan...' : 'Jalankan Isolir Overdue'}
                                </button>
                            </div>

                            {/* 5. Sync PPPoE Usage & Remote IPs */}
                            <div className="flex flex-col justify-between rounded-xl border border-slate-200/80 bg-slate-50/50 p-4 gap-3">
                                <div className="space-y-1.5">
                                    <div className="flex items-center justify-between gap-2">
                                        <h4 className="text-xs font-bold text-slate-900">
                                            Sync Pemakaian &amp; IP PPPoE
                                        </h4>
                                        <span className="rounded-md bg-sky-50 px-2 py-0.5 font-mono text-[10px] font-semibold text-sky-700 ring-1 ring-sky-200">
                                            Tiap 5 menit
                                        </span>
                                    </div>
                                    <p className="text-[11px] text-slate-500">
                                        Ambil sesi PPPoE aktif, catat pemakaian bandwidth, dan tarik Remote Address
                                        (PPPoE IP) dari MikroTik.
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    disabled={runningTask !== null}
                                    onClick={() =>
                                        runSchedulerTask(
                                            'sync_pppoe_usage',
                                            'Jalankan sinkronisasi pemakaian & IP PPPoE dari semua router MikroTik aktif sekarang?',
                                        )
                                    }
                                    className="w-full rounded-xl border border-sky-300 bg-sky-50 hover:bg-sky-100 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-sky-800 cursor-pointer"
                                >
                                    {runningTask === 'sync_pppoe_usage' ? 'Menyinkronkan...' : 'Sync PPPoE Sekarang'}
                                </button>
                            </div>

                            {/* 6. Reconcile Pending MikroTik */}
                            <div className="flex flex-col justify-between rounded-xl border border-slate-200/80 bg-slate-50/50 p-4 gap-3">
                                <div className="space-y-1.5">
                                    <div className="flex items-center justify-between gap-2">
                                        <h4 className="text-xs font-bold text-slate-900">Reconcile Antrean MikroTik</h4>
                                        <span className="rounded-md bg-amber-50 px-2 py-0.5 font-mono text-[10px] font-semibold text-amber-800 ring-1 ring-amber-200">
                                            Tiap 2 menit
                                        </span>
                                    </div>
                                    <p className="text-[11px] text-slate-500">
                                        Sinkronkan ulang subscription yang provisioning MikroTik-nya masih pending atau
                                        gagal.
                                    </p>
                                    <p className="text-[11px] font-semibold text-amber-700">
                                        {manual_scheduler.pending_sync_count} antrean pending/failed
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    disabled={runningTask !== null}
                                    onClick={() =>
                                        runSchedulerTask(
                                            'reconcile_mikrotik',
                                            'Jalankan reconcile antrean MikroTik yang masih pending/failed sekarang?',
                                        )
                                    }
                                    className="w-full rounded-xl border border-amber-300 bg-amber-50 hover:bg-amber-100 disabled:opacity-60 disabled:cursor-not-allowed px-3 py-2 text-xs font-semibold text-amber-900 cursor-pointer"
                                >
                                    {runningTask === 'reconcile_mikrotik' ? 'Memproses...' : 'Reconcile Sekarang'}
                                </button>
                            </div>
                        </>
                    )}
                </div>
            </section>

            {/* Interactive Charts Row */}
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                {/* Monthly Revenue Chart */}
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                            <h3 className="text-sm font-semibold text-slate-900">Monthly Revenue</h3>
                            <p className="text-xs text-slate-500">Settled invoices by month (Asia/Jakarta)</p>
                        </div>
                        <div className="flex items-center gap-1.5">
                            <div className="inline-flex rounded-lg bg-slate-100 p-0.5 text-xs">
                                {(['net', 'gross'] as const).map((m) => (
                                    <button
                                        key={m}
                                        type="button"
                                        onClick={() => setRevMode(m)}
                                        className={`rounded-md px-2.5 py-1 font-medium capitalize cursor-pointer ${
                                            revMode === m ? 'bg-white text-indigo-700 shadow-xs' : 'text-slate-600'
                                        }`}
                                    >
                                        {m}
                                    </button>
                                ))}
                            </div>
                            <div className="inline-flex rounded-lg bg-slate-100 p-0.5 text-xs">
                                {([6, 12] as const).map((r) => (
                                    <button
                                        key={r}
                                        type="button"
                                        onClick={() => setRevRange(r)}
                                        className={`rounded-md px-2 py-1 font-medium cursor-pointer ${
                                            revRange === r ? 'bg-white text-indigo-700 shadow-xs' : 'text-slate-600'
                                        }`}
                                    >
                                        {r}M
                                    </button>
                                ))}
                            </div>
                        </div>
                    </div>

                    <div className="grid grid-cols-3 gap-2.5 text-xs">
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">{revRange}M Total</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{formatRp(revPeriodTotal)}</p>
                            <p className="text-[11px] text-slate-400">{revPeriodTx} tx</p>
                        </div>
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">This Month</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{formatRp(revThisMonth)}</p>
                            {revMomPct !== null && (
                                <p
                                    className={`text-[11px] font-semibold ${
                                        revMomPct >= 0 ? 'text-emerald-600' : 'text-rose-600'
                                    }`}
                                >
                                    {revMomPct >= 0 ? '+' : ''}
                                    {revMomPct.toFixed(1)}% MoM
                                </p>
                            )}
                        </div>
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">Monthly Avg</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{formatRp(revAvg)}</p>
                            <p className="text-[11px] text-slate-400">Peak: {revPeak?.label ?? '-'}</p>
                        </div>
                    </div>

                    <div className="relative pt-6">
                        {hoveredRev && (
                            <div className="absolute right-2 top-0 z-10 rounded-xl bg-slate-900 px-3 py-2 text-[11px] text-white shadow-lg">
                                <p className="font-semibold">{hoveredRev.label}</p>
                                <p>Net: {formatRp(hoveredRev.net)}</p>
                                <p>
                                    Gross: {formatRp(hoveredRev.gross)} · Fee: {formatRp(hoveredRev.fee)}
                                </p>
                                <p className="text-slate-400">{hoveredRev.tx_count} transactions</p>
                            </div>
                        )}
                        <div className="flex items-end gap-2 h-44 border-b border-slate-200 pb-2">
                            {revSlice.map((p) => {
                                const val = revMode === 'net' ? p.net : p.gross;
                                const pct = Math.max(val > 0 ? 6 : 2, Math.round((val / revMax) * 100));
                                return (
                                    <div
                                        key={p.key}
                                        onMouseEnter={() => setHoveredRev(p)}
                                        onMouseLeave={() => setHoveredRev(null)}
                                        className="flex-1 flex flex-col items-center justify-end h-full group cursor-pointer"
                                    >
                                        <span className="text-[10px] font-mono text-slate-400 mb-1 opacity-0 group-hover:opacity-100 transition-opacity">
                                            {compactRp(val)}
                                        </span>
                                        <div
                                            style={{ height: `${pct}%` }}
                                            className="w-full max-w-[36px] rounded-t-lg bg-gradient-to-t from-indigo-600 to-indigo-400 group-hover:from-indigo-700 group-hover:to-indigo-500 transition-all"
                                        />
                                    </div>
                                );
                            })}
                        </div>
                        <div className="mt-1.5 flex items-center gap-2 text-[10px] font-mono text-slate-500">
                            {revSlice.map((p) => (
                                <div key={p.key} className="flex-1 text-center truncate">
                                    {p.label}
                                </div>
                            ))}
                        </div>
                    </div>
                </div>

                {/* New Customers Monthly Growth Chart */}
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-4">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div>
                            <h3 className="text-sm font-semibold text-slate-900">New Customers Growth</h3>
                            <p className="text-xs text-slate-500">
                                Total registered: <span className="font-semibold">{metrics.total_customers}</span>
                            </p>
                        </div>
                        <div className="inline-flex rounded-lg bg-slate-100 p-0.5 text-xs">
                            {([6, 12] as const).map((r) => (
                                <button
                                    key={r}
                                    type="button"
                                    onClick={() => setCustRange(r)}
                                    className={`rounded-md px-2.5 py-1 font-medium cursor-pointer ${
                                        custRange === r ? 'bg-white text-indigo-700 shadow-xs' : 'text-slate-600'
                                    }`}
                                >
                                    {r}M
                                </button>
                            ))}
                        </div>
                    </div>

                    <div className="grid grid-cols-3 gap-2.5 text-xs">
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">{custRange}M New</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{custPeriodTotal}</p>
                            <p className="text-[11px] text-slate-400">of {metrics.total_customers} total</p>
                        </div>
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">This Month</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{custThisMonth}</p>
                            <p
                                className={`text-[11px] font-semibold ${
                                    custDiff >= 0 ? 'text-emerald-600' : 'text-rose-600'
                                }`}
                            >
                                {custDiff >= 0 ? '+' : ''}
                                {custDiff} vs last mo
                            </p>
                        </div>
                        <div className="rounded-xl bg-slate-50 p-3">
                            <p className="text-slate-500">Monthly Avg</p>
                            <p className="mt-0.5 font-bold text-slate-900 tabular-nums">{custAvg.toFixed(1)}</p>
                            <p className="text-[11px] text-slate-400">Peak: {custPeak?.label ?? '-'}</p>
                        </div>
                    </div>

                    <div className="relative pt-6">
                        {hoveredCust && (
                            <div className="absolute right-2 top-0 z-10 rounded-xl bg-slate-900 px-3 py-2 text-[11px] text-white shadow-lg">
                                <p className="font-semibold">{hoveredCust.label}</p>
                                <p>{hoveredCust.count} new customer(s)</p>
                            </div>
                        )}
                        <div className="flex items-end gap-2 h-44 border-b border-slate-200 pb-2">
                            {custSlice.map((p) => {
                                const pct = Math.max(p.count > 0 ? 10 : 3, Math.round((p.count / custMax) * 100));
                                return (
                                    <div
                                        key={p.key}
                                        onMouseEnter={() => setHoveredCust(p)}
                                        onMouseLeave={() => setHoveredCust(null)}
                                        className="flex-1 flex flex-col items-center justify-end h-full group cursor-pointer"
                                    >
                                        <span className="text-[10px] font-semibold text-slate-600 mb-1">{p.count}</span>
                                        <div
                                            style={{ height: `${pct}%` }}
                                            className="w-full max-w-[36px] rounded-t-lg bg-gradient-to-t from-emerald-600 to-teal-400 group-hover:from-emerald-700 group-hover:to-teal-500 transition-all"
                                        />
                                    </div>
                                );
                            })}
                        </div>
                        <div className="mt-1.5 flex items-center gap-2 text-[10px] font-mono text-slate-500">
                            {custSlice.map((p) => (
                                <div key={p.key} className="flex-1 text-center truncate">
                                    {p.label}
                                </div>
                            ))}
                        </div>
                    </div>
                </div>
            </div>

            {/* Bottom Row: Recent Invoices & Quick Shortcuts */}
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                <div className="lg:col-span-2 rounded-2xl bg-white border border-slate-200/80 shadow-sm overflow-hidden">
                    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-100 px-5 py-4">
                        <h3 className="text-sm font-semibold text-slate-900">Recent Invoices</h3>
                        <div className="flex flex-wrap items-center gap-2">
                            <input
                                type="search"
                                value={invoiceSearch}
                                onChange={(e) => setInvoiceSearch(e.target.value)}
                                placeholder="Filter invoice or customer..."
                                className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-900"
                            />
                            <select
                                value={invoiceStatus}
                                onChange={(e) => setInvoiceStatus(e.target.value)}
                                className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800"
                            >
                                <option value="">All Status</option>
                                <option value="unpaid">Unpaid</option>
                                <option value="overdue">Overdue</option>
                                <option value="paid">Paid</option>
                                <option value="cancelled">Cancelled</option>
                            </select>
                            <Link
                                href="/admin/invoices"
                                className="text-xs font-semibold text-indigo-600 hover:underline whitespace-nowrap"
                            >
                                View all →
                            </Link>
                        </div>
                    </div>
                    <div className="overflow-x-auto">
                        <table className="min-w-full divide-y divide-slate-100 text-sm">
                            <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                                <tr>
                                    <SortableTh
                                        label="Invoice"
                                        sortKey="invoice_number"
                                        activeKey={invSortKey}
                                        direction={invSortDir}
                                        onSort={toggleInvSort}
                                        className="px-4 py-3"
                                    />
                                    <SortableTh
                                        label="Customer"
                                        sortKey="customer_name"
                                        activeKey={invSortKey}
                                        direction={invSortDir}
                                        onSort={toggleInvSort}
                                        className="px-4 py-3"
                                    />
                                    <SortableTh
                                        label="Total"
                                        sortKey="total_amount"
                                        activeKey={invSortKey}
                                        direction={invSortDir}
                                        onSort={toggleInvSort}
                                        className="px-4 py-3"
                                    />
                                    <SortableTh
                                        label="Status"
                                        sortKey="status"
                                        activeKey={invSortKey}
                                        direction={invSortDir}
                                        onSort={toggleInvSort}
                                        className="px-4 py-3"
                                    />
                                    <th className="px-4 py-3 text-right">Action</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                {sortedRecentInvoices.map((inv) => (
                                    <tr key={inv.id} className="hover:bg-slate-50/70">
                                        <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                                            {inv.invoice_number}
                                            <p className="text-[11px] font-normal text-slate-400">Due {inv.due_date}</p>
                                        </td>
                                        <td className="px-4 py-3">
                                            <p className="text-xs font-semibold text-slate-900">{inv.customer_name}</p>
                                            <p className="text-[11px] font-mono text-slate-500">{inv.customer_code}</p>
                                        </td>
                                        <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                                            {formatRp(Number(inv.total_amount))}
                                        </td>
                                        <td className="px-4 py-3">
                                            <StatusBadge status={inv.status} />
                                        </td>
                                        <td className="px-4 py-3 text-right space-x-2">
                                            <button
                                                type="button"
                                                onClick={() => copyPaymentLink(inv.smart_payment_url)}
                                                className="text-xs font-medium text-indigo-600 hover:underline cursor-pointer"
                                            >
                                                Copy Link
                                            </button>
                                            <Link
                                                href={`/admin/invoices/${inv.id}`}
                                                className="text-xs font-medium text-slate-700 hover:text-indigo-600 hover:underline"
                                            >
                                                Details
                                            </Link>
                                        </td>
                                    </tr>
                                ))}
                                {sortedRecentInvoices.length === 0 && (
                                    <tr>
                                        <td colSpan={5} className="px-4 py-8 text-center text-xs text-slate-500">
                                            {recent_invoices.length === 0
                                                ? 'No invoices generated yet.'
                                                : 'No recent invoices match your filter.'}
                                        </td>
                                    </tr>
                                )}
                            </tbody>
                        </table>
                    </div>
                </div>

                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-3">
                    <h3 className="text-sm font-semibold text-slate-900">Quick Shortcuts</h3>
                    <div className="space-y-2">
                        {[
                            {
                                label: 'Register Customer & Subscription',
                                href: '/admin/customers',
                                desc: 'Onboard new PPPoE client',
                            },
                            {
                                label: 'Finance & Cashbook Ledger',
                                href: '/admin/finance',
                                desc: 'Export XLSX & audit payments',
                            },
                            {
                                label: 'MikroTik PPPoE Live Manager',
                                href: '/admin/mikrotik/pppoe',
                                desc: 'Sessions, secrets & profiles',
                            },
                            {
                                label: 'WhatsApp Broadcast',
                                href: '/admin/whatsapp/broadcast',
                                desc: 'Send announcements to clients',
                            },
                            {
                                label: 'System Health & Workers',
                                href: '/admin/monitoring',
                                desc: 'Check CPU, RAM, queues & cron',
                            },
                        ].map((s) => (
                            <Link
                                key={s.href}
                                href={s.href}
                                className="block rounded-xl border border-slate-200/80 p-3 hover:border-indigo-300 hover:bg-indigo-50/40 transition-colors"
                            >
                                <p className="text-xs font-semibold text-slate-900">{s.label}</p>
                                <p className="text-[11px] text-slate-500">{s.desc}</p>
                            </Link>
                        ))}
                    </div>
                </div>
            </div>
        </AppLayout>
    );
}
