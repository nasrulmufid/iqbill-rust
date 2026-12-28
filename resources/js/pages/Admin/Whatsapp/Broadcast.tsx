import { Link, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useRef, useState } from 'react';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type BroadcastRow = {
    id: number;
    title: string | null;
    target_segment: string;
    total_recipients: number;
    sent_count: number;
    failed_count: number;
    status: string;
    created_at: string;
};

type RecipientCandidate = {
    id: number;
    customer_code: string;
    full_name: string;
    phone_whatsapp: string;
    status: string;
    router_id: number | null;
    package_id: number | null;
    package_name: string | null;
    has_unpaid: boolean;
};

type DeliveryLogRow = {
    id: number;
    customer_name: string;
    recipient_phone: string;
    delivery_status: string;
    gateway_response: string | null;
    created_at: string | null;
};

type Props = {
    broadcasts: BroadcastRow[];
    routers?: { id: number; name: string }[];
    packages?: { id: number; name: string }[];
    templates?: { key: string; label: string; body_template: string }[];
    customers?: RecipientCandidate[];
    company_name?: string;
    gowa_configured?: boolean;
};

function renderBubble(raw: string, companyName: string, sampleName: string): string {
    return raw
        .replaceAll('{company_name}', companyName)
        .replaceAll('{customer_name}', sampleName)
        .replaceAll('{customer_code}', 'IQ-2612001')
        .replaceAll('{package}', 'Home Fiber 20M')
        .replaceAll('{pppoe_username}', 'pelanggan01')
        .replaceAll('&', '&amp;')
        .replaceAll('<', '&lt;')
        .replaceAll('>', '&gt;')
        .replace(/\*([^*]+)\*/g, '<strong>$1</strong>')
        .replace(/_([^_]+)_/g, '<em>$1</em>')
        .replace(/~([^~]+)~/g, '<del>$1</del>')
        .replace(/`([^`]+)`/g, '<code class="rounded bg-black/10 px-1 font-mono text-[11px]">$1</code>')
        .replaceAll('\n', '<br />');
}

const BROADCAST_SORT_ACCESSORS = {
    title: (b: BroadcastRow) => b.title ?? `Broadcast #${b.id}`,
    segment: (b: BroadcastRow) => b.target_segment,
    progress: (b: BroadcastRow) => b.sent_count,
    status: (b: BroadcastRow) => b.status,
    created_at: (b: BroadcastRow) => b.created_at,
};

const DELIVERY_LOG_SORT_ACCESSORS = {
    customer: (r: DeliveryLogRow) => r.customer_name,
    phone: (r: DeliveryLogRow) => r.recipient_phone,
    status: (r: DeliveryLogRow) => r.delivery_status,
    response: (r: DeliveryLogRow) => r.gateway_response,
};

