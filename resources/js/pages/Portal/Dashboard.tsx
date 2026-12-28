import { Link } from '@inertiajs/react';
import { useMemo, useState } from 'react';
import EmptyState from '../../components/EmptyState';
import { SortableTh, useClientSort } from '../../components/SortableTable';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';

type SubscriptionSummary = {
    id: number;
    service_username: string;
    static_ip_address: string | null;
    package_name: string;
    download_mbps: number;
    upload_mbps: number;
    monthly_price: string;
    tax_percent: string;
    router_name: string;
    router_reachable: boolean;
    status: string;
    mikrotik_sync_status: string;
    next_billing_date: string;
    month_rx_bytes: number;
    month_tx_bytes: number;
    month_total_bytes: number;
};

type InvoiceSummary = {
    id: number;
    invoice_number: string;
    billing_period_start: string;
    billing_period_end: string;
    total_amount: string;
    status: string;
    due_date: string;
    paid_at: string | null;
};

type TicketRow = {
    id: number;
    ticket_number: string;
    subject: string;
    status: string;
    priority: string;
    updated_at: string;
};

type PortalDashboardProps = {
    customer: {
        id: number;
        customer_code: string;
        full_name: string;
        phone_whatsapp: string;
        email: string | null;
        installation_address: string;
    } | null;
    subscriptions: SubscriptionSummary[];
    recent_invoices: InvoiceSummary[];
    active_invoice: InvoiceSummary | null;
    recent_tickets: TicketRow[];
    open_tickets_count: number;
    unpaid_total: number;
    paid_count: number;
    total_month_bytes: number;
    company: {
        company_name: string;
        company_phone: string | null;
        company_address: string | null;
    };
};

function formatBytes(bytes: number): string {
    if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
    if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
    return `${bytes} B`;
}

function waHref(phone: string | null): string | null {
    if (!phone) return null;
    const digits = phone.replace(/\D/g, '');
    if (!digits) return null;
    const intl = digits.startsWith('0') ? `62${digits.slice(1)}` : digits;
    return `https://wa.me/${intl}`;
}

const PORTAL_INVOICE_SORT_ACCESSORS = {
    invoice_number: (inv: InvoiceSummary) => inv.invoice_number,
    period: (inv: InvoiceSummary) => inv.billing_period_start,
    due_date: (inv: InvoiceSummary) => inv.due_date,
    total_amount: (inv: InvoiceSummary) => Number.parseFloat(inv.total_amount || '0'),
    status: (inv: InvoiceSummary) => inv.status,
};

export default function PortalDashboard({
    customer,
    subscriptions,
    recent_invoices,
    active_invoice,
    recent_tickets,
    open_tickets_count,
    unpaid_total,
    paid_count,
    total_month_bytes,
    company,
}: PortalDashboardProps) {
    const [invoiceSearch, setInvoiceSearch] = useState('');
    const [invoiceStatus, setInvoiceStatus] = useState('');

    const filteredInvoices = useMemo(() => {
        const q = invoiceSearch.trim().toLowerCase();
        return recent_invoices.filter((inv) => {
            if (invoiceStatus && inv.status !== invoiceStatus) return false;
            if (!q) return true;
            return (
                inv.invoice_number.toLowerCase().includes(q) ||
                inv.billing_period_start.includes(q) ||
                inv.due_date.includes(q)
            );
        });
    }, [recent_invoices, invoiceSearch, invoiceStatus]);

    const {
        sortedItems: sortedInvoices,
        sortKey: invSortKey,
        sortDir: invSortDir,
        toggleSort: toggleInvSort,
    } = useClientSort(filteredInvoices, PORTAL_INVOICE_SORT_ACCESSORS);
    const primaryStatus = subscriptions[0]?.status ?? 'pending_installation';
    const supportWa = waHref(company.company_phone);

    return (
        <AppLayout title="Customer Portal">
            {/* Dark Welcome Hero Banner */}
            <div className="rounded-2xl bg-slate-900 text-white p-6 sm:p-7 shadow-lg flex flex-col lg:flex-row lg:items-center justify-between gap-5">
                <div className="space-y-2">
                    <div className="flex flex-wrap items-center gap-2">
                        <span className="rounded-full bg-indigo-500/20 border border-indigo-400/30 px-2.5 py-0.5 text-[11px] font-semibold text-indigo-300">
                            {company.company_name}
                        </span>
                        {customer && (
                            <span className="rounded-full bg-slate-800 border border-slate-700 px-2.5 py-0.5 font-mono text-[11px] text-slate-300">
                                ID: {customer.customer_code}
                            </span>
                        )}
                    </div>
                    <h2 className="text-xl sm:text-2xl font-bold tracking-tight">
                        Welcome back, {customer ? customer.full_name : 'Valued Customer'}
                    </h2>
                    <p className="text-xs sm:text-sm text-slate-400">
                        Manage your internet service, pay monthly invoices via QRIS, and track support requests.
                    </p>
                </div>
                <div className="flex flex-wrap items-center gap-2 shrink-0">
                    <Link
                        href="/portal/invoices"
                        className="rounded-xl bg-white/10 hover:bg-white/20 px-3.5 py-2 text-xs font-semibold text-white transition-colors"
                    >
                        All Invoices
                    </Link>
                    <Link
                        href="/portal/tickets"
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-500 px-3.5 py-2 text-xs font-semibold text-white transition-colors"
                    >
                        Report Issue / Tickets
                    </Link>
                    {supportWa && (
                        <a
                            href={supportWa}
                            target="_blank"
                            rel="noreferrer"
                            className="rounded-xl bg-emerald-600 hover:bg-emerald-500 px-3.5 py-2 text-xs font-semibold text-white transition-colors"
                        >
                            WhatsApp Support
                        </a>
                    )}
                </div>
            </div>

            {/* Priority Unpaid / Overdue Callout Banner */}
            {active_invoice && (
                <div
                    className={`rounded-2xl p-5 sm:p-6 text-white shadow-md flex flex-col sm:flex-row sm:items-center justify-between gap-4 ${
                        active_invoice.status === 'overdue'
                            ? 'bg-gradient-to-r from-rose-600 to-orange-500'
                            : 'bg-gradient-to-r from-indigo-600 to-violet-600'
                    }`}
                >
                    <div className="space-y-1">
                        <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wide text-white/90">
                            <span className="h-2 w-2 rounded-full bg-white animate-pulse" />
                            {active_invoice.status === 'overdue'
                                ? 'Overdue Invoice — Action Needed'
                                : 'Upcoming Invoice Ready to Pay'}
                        </div>
                        <p className="text-lg sm:text-xl font-bold font-mono">
                            Rp {Number(active_invoice.total_amount).toLocaleString('id-ID')}
                        </p>
                        <p className="text-xs text-white/85">
                            {active_invoice.invoice_number} · Period {active_invoice.billing_period_start} –{' '}
                            {active_invoice.billing_period_end} · Due {active_invoice.due_date}
                        </p>
                    </div>
                    <div className="flex flex-wrap items-center gap-2 shrink-0">
                        <Link
                            href={`/portal/invoices/${active_invoice.id}`}
                            className="rounded-xl bg-white text-slate-900 hover:bg-slate-100 px-4 py-2 text-xs font-bold shadow-xs"
                        >
                            Pay Now &amp; View QRIS
                        </Link>
                        <a
                            href={`/portal/invoices/${active_invoice.id}/download`}
                            className="rounded-xl bg-white/15 hover:bg-white/25 px-3.5 py-2 text-xs font-semibold text-white"
                        >
                            PDF
                        </a>
                    </div>
                </div>
            )}

            {/* 4 Portal KPI Cards */}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <p className="text-xs font-medium text-slate-500">Service Status</p>
                    <div className="mt-2">
                        <StatusBadge status={primaryStatus} />
                    </div>
                    <p className="mt-2 text-xs text-slate-500">{subscriptions.length} active plan(s)</p>
                </div>
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <p className="text-xs font-medium text-slate-500">Open Balance</p>
                    <p className="mt-1.5 text-xl font-bold font-mono text-slate-900">
                        Rp {Math.round(unpaid_total).toLocaleString('id-ID')}
                    </p>
                    <p className="mt-1 text-xs text-emerald-700 font-medium">{paid_count} paid invoice(s)</p>
                </div>
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <p className="text-xs font-medium text-slate-500">Monthly Data Usage</p>
                    <p className="mt-1.5 text-xl font-bold font-mono text-indigo-700">
                        {formatBytes(total_month_bytes)}
                    </p>
                    <p className="mt-1 text-xs text-slate-500">Current calendar month</p>
                </div>
                <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm">
                    <p className="text-xs font-medium text-slate-500">Support Tickets</p>
                    <p className="mt-1.5 text-xl font-bold text-slate-900">{open_tickets_count} Open</p>
                    <Link
                        href="/portal/tickets"
                        className="mt-1 inline-block text-xs font-semibold text-indigo-600 hover:underline"
                    >
                        Open Support Desk →
                    </Link>
                </div>
            </div>

            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                {/* Left 2 cols: Rich Service Cards */}
                <div className="lg:col-span-2 space-y-4">
                    <h3 className="text-sm font-semibold text-slate-900">Your Internet Services</h3>
                    {subscriptions.length === 0 ? (
                        <EmptyState
                            title="No Active Subscriptions"
                            description="Contact billing support if your PPPoE service has not been linked to your portal account."
                        />
                    ) : (
                        subscriptions.map((sub) => (
                            <div
                                key={sub.id}
                                className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-4"
                            >
                                <div className="flex flex-wrap items-start justify-between gap-3">
                                    <div>
                                        <div className="flex flex-wrap items-center gap-2">
                                            <h4 className="text-base font-bold text-slate-900">{sub.package_name}</h4>
                                            <span className="rounded-full bg-indigo-50 px-2.5 py-0.5 text-[11px] font-semibold text-indigo-700">
                                                ↓ {sub.download_mbps}M / ↑ {sub.upload_mbps}M
                                            </span>
                                            <span className="rounded-full bg-slate-100 px-2 py-0.5 text-[11px] font-medium text-slate-600">
                                                PPPoE
                                            </span>
                                        </div>
                                        <p className="mt-1 text-xs text-slate-500 flex items-center gap-1.5">
                                            <span
                                                className={`h-2 w-2 rounded-full ${
                                                    sub.router_reachable ? 'bg-emerald-500' : 'bg-amber-400'
                                                }`}
                                            />
                                            POP Router: {sub.router_name}
                                        </p>
                                    </div>
                                    <StatusBadge status={sub.status} />
                                </div>

                                <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs">
                                    <div className="rounded-xl bg-slate-50 p-3">
                                        <p className="text-slate-500">PPPoE Username</p>
                                        <p className="mt-0.5 font-mono font-semibold text-slate-900 truncate">
                                            {sub.service_username}
                                        </p>
                                    </div>
                                    <div className="rounded-xl bg-slate-50 p-3">
                                        <p className="text-slate-500">Static IP</p>
                                        <p className="mt-0.5 font-mono font-semibold text-slate-900">
                                            {sub.static_ip_address ?? 'Dynamic'}
                                        </p>
                                    </div>
                                    <div className="rounded-xl bg-slate-50 p-3">
                                        <p className="text-slate-500">Active Until</p>
                                        <p className="mt-0.5 font-mono font-semibold text-slate-900">
                                            {sub.next_billing_date}
                                        </p>
                                    </div>
                                    <div className="rounded-xl bg-slate-50 p-3">
                                        <p className="text-slate-500">Monthly Rate</p>
                                        <p className="mt-0.5 font-mono font-semibold text-slate-900">
                                            Rp {Number(sub.monthly_price).toLocaleString('id-ID')}
                                        </p>
                                    </div>
                                </div>

                                <div className="rounded-xl bg-indigo-50/60 border border-indigo-100 px-4 py-2.5 flex flex-wrap items-center justify-between gap-2 text-xs">
                                    <span className="font-semibold text-indigo-900">This Month Traffic</span>
                                    <div className="flex flex-wrap items-center gap-4 font-mono text-indigo-800">
                                        <span>↓ {formatBytes(sub.month_rx_bytes)}</span>
                                        <span>↑ {formatBytes(sub.month_tx_bytes)}</span>
                                        <span className="font-bold">Total: {formatBytes(sub.month_total_bytes)}</span>
                                    </div>
                                </div>

                                {sub.mikrotik_sync_status !== 'synced' && (
                                    <div className="rounded-xl bg-amber-50 border border-amber-200 px-3.5 py-2 text-xs text-amber-800">
                                        Router provisioning status:{' '}
                                        <span className="font-semibold uppercase">{sub.mikrotik_sync_status}</span>.
                                        Automatic sync is queued.
                                    </div>
                                )}
                            </div>
                        ))
                    )}
                </div>

                {/* Right Sidebar Widgets */}
                <div className="space-y-4">
                    <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-3">
                        <div className="flex items-center justify-between">
                            <h3 className="text-sm font-semibold text-slate-900">Recent Tickets</h3>
                            <Link
                                href="/portal/tickets"
                                className="text-xs font-semibold text-indigo-600 hover:underline"
                            >
                                + Create Ticket
                            </Link>
                        </div>
                        <div className="space-y-2">
                            {recent_tickets.map((t) => (
                                <Link
                                    key={t.id}
                                    href={`/portal/tickets/${t.id}`}
                                    className="block rounded-xl border border-slate-200/80 p-3 hover:border-indigo-300 transition-colors"
                                >
                                    <div className="flex items-center justify-between gap-2">
                                        <span className="font-mono text-[11px] text-slate-500">{t.ticket_number}</span>
                                        <StatusBadge status={t.status} />
                                    </div>
                                    <p className="mt-1 text-xs font-semibold text-slate-900 truncate">{t.subject}</p>
                                </Link>
                            ))}
                            {recent_tickets.length === 0 && (
                                <p className="text-xs text-slate-500 py-2">No support tickets submitted yet.</p>
                            )}
                        </div>
                    </div>

                    <div className="rounded-2xl bg-white border border-slate-200/80 p-5 shadow-sm space-y-3 text-xs">
                        <div className="flex items-center justify-between">
                            <h3 className="text-sm font-semibold text-slate-900">Account &amp; ISP Support</h3>
                            <Link href="/portal/account" className="font-semibold text-indigo-600 hover:underline">
                                Manage Account
                            </Link>
                        </div>
                        {customer && (
                            <div className="space-y-1 text-slate-600">
                                <p className="font-semibold text-slate-900">{customer.full_name}</p>
                                <p>{customer.installation_address}</p>
                                <p className="font-mono">{customer.phone_whatsapp}</p>
                            </div>
                        )}
                        <div className="border-t border-slate-100 pt-3 space-y-1 text-slate-600">
                            <p className="font-semibold text-slate-800">{company.company_name}</p>
                            {company.company_address && <p>{company.company_address}</p>}
                            {company.company_phone && <p className="font-mono">CS: {company.company_phone}</p>}
                        </div>
                    </div>
                </div>
            </div>

            {/* Full Billing History Table */}
            <div className="rounded-2xl bg-white border border-slate-200/80 shadow-sm overflow-hidden">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-100 px-5 py-4">
                    <h3 className="text-sm font-semibold text-slate-900">Billing History</h3>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            type="search"
                            value={invoiceSearch}
                            onChange={(e) => setInvoiceSearch(e.target.value)}
                            placeholder="Filter invoice # or date..."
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
                            href="/portal/invoices"
                            className="text-xs font-semibold text-indigo-600 hover:underline whitespace-nowrap"
                        >
                            View All Invoices →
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
                                    label="Period"
                                    sortKey="period"
                                    activeKey={invSortKey}
                                    direction={invSortDir}
                                    onSort={toggleInvSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Due Date"
                                    sortKey="due_date"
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
                                <th className="px-4 py-3 text-right">Actions</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedInvoices.map((inv) => (
                                <tr key={inv.id} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                                        {inv.invoice_number}
                                    </td>
                                    <td className="px-4 py-3 text-xs text-slate-600">
                                        {inv.billing_period_start} – {inv.billing_period_end}
                                    </td>
                                    <td className="px-4 py-3 font-mono text-xs text-slate-600">{inv.due_date}</td>
                                    <td className="px-4 py-3 font-mono text-xs font-semibold text-slate-900">
                                        Rp {Number(inv.total_amount).toLocaleString('id-ID')}
                                    </td>
                                    <td className="px-4 py-3">
                                        <StatusBadge status={inv.status} />
                                    </td>
                                    <td className="px-4 py-3 text-right space-x-2">
                                        <a
                                            href={`/portal/invoices/${inv.id}/download`}
                                            className="text-xs font-medium text-slate-600 hover:text-indigo-600 hover:underline"
                                        >
                                            PDF
                                        </a>
                                        <Link
                                            href={`/portal/invoices/${inv.id}/print`}
                                            className="text-xs font-medium text-slate-600 hover:text-indigo-600 hover:underline"
                                        >
                                            Print
                                        </Link>
                                        <Link
                                            href={`/portal/invoices/${inv.id}`}
                                            className="inline-flex rounded-lg bg-indigo-600 hover:bg-indigo-700 px-2.5 py-1 text-xs font-semibold text-white"
                                        >
                                            {inv.status === 'paid' ? 'Details' : 'Pay / QRIS'}
                                        </Link>
                                    </td>
                                </tr>
                            ))}
                            {sortedInvoices.length === 0 && (
                                <tr>
                                    <td colSpan={6} className="px-4 py-8 text-center text-xs text-slate-500">
                                        {recent_invoices.length === 0
                                            ? 'No invoices found yet.'
                                            : 'No invoices match your filter.'}
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            </div>
        </AppLayout>
    );
}