export default function WhatsappBroadcast({
    broadcasts,
    routers = [],
    packages = [],
    templates = [],
    customers = [],
    company_name = 'IQ Bill',
    gowa_configured = true,
}: Props) {
    const textareaRef = useRef<HTMLTextAreaElement>(null);
    const [recipientSearch, setRecipientSearch] = useState('');
    const [selectedIds, setSelectedIds] = useState<number[]>(() => {
        const params = new URLSearchParams(window.location.search);
        return params
            .getAll('customer_ids[]')
            .map((v) => Number(v))
            .filter((n) => !Number.isNaN(n) && n > 0);
    });
    const [logModalBc, setLogModalBc] = useState<BroadcastRow | null>(null);
    const [deliveryLogs, setDeliveryLogs] = useState<DeliveryLogRow[]>([]);
    const [loadingLogs, setLoadingLogs] = useState(false);
    const [historySearch, setHistorySearch] = useState('');
    const [historyStatus, setHistoryStatus] = useState('');
    const [logSearch, setLogSearch] = useState('');
    const [logStatus, setLogStatus] = useState('');

    const filteredBroadcasts = useMemo(() => {
        const q = historySearch.trim().toLowerCase();
        return broadcasts.filter((b) => {
            if (historyStatus && b.status !== historyStatus) return false;
            if (!q) return true;
            return (
                (b.title ?? `Broadcast #${b.id}`).toLowerCase().includes(q) ||
                b.target_segment.toLowerCase().includes(q) ||
                b.status.toLowerCase().includes(q)
            );
        });
    }, [broadcasts, historySearch, historyStatus]);

    const {
        sortedItems: sortedBroadcasts,
        sortKey: bcSortKey,
        sortDir: bcSortDir,
        toggleSort: toggleBcSort,
    } = useClientSort(filteredBroadcasts, BROADCAST_SORT_ACCESSORS);

    const filteredDeliveryLogs = useMemo(() => {
        const q = logSearch.trim().toLowerCase();
        return deliveryLogs.filter((row) => {
            if (logStatus && row.delivery_status !== logStatus) return false;
            if (!q) return true;
            return (
                row.customer_name.toLowerCase().includes(q) ||
                row.recipient_phone.toLowerCase().includes(q) ||
                (row.gateway_response ?? '').toLowerCase().includes(q)
            );
        });
    }, [deliveryLogs, logSearch, logStatus]);

    const {
        sortedItems: sortedDeliveryLogs,
        sortKey: logSortKey,
        sortDir: logSortDir,
        toggleSort: toggleLogSort,
    } = useClientSort(filteredDeliveryLogs, DELIVERY_LOG_SORT_ACCESSORS);

    const form = useForm({
        title: '',
        target_segment: selectedIds.length > 0 ? 'manual' : 'active',
        router_id: '' as string,
        package_id: '' as string,
        message_body: 'Halo *{customer_name}*,\n\nInformasi layanan dari *{company_name}*...',
    });

    const filteredCandidates = useMemo(() => {
        const term = recipientSearch.trim().toLowerCase();
        return customers.filter((c) => {
            if (form.data.router_id && c.router_id !== Number(form.data.router_id)) return false;
            if (form.data.package_id && c.package_id !== Number(form.data.package_id)) return false;
            if (form.data.target_segment === 'active' && c.status !== 'active') return false;
            if (form.data.target_segment === 'isolated' && c.status !== 'isolated') return false;
            if (form.data.target_segment === 'pending_installation' && c.status !== 'pending_installation')
                return false;
            if (form.data.target_segment === 'suspended' && c.status !== 'suspended') return false;
            if (form.data.target_segment === 'unpaid_invoice' && !c.has_unpaid) return false;
            if (
                term &&
                !c.full_name.toLowerCase().includes(term) &&
                !c.customer_code.toLowerCase().includes(term) &&
                !c.phone_whatsapp.includes(term)
            ) {
                return false;
            }
            return true;
        });
    }, [customers, recipientSearch, form.data.router_id, form.data.package_id, form.data.target_segment]);

    const effectiveRecipientsCount =
        form.data.target_segment === 'manual' ? selectedIds.length : filteredCandidates.length;

    const toggleRecipient = (id: number) => {
        if (form.data.target_segment !== 'manual') {
            form.setData('target_segment', 'manual');
        }
        setSelectedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
    };

    const insertAtCursor = (snippet: string) => {
        const el = textareaRef.current;
        if (!el) {
            form.setData('message_body', `${form.data.message_body}${snippet}`);
            return;
        }
        const s = el.selectionStart;
        const e = el.selectionEnd;
        const v = form.data.message_body;
        form.setData('message_body', `${v.slice(0, s)}${snippet}${v.slice(e)}`);
    };

    const wrapSelection = (marker: string) => {
        const el = textareaRef.current;
        if (!el) return;
        const s = el.selectionStart;
        const e = el.selectionEnd;
        const v = form.data.message_body;
        const sel = v.slice(s, e) || 'text';
        form.setData('message_body', `${v.slice(0, s)}${marker}${sel}${marker}${v.slice(e)}`);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((d) => ({
            title: d.title,
            target_segment: d.target_segment,
            message_body: d.message_body,
            router_id: d.router_id ? Number(d.router_id) : null,
            package_id: d.package_id ? Number(d.package_id) : null,
            customer_ids: d.target_segment === 'manual' ? selectedIds : [],
        }));
        form.post('/admin/whatsapp/broadcast', {
            onSuccess: () => form.reset('title'),
        });
    };

    const openLogs = (bc: BroadcastRow) => {
        setLogModalBc(bc);
        setLoadingLogs(true);
        setDeliveryLogs([]);
        void fetch(`/admin/whatsapp/broadcast/${bc.id}/logs`, {
            headers: { Accept: 'application/json' },
        })
            .then((r) => (r.ok ? r.json() : []))
            .then((rows: DeliveryLogRow[]) => setDeliveryLogs(rows))
            .finally(() => setLoadingLogs(false));
    };

    const sampleName = filteredCandidates[0]?.full_name ?? 'Budi Santoso';

    return (
        <AppLayout
            title="Bulk WhatsApp Broadcast"
            subtitle="Send targeted announcements, maintenance notices, or billing reminders via Go-WhatsApp."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/admin/customers"
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3.5 py-2 text-xs font-semibold text-slate-700"
                    >
                        Customers List
                    </Link>
                    <Link
                        href="/admin/whatsapp/templates"
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3.5 py-2 text-xs font-semibold text-slate-700"
                    >
                        Message Templates
                    </Link>
                    <Link
                        href="/admin/whatsapp/device"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-3.5 py-2 text-xs font-semibold text-white"
                    >
                        Go-WhatsApp Device
                    </Link>
                </div>
            }
        >
            {!gowa_configured && (
                <div className="rounded-2xl border border-amber-200 bg-amber-50 px-5 py-4 text-sm text-amber-900 flex flex-wrap items-center justify-between gap-3">
                    <div>
                        <p className="font-semibold">Go-WhatsApp gateway is not configured yet</p>
                        <p className="text-xs text-amber-800">
                            Broadcast messages will fail until your GOWA Base URL and device are connected.
                        </p>
                    </div>
                    <Link
                        href="/admin/whatsapp/device"
                        className="rounded-xl bg-amber-600 hover:bg-amber-700 px-4 py-2 text-xs font-semibold text-white"
                    >
                        Configure Go-WhatsApp
                    </Link>
                </div>
            )}

            {/* 2-Column 7/5 Composer & Recipient Checklist */}
            <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
                <form
                    onSubmit={handleSubmit}
                    className="lg:col-span-7 rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4"
                >
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Campaign Title</label>
                            <input
                                value={form.data.title}
                                onChange={(e) => form.setData('title', e.target.value)}
                                placeholder="e.g. Scheduled Fiber Maintenance"
                                className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            />
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Audience Segment</label>
                            <select
                                value={form.data.target_segment}
                                onChange={(e) => form.setData('target_segment', e.target.value)}
                                className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            >
                                <option value="active">Active Subscribers</option>
                                <option value="isolated">Isolated Subscribers</option>
                                <option value="unpaid_invoice">Unpaid / Overdue Invoices</option>
                                <option value="pending_installation">Pending Installation</option>
                                <option value="suspended">Suspended Subscribers</option>
                                <option value="all">All Registered Customers</option>
                                <option value="manual">Manual Checklist ({selectedIds.length} selected)</option>
                            </select>
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Filter Router</label>
                            <select
                                value={form.data.router_id}
                                onChange={(e) => form.setData('router_id', e.target.value)}
                                className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            >
                                <option value="">All Routers</option>
                                {routers.map((r) => (
                                    <option key={r.id} value={r.id}>
                                        {r.name}
                                    </option>
                                ))}
                            </select>
                        </div>
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Filter Package</label>
                            <select
                                value={form.data.package_id}
                                onChange={(e) => form.setData('package_id', e.target.value)}
                                className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            >
                                <option value="">All Packages</option>
                                {packages.map((p) => (
                                    <option key={p.id} value={p.id}>
                                        {p.name}
                                    </option>
                                ))}
                            </select>
                        </div>
                    </div>

                    {templates.length > 0 && (
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Load from Template</label>
                            <select
                                defaultValue=""
                                onChange={(e) => {
                                    const tpl = templates.find((t) => t.key === e.target.value);
                                    if (tpl) form.setData('message_body', tpl.body_template);
                                }}
                                className="w-full rounded-xl border border-slate-300 px-3 py-2 text-xs"
                            >
                                <option value="">-- Choose a saved template --</option>
                                {templates.map((t) => (
                                    <option key={t.key} value={t.key}>
                                        {t.label} ({t.key})
                                    </option>
                                ))}
                            </select>
                        </div>
                    )}

                    {/* Formatting Toolbar & Personalization Chips */}
                    <div className="space-y-2">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2">
                                <label className="text-xs font-medium text-slate-700">WhatsApp Message Body *</label>
                                <div className="flex items-center gap-1">
                                    <button
                                        type="button"
                                        onClick={() => wrapSelection('*')}
                                        className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs font-bold text-slate-700 cursor-pointer"
                                    >
                                        B
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => wrapSelection('_')}
                                        className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs italic text-slate-700 cursor-pointer"
                                    >
                                        I
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => wrapSelection('~')}
                                        className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs line-through text-slate-700 cursor-pointer"
                                    >
                                        S
                                    </button>
                                    <button
                                        type="button"
                                        onClick={() => wrapSelection('`')}
                                        className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs font-mono text-slate-700 cursor-pointer"
                                    >
                                        &lt;/&gt;
                                    </button>
                                </div>
                            </div>
                            <span className="text-[11px] font-mono text-slate-400">
                                {form.data.message_body.length} chars
                            </span>
                        </div>
                        <div className="rounded-xl bg-slate-50 border border-slate-200 p-2.5 flex flex-wrap items-center gap-1.5">
                            <span className="text-[11px] text-slate-500 mr-1">Insert variable:</span>
                            {[
                                '{customer_name}',
                                '{company_name}',
                                '{customer_code}',
                                '{package}',
                                '{pppoe_username}',
                            ].map((tok) => (
                                <button
                                    key={tok}
                                    type="button"
                                    onClick={() => insertAtCursor(tok)}
                                    className="rounded-lg border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-2 py-0.5 font-mono text-[11px] font-semibold text-indigo-700 cursor-pointer"
                                >
                                    {tok}
                                </button>
                            ))}
                        </div>
                    </div>

                    <textarea
                        ref={textareaRef}
                        required
                        rows={5}
                        value={form.data.message_body}
                        onChange={(e) => form.setData('message_body', e.target.value)}
                        className="w-full rounded-xl border border-slate-300 px-3 py-2 text-xs font-mono"
                    />

                    {/* Live WhatsApp Bubble Preview */}
                    <div className="rounded-2xl bg-[#e5ddd5] p-4 flex justify-end">
                        <div className="max-w-md rounded-2xl rounded-tr-none bg-[#dcf8c6] px-3.5 py-2.5 text-xs text-slate-900 shadow-xs space-y-1">
                            <div
                                className="leading-relaxed break-words"
                                dangerouslySetInnerHTML={{
                                    __html: renderBubble(form.data.message_body, company_name, sampleName),
                                }}
                            />
                            <p className="text-right text-[10px] text-slate-500">Preview · 09:42 ✓✓</p>
                        </div>
                    </div>

                    <div className="flex items-center justify-between pt-2 border-t border-slate-100">
                        <span className="rounded-full bg-indigo-50 px-3 py-1 text-xs font-semibold text-indigo-700">
                            {effectiveRecipientsCount} Recipient(s) Ready
                        </span>
                        <button
                            type="submit"
                            disabled={form.processing || effectiveRecipientsCount === 0}
                            className="rounded-xl bg-emerald-600 hover:bg-emerald-700 disabled:opacity-50 px-5 py-2.5 text-xs font-semibold text-white cursor-pointer"
                        >
                            {form.processing ? 'Sending Broadcast...' : 'Send Broadcast Now'}
                        </button>
                    </div>
                </form>

                {/* Right Column: Interactive Recipient Checklist */}
                <div className="lg:col-span-5 rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm flex flex-col max-h-[680px]">
                    <div className="flex items-center justify-between gap-2 pb-3 border-b border-slate-100">
                        <div>
                            <h2 className="text-sm font-bold text-slate-900">
                                Recipients ({filteredCandidates.length})
                            </h2>
                            <p className="text-[11px] text-slate-500">Check rows to switch to manual selection</p>
                        </div>
                        <div className="flex items-center gap-1.5">
                            <button
                                type="button"
                                onClick={() => {
                                    form.setData('target_segment', 'manual');
                                    setSelectedIds(filteredCandidates.map((c) => c.id));
                                }}
                                className="rounded-lg bg-indigo-50 hover:bg-indigo-100 px-2.5 py-1 text-[11px] font-semibold text-indigo-700 cursor-pointer"
                            >
                                Select All
                            </button>
                            <button
                                type="button"
                                onClick={() => setSelectedIds([])}
                                className="rounded-lg bg-slate-100 hover:bg-slate-200 px-2.5 py-1 text-[11px] font-semibold text-slate-600 cursor-pointer"
                            >
                                Clear
                            </button>
                        </div>
                    </div>

                    <input
                        type="search"
                        value={recipientSearch}
                        onChange={(e) => setRecipientSearch(e.target.value)}
                        placeholder="Search recipient name, code, or WA..."
                        className="mt-3 rounded-xl border border-slate-300 px-3 py-2 text-xs"
                    />

                    <div className="mt-3 flex-1 overflow-y-auto divide-y divide-slate-100">
                        {filteredCandidates.map((c) => {
                            const checked = form.data.target_segment !== 'manual' || selectedIds.includes(c.id);
                            return (
                                <label
                                    key={c.id}
                                    className="flex items-center gap-3 py-2.5 px-1 hover:bg-slate-50 cursor-pointer text-xs"
                                >
                                    <input type="checkbox" checked={checked} onChange={() => toggleRecipient(c.id)} />
                                    <div className="min-w-0 flex-1">
                                        <p className="font-semibold text-slate-900 truncate">{c.full_name}</p>
                                        <p className="font-mono text-[11px] text-slate-500 truncate">
                                            {c.phone_whatsapp} · {c.package_name ?? '-'}
                                        </p>
                                    </div>
                                    <StatusBadge status={c.status} />
                                </label>
                            );
                        })}
                        {filteredCandidates.length === 0 && (
                            <p className="py-8 text-center text-xs text-slate-500">
                                No customers match the selected filters.
                            </p>
                        )}
                    </div>
                </div>
            </div>

            {/* Broadcast History with Progress Bars & Delivery Log Modal */}
            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                <div className="border-b border-slate-100 px-5 py-3.5 flex flex-wrap items-center justify-between gap-2">
                    <h2 className="text-sm font-bold text-slate-900">Broadcast History</h2>
                    <div className="flex flex-wrap items-center gap-2">
                        <input
                            type="search"
                            value={historySearch}
                            onChange={(e) => setHistorySearch(e.target.value)}
                            placeholder="Filter campaign or segment..."
                            className="rounded-xl border border-slate-300 bg-white px-3 py-1 text-xs text-slate-900"
                        />
                        <select
                            value={historyStatus}
                            onChange={(e) => setHistoryStatus(e.target.value)}
                            className="rounded-xl border border-slate-300 bg-white px-2.5 py-1 text-xs text-slate-800"
                        >
                            <option value="">All Statuses</option>
                            <option value="queued">Queued</option>
                            <option value="processing">Processing</option>
                            <option value="completed">Completed</option>
                            <option value="failed">Failed</option>
                        </select>
                    </div>
                </div>
                <table className="min-w-full divide-y divide-slate-100 text-xs">
                    <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                        <tr>
                            <SortableTh
                                label="Campaign"
                                sortKey="title"
                                activeKey={bcSortKey}
                                direction={bcSortDir}
                                onSort={toggleBcSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Segment"
                                sortKey="segment"
                                activeKey={bcSortKey}
                                direction={bcSortDir}
                                onSort={toggleBcSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Delivery Progress"
                                sortKey="progress"
                                activeKey={bcSortKey}
                                direction={bcSortDir}
                                onSort={toggleBcSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Status"
                                sortKey="status"
                                activeKey={bcSortKey}
                                direction={bcSortDir}
                                onSort={toggleBcSort}
                                className="px-4 py-3"
                            />
                            <SortableTh
                                label="Created"
                                sortKey="created_at"
                                activeKey={bcSortKey}
                                direction={bcSortDir}
                                onSort={toggleBcSort}
                                className="px-4 py-3"
                            />
                            <th className="px-4 py-3 text-right">Logs</th>
                        </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100">
                        {sortedBroadcasts.map((b) => {
                            const pct =
                                b.total_recipients > 0
                                    ? Math.round(((b.sent_count + b.failed_count) / b.total_recipients) * 100)
                                    : 100;
                            return (
                                <tr key={b.id} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-3 font-semibold text-slate-900">
                                        {b.title ?? `Broadcast #${b.id}`}
                                    </td>
                                    <td className="px-4 py-3 uppercase text-slate-600">
                                        {b.target_segment.replaceAll('_', ' ')}
                                    </td>
                                    <td className="px-4 py-3 min-w-[160px]">
                                        <div className="flex items-center justify-between text-[11px] mb-1">
                                            <span className="text-emerald-700 font-semibold">{b.sent_count} sent</span>
                                            <span className="text-rose-600">{b.failed_count} failed</span>
                                        </div>
                                        <div className="h-1.5 w-full rounded-full bg-slate-100 overflow-hidden">
                                            <div
                                                style={{ width: `${pct}%` }}
                                                className="h-full bg-indigo-600 rounded-full"
                                            />
                                        </div>
                                    </td>
                                    <td className="px-4 py-3">
                                        <StatusBadge status={b.status} />
                                    </td>
                                    <td className="px-4 py-3 font-mono text-slate-500">{b.created_at}</td>
                                    <td className="px-4 py-3 text-right">
                                        <button
                                            type="button"
                                            onClick={() => openLogs(b)}
                                            className="font-semibold text-indigo-600 hover:underline cursor-pointer"
                                        >
                                            View Logs
                                        </button>
                                    </td>
                                </tr>
                            );
                        })}
                        {sortedBroadcasts.length === 0 && (
                            <tr>
                                <td colSpan={6} className="px-4 py-8 text-center text-slate-500">
                                    {broadcasts.length === 0
                                        ? 'No broadcast campaigns sent yet.'
                                        : 'No broadcast campaigns match your filter.'}
                                </td>
                            </tr>
                        )}
                    </tbody>
                </table>
            </div>

            <Modal
                open={logModalBc !== null}
                onClose={() => {
                    setLogModalBc(null);
                    setLogSearch('');
                    setLogStatus('');
                }}
                title={logModalBc ? `Delivery Logs: ${logModalBc.title ?? `Broadcast #${logModalBc.id}`}` : ''}
                maxWidth="3xl"
            >
                {loadingLogs ? (
                    <p className="py-6 text-center text-xs text-slate-500">Loading delivery logs...</p>
                ) : deliveryLogs.length === 0 ? (
                    <p className="py-6 text-center text-xs text-slate-500">No per-recipient delivery logs found.</p>
                ) : (
                    <div className="space-y-3">
                        <div className="flex flex-wrap items-center gap-2">
                            <input
                                type="search"
                                value={logSearch}
                                onChange={(e) => setLogSearch(e.target.value)}
                                placeholder="Filter customer, phone, or response..."
                                className="flex-1 min-w-[180px] rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900"
                            />
                            <select
                                value={logStatus}
                                onChange={(e) => setLogStatus(e.target.value)}
                                className="rounded-xl border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-800"
                            >
                                <option value="">All Statuses</option>
                                <option value="sent">Sent</option>
                                <option value="failed">Failed</option>
                                <option value="pending">Pending</option>
                            </select>
                        </div>
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-xs">
                                <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                                    <tr>
                                        <SortableTh
                                            label="Customer"
                                            sortKey="customer"
                                            activeKey={logSortKey}
                                            direction={logSortDir}
                                            onSort={toggleLogSort}
                                            className="px-3 py-2"
                                        />
                                        <SortableTh
                                            label="Phone"
                                            sortKey="phone"
                                            activeKey={logSortKey}
                                            direction={logSortDir}
                                            onSort={toggleLogSort}
                                            className="px-3 py-2"
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={logSortKey}
                                            direction={logSortDir}
                                            onSort={toggleLogSort}
                                            className="px-3 py-2"
                                        />
                                        <SortableTh
                                            label="Gateway Response"
                                            sortKey="response"
                                            activeKey={logSortKey}
                                            direction={logSortDir}
                                            onSort={toggleLogSort}
                                            className="px-3 py-2"
                                        />
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {sortedDeliveryLogs.map((row) => (
                                        <tr key={row.id} className="hover:bg-slate-50/70">
                                            <td className="px-3 py-2 font-semibold text-slate-900">
                                                {row.customer_name}
                                            </td>
                                            <td className="px-3 py-2 font-mono text-slate-600">
                                                {row.recipient_phone}
                                            </td>
                                            <td className="px-3 py-2">
                                                <StatusBadge status={row.delivery_status} />
                                            </td>
                                            <td className="px-3 py-2 font-mono text-[11px] text-slate-500 max-w-xs truncate">
                                                {row.gateway_response ?? '-'}
                                            </td>
                                        </tr>
                                    ))}
                                    {sortedDeliveryLogs.length === 0 && (
                                        <tr>
                                            <td colSpan={4} className="px-3 py-5 text-center text-slate-500">
                                                No delivery logs match your filter.
                                            </td>
                                        </tr>
                                    )}
                                </tbody>
                            </table>
                        </div>
                    </div>
                )}
            </Modal>
        </AppLayout>
    );
}
