import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import PppoeIpInput, { type IpCheckStatus } from '../../../components/PppoeIpInput';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type SubscriptionRow = {
    id: number;
    customer_id: number;
    customer_code: string;
    customer_name: string;
    package_id: number;
    package_name: string;
    package_price: string;
    mikrotik_router_id: number;
    router_name: string;
    service_username: string;
    static_ip_address: string | null;
    isolir_profile_name: string | null;
    billing_day: number;
    isolir_day: number | null;
    auto_isolate: boolean;
    next_billing_date: string;
    status: string;
    mikrotik_sync_status: string;
};

type OptionItem = { id: number; label: string };

type Props = {
    subscriptions: SubscriptionRow[];
    pagination: PaginationMeta;
    filters: { search: string; status: string; router_id: number | null; sort?: string; dir?: string };
    customers: OptionItem[];
    packages: OptionItem[];
    routers: OptionItem[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

function addDaysIso(baseIso: string, delta: number): string {
    const base = baseIso ? new Date(`${baseIso}T00:00:00Z`) : new Date();
    base.setUTCDate(base.getUTCDate() + delta);
    return base.toISOString().slice(0, 10);
}

function diffDays(fromIso: string, toIso: string): number {
    if (!fromIso || !toIso) return 0;
    const a = Date.parse(`${fromIso}T00:00:00Z`);
    const b = Date.parse(`${toIso}T00:00:00Z`);
    if (Number.isNaN(a) || Number.isNaN(b)) return 0;
    return Math.round((b - a) / 86_400_000);
}

export default function SubscriptionsIndex({
    subscriptions,
    pagination,
    filters,
    customers,
    packages,
    routers,
}: Props) {
    const [search, setSearch] = useState(filters.search);
    const [status, setStatus] = useState(filters.status || 'all');
    const [routerId, setRouterId] = useState(filters.router_id ? String(filters.router_id) : '');
    const activeSort = filters.sort ?? '';
    const activeDir = filters.dir ?? '';
    const [showForm, setShowForm] = useState(false);
    const [editing, setEditing] = useState<SubscriptionRow | null>(null);
    const [activeModalSub, setActiveModalSub] = useState<SubscriptionRow | null>(null);
    const [activeDate, setActiveDate] = useState('');
    const [activeReason, setActiveReason] = useState('');
    const [ipStatus, setIpStatus] = useState<IpCheckStatus>('empty');

    const form = useForm({
        customer_id: customers[0]?.id?.toString() ?? '',
        package_id: packages[0]?.id?.toString() ?? '',
        mikrotik_router_id: routers[0]?.id?.toString() ?? '',
        service_username: '',
        service_password: '',
        static_ip_address: '',
        isolir_profile_name: '',
        billing_day: 1,
        isolir_day: '',
        auto_isolate: true,
        next_billing_date: new Date().toISOString().slice(0, 10),
        status: 'active',
    });

    const visit = (next: { search?: string; status?: string; router_id?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.search) params.search = next.search;
        if (next.status && next.status !== 'all') params.status = next.status;
        if (next.router_id) params.router_id = next.router_id;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/admin/subscriptions', params, { preserveState: true, replace: true });
    };

    const applyFilter = (e: FormEvent) => {
        e.preventDefault();
        visit({ search, status, router_id: routerId, sort: activeSort, dir: activeDir });
    };

    const resetFilter = () => {
        setSearch('');
        setStatus('all');
        setRouterId('');
        router.get('/admin/subscriptions', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({
            search: filters.search,
            status: filters.status,
            router_id: filters.router_id ? String(filters.router_id) : '',
            sort: key,
            dir: nextDir,
        });
    };

    const openCreate = () => {
        setEditing(null);
        form.reset();
        form.clearErrors();
        setIpStatus('empty');
        setShowForm(true);
    };

    const openEdit = (sub: SubscriptionRow) => {
        setEditing(sub);
        form.setData({
            customer_id: String(sub.customer_id),
            package_id: String(sub.package_id),
            mikrotik_router_id: String(sub.mikrotik_router_id),
            service_username: sub.service_username,
            service_password: '',
            static_ip_address: sub.static_ip_address ?? '',
            isolir_profile_name: sub.isolir_profile_name ?? '',
            billing_day: sub.billing_day,
            isolir_day: sub.isolir_day?.toString() ?? '',
            auto_isolate: sub.auto_isolate,
            next_billing_date: sub.next_billing_date,
            status: sub.status,
        });
        form.clearErrors();
        setIpStatus('empty');
        setShowForm(true);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            customer_id: Number(data.customer_id),
            package_id: Number(data.package_id),
            mikrotik_router_id: Number(data.mikrotik_router_id),
            billing_day: Number(data.billing_day),
            isolir_day: data.isolir_day ? Number(data.isolir_day) : null,
        }));

        if (editing) {
            form.put(`/admin/subscriptions/${editing.id}`, {
                onSuccess: () => {
                    setShowForm(false);
                    setEditing(null);
                },
            });
        } else {
            form.post('/admin/subscriptions', {
                onSuccess: () => setShowForm(false),
            });
        }
    };

    const openActiveModal = (sub: SubscriptionRow) => {
        setActiveModalSub(sub);
        setActiveDate(sub.next_billing_date);
        setActiveReason('');
    };

    const submitActivePeriod = (e: FormEvent) => {
        e.preventDefault();
        if (!activeModalSub || !activeDate) return;
        router.patch(
            `/admin/subscriptions/${activeModalSub.id}/active-period`,
            { next_billing_date: activeDate, reason: activeReason },
            {
                onSuccess: () => {
                    setActiveModalSub(null);
                    setActiveReason('');
                },
            },
        );
    };

    const todayIso = new Date().toISOString().slice(0, 10);
    const delta = useMemo(
        () => (activeModalSub ? diffDays(activeModalSub.next_billing_date, activeDate) : 0),
        [activeModalSub, activeDate],
    );
    const willAutoRestore = Boolean(activeModalSub && activeModalSub.status === 'isolated' && activeDate > todayIso);

    return (
        <AppLayout
            title="Cycle Monitoring & Isolation Schedule"
            subtitle="Monitor active PPPoE billing cycles, automatic isolation dates, cash receipts, and router sync status."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/admin/customers"
                        className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 transition"
                    >
                        Open Customers List
                    </Link>
                    <button
                        type="button"
                        onClick={openCreate}
                        className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700 transition cursor-pointer"
                    >
                        <svg
                            className="h-4 w-4"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                            strokeWidth={2.2}
                        >
                            <path strokeLinecap="round" strokeLinejoin="round" d="M12 4v16m8-8H4" />
                        </svg>
                        New Subscription
                    </button>
                </div>
            }
        >
            <div className="space-y-5">
                {/* Filter Card */}
                <form
                    onSubmit={applyFilter}
                    className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm flex flex-wrap items-center gap-2"
                >
                    <input
                        type="search"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search customer name, code, PPPoE username, or IP..."
                        className="flex-1 min-w-[220px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
                    <select
                        value={status}
                        onChange={(e) => setStatus(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-800"
                    >
                        <option value="all">All Statuses</option>
                        <option value="active">ACTIVE</option>
                        <option value="isolated">ISOLATED</option>
                        <option value="pending_installation">PENDING INSTALLATION</option>
                        <option value="suspended">SUSPENDED</option>
                        <option value="terminated">TERMINATED</option>
                    </select>
                    <select
                        value={routerId}
                        onChange={(e) => setRouterId(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Routers</option>
                        {routers.map((r) => (
                            <option key={r.id} value={String(r.id)}>
                                {r.label}
                            </option>
                        ))}
                    </select>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                    >
                        Filter
                    </button>
                    {(filters.search || (filters.status && filters.status !== 'all') || filters.router_id) && (
                        <button
                            type="button"
                            onClick={resetFilter}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3.5 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                </form>

                {/* Subscriptions Table */}
                {subscriptions.length === 0 ? (
                    <EmptyState
                        title="No subscriptions found"
                        description="Onboard a customer or adjust your filter criteria to view active billing cycles."
                        action={
                            <Link
                                href="/admin/customers"
                                className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700"
                            >
                                Open Customers List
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
                                            label="Customer & PPPoE"
                                            sortKey="customer"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                        />
                                        <SortableTh
                                            label="Router & Package"
                                            sortKey="package"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                        />
                                        <SortableTh
                                            label="Isolation & Cycle"
                                            sortKey="next_billing_date"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                        />
                                        <th className="px-5 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {subscriptions.map((sub) => (
                                        <tr key={sub.id} className="hover:bg-slate-50/70">
                                            <td className="px-5 py-3.5">
                                                <Link
                                                    href={`/admin/customers/${sub.customer_id}`}
                                                    className="font-semibold text-slate-900 hover:text-indigo-600"
                                                >
                                                    {sub.customer_name}
                                                </Link>
                                                <p className="font-mono text-xs text-indigo-600">
                                                    {sub.service_username}
                                                </p>
                                                <p className="font-mono text-[11px] text-slate-500">
                                                    IP:{' '}
                                                    {sub.static_ip_address ? (
                                                        <span className="font-semibold text-slate-700">
                                                            {sub.static_ip_address}
                                                        </span>
                                                    ) : (
                                                        <span className="italic text-slate-400">Dynamic</span>
                                                    )}
                                                </p>
                                            </td>
                                            <td className="px-5 py-3.5">
                                                <p className="font-medium text-slate-800">{sub.package_name}</p>
                                                <p className="text-xs text-slate-500">{sub.router_name}</p>
                                            </td>
                                            <td className="px-5 py-3.5">
                                                <p className="text-xs font-medium text-slate-800">
                                                    Active until:{' '}
                                                    <span className="font-mono font-semibold">
                                                        {sub.next_billing_date}
                                                    </span>
                                                </p>
                                                <p className="text-xs text-slate-500">
                                                    Isolation:{' '}
                                                    {sub.isolir_day
                                                        ? `Day ${sub.isolir_day} 23:59`
                                                        : 'Follow Grace Period'}{' '}
                                                    &middot; {sub.auto_isolate ? 'Auto ON' : 'Auto OFF'}
                                                </p>
                                            </td>
                                            <td className="px-5 py-3.5 space-y-1">
                                                <StatusBadge status={sub.status} />
                                                {sub.mikrotik_sync_status !== 'synced' && (
                                                    <div>
                                                        <span className="inline-flex rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-800 ring-1 ring-amber-200">
                                                            Sync Router: {sub.mikrotik_sync_status}
                                                        </span>
                                                    </div>
                                                )}
                                            </td>
                                            <td className="px-5 py-3.5 text-right whitespace-nowrap">
                                                <div className="inline-flex flex-wrap justify-end gap-1.5">
                                                    <button
                                                        type="button"
                                                        onClick={() => {
                                                            if (
                                                                window.confirm(
                                                                    `Record cash payment for ${sub.customer_name} (${sub.service_username})?`,
                                                                )
                                                            ) {
                                                                router.post(
                                                                    `/admin/subscriptions/${sub.id}/receive-cash`,
                                                                );
                                                            }
                                                        }}
                                                        className="rounded-lg bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-700 cursor-pointer"
                                                    >
                                                        Receive Cash
                                                    </button>
                                                    {sub.mikrotik_sync_status !== 'synced' && (
                                                        <button
                                                            type="button"
                                                            onClick={() =>
                                                                router.post(`/admin/subscriptions/${sub.id}/reconcile`)
                                                            }
                                                            className="rounded-lg bg-amber-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-amber-700 cursor-pointer"
                                                        >
                                                            Sync Router
                                                        </button>
                                                    )}
                                                    <button
                                                        type="button"
                                                        onClick={() => openActiveModal(sub)}
                                                        className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                                                    >
                                                        Active Period
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={() => openEdit(sub)}
                                                        className="rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-200 cursor-pointer"
                                                    >
                                                        Edit
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={() => {
                                                            if (
                                                                window.confirm(
                                                                    `Delete subscription ${sub.service_username}?`,
                                                                )
                                                            ) {
                                                                router.delete(`/admin/subscriptions/${sub.id}`);
                                                            }
                                                        }}
                                                        className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                                                    >
                                                        Delete
                                                    </button>
                                                </div>
                                            </td>
                                        </tr>
                                    ))}
                                </tbody>
                            </table>
                        </div>
                        <div className="px-5 py-3 border-t border-slate-100">
                            <Pagination
                                meta={pagination}
                                baseUrl="/admin/subscriptions"
                                params={{
                                    search: filters.search,
                                    status: filters.status,
                                    router_id: filters.router_id ?? undefined,
                                    sort: activeSort,
                                    dir: activeDir,
                                }}
                            />
                        </div>
                    </div>
                )}
            </div>

            {/* Create / Edit Subscription Modal — max-w-lg vertical layout matching iqbill-php */}
            <Modal
                open={showForm}
                onClose={() => setShowForm(false)}
                title={editing ? `Edit Subscription: ${editing.service_username}` : 'New Subscription'}
                subtitle="Configure service package, MikroTik router, PPPoE credentials, and billing schedule."
                maxWidth="lg"
            >
                <form onSubmit={handleSubmit} className="space-y-4">
                    {!editing && (
                        <div>
                            <label className={LABEL_CLS}>Customer *</label>
                            <select
                                required
                                value={form.data.customer_id}
                                onChange={(e) => form.setData('customer_id', e.target.value)}
                                className={INPUT_CLS}
                            >
                                {customers.map((c) => (
                                    <option key={c.id} value={c.id}>
                                        {c.label}
                                    </option>
                                ))}
                            </select>
                        </div>
                    )}

                    <div>
                        <label className={LABEL_CLS}>Service Package *</label>
                        <select
                            required
                            value={form.data.package_id}
                            onChange={(e) => form.setData('package_id', e.target.value)}
                            className={INPUT_CLS}
                        >
                            {packages.map((p) => (
                                <option key={p.id} value={p.id}>
                                    {p.label}
                                </option>
                            ))}
                        </select>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>MikroTik Router *</label>
                        <select
                            required
                            value={form.data.mikrotik_router_id}
                            onChange={(e) => form.setData('mikrotik_router_id', e.target.value)}
                            className={INPUT_CLS}
                        >
                            {routers.map((r) => (
                                <option key={r.id} value={r.id}>
                                    {r.label}
                                </option>
                            ))}
                        </select>
                    </div>

                    <div className="grid grid-cols-2 gap-3">
                        <div>
                            <label className={LABEL_CLS}>PPPoE Username *</label>
                            <input
                                type="text"
                                required
                                placeholder="pppoe-user"
                                value={form.data.service_username}
                                onChange={(e) => form.setData('service_username', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>PPPoE Password {editing ? '(optional)' : '*'}</label>
                            <input
                                type="text"
                                required={!editing}
                                placeholder={editing ? 'New password (optional)' : '12345678'}
                                value={form.data.service_password}
                                onChange={(e) => form.setData('service_password', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3">
                        <PppoeIpInput
                            label="Static IP (Optional)"
                            placeholder="10.10.10.25"
                            value={form.data.static_ip_address}
                            onChange={(val) => form.setData('static_ip_address', val)}
                            excludeSubscriptionId={editing?.id ?? null}
                            error={form.errors.static_ip_address}
                            onStatusChange={setIpStatus}
                            labelClassName={LABEL_CLS}
                            inputClassName={INPUT_CLS}
                        />
                        <div>
                            <label className={LABEL_CLS}>Isolation Profile (Optional)</label>
                            <input
                                type="text"
                                placeholder="Router default"
                                value={form.data.isolir_profile_name}
                                onChange={(e) => form.setData('isolir_profile_name', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                    </div>

                    <div className="grid grid-cols-3 gap-2">
                        <div>
                            <label className={LABEL_CLS}>Billing Day</label>
                            <input
                                type="number"
                                min={1}
                                max={31}
                                required
                                value={form.data.billing_day}
                                onChange={(e) => form.setData('billing_day', Number(e.target.value))}
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Isolation Day</label>
                            <input
                                type="number"
                                min={1}
                                max={31}
                                placeholder="Grace"
                                value={form.data.isolir_day}
                                onChange={(e) => form.setData('isolir_day', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Active Until *</label>
                            <input
                                type="date"
                                required
                                value={form.data.next_billing_date}
                                onChange={(e) => form.setData('next_billing_date', e.target.value)}
                                className={`${INPUT_CLS} font-mono text-xs`}
                            />
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3 items-center">
                        <div>
                            <label className={LABEL_CLS}>Status</label>
                            <select
                                value={form.data.status}
                                onChange={(e) => form.setData('status', e.target.value)}
                                className={INPUT_CLS}
                            >
                                <option value="active">Active</option>
                                <option value="isolated">Isolated</option>
                                <option value="pending_installation">Pending Installation</option>
                                <option value="suspended">Suspended</option>
                                <option value="terminated">Terminated</option>
                            </select>
                        </div>
                        <label className="inline-flex items-center gap-2 text-xs font-semibold text-slate-700 pt-5 cursor-pointer">
                            <input
                                type="checkbox"
                                checked={form.data.auto_isolate}
                                onChange={(e) => form.setData('auto_isolate', e.target.checked)}
                                className="h-4 w-4 rounded border-slate-300"
                            />
                            Auto Isolate
                        </label>
                    </div>

                    <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setShowForm(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={
                                form.processing ||
                                ipStatus === 'taken' ||
                                ipStatus === 'invalid' ||
                                ipStatus === 'checking'
                            }
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 disabled:cursor-not-allowed px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Saving...' : 'Save'}
                        </button>
                    </div>
                </form>
            </Modal>

            {/* Edit Active Period Modal */}
            <Modal
                open={Boolean(activeModalSub)}
                onClose={() => setActiveModalSub(null)}
                title="Edit Active Period"
                subtitle={
                    activeModalSub
                        ? `${activeModalSub.customer_name} · PPPoE: ${activeModalSub.service_username}`
                        : undefined
                }
                maxWidth="md"
            >
                <form onSubmit={submitActivePeriod} className="space-y-4">
                    {activeModalSub && (
                        <div className="rounded-xl bg-slate-50 border border-slate-200 p-3.5 flex items-center justify-between text-xs">
                            <div>
                                <p className="text-[11px] uppercase tracking-wider text-slate-500">Current</p>
                                <p className="font-mono font-bold text-slate-900 mt-0.5">
                                    {activeModalSub.next_billing_date}
                                </p>
                            </div>
                            <span className="text-slate-400 font-bold">&rarr;</span>
                            <div className="text-right">
                                <p className="text-[11px] uppercase tracking-wider text-slate-500">New</p>
                                <p className="font-mono font-bold text-indigo-700 mt-0.5">{activeDate || '-'}</p>
                            </div>
                        </div>
                    )}

                    <div className="flex items-center justify-between text-xs">
                        <span className="text-slate-500 font-medium">Adjustment:</span>
                        <span
                            className={`inline-flex rounded-full px-2.5 py-0.5 font-mono text-[11px] font-semibold ${
                                delta > 0
                                    ? 'bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200'
                                    : delta < 0
                                      ? 'bg-rose-50 text-rose-700 ring-1 ring-rose-200'
                                      : 'bg-slate-100 text-slate-600'
                            }`}
                        >
                            {delta > 0 ? `+${delta}d (extended)` : delta < 0 ? `${delta}d (reduced)` : 'No date change'}
                        </span>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>New Active Until Date *</label>
                        <input
                            type="date"
                            required
                            value={activeDate}
                            onChange={(e) => setActiveDate(e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                        <div className="mt-2 flex flex-wrap gap-1.5">
                            {[
                                { label: '-30d', d: -30 },
                                { label: '-7d', d: -7 },
                                { label: '-1d', d: -1 },
                                { label: 'Today', d: null },
                                { label: '+1d', d: 1 },
                                { label: '+7d', d: 7 },
                                { label: '+30d', d: 30 },
                            ].map((p) => (
                                <button
                                    key={p.label}
                                    type="button"
                                    onClick={() =>
                                        setActiveDate(
                                            p.d === null
                                                ? todayIso
                                                : addDaysIso(
                                                      activeDate || activeModalSub?.next_billing_date || todayIso,
                                                      p.d,
                                                  ),
                                        )
                                    }
                                    className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-indigo-50 hover:border-indigo-200 hover:text-indigo-700 px-2.5 py-1 text-xs font-mono font-semibold text-slate-600 cursor-pointer"
                                >
                                    {p.label}
                                </button>
                            ))}
                        </div>
                    </div>

                    {willAutoRestore && (
                        <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-3 text-xs text-emerald-800">
                            <strong>Automatic Restore Enabled:</strong> Moving this isolated subscription to a future
                            date will restore access automatically.
                        </div>
                    )}

                    <div>
                        <label className={LABEL_CLS}>Reason / Note (optional)</label>
                        <input
                            type="text"
                            placeholder="e.g. Grace extension"
                            value={activeReason}
                            onChange={(e) => setActiveReason(e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setActiveModalSub(null)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            className={`rounded-xl px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer ${
                                willAutoRestore
                                    ? 'bg-emerald-600 hover:bg-emerald-700'
                                    : 'bg-indigo-600 hover:bg-indigo-700'
                            }`}
                        >
                            {willAutoRestore ? 'Save & Auto-Restore' : 'Save Active Period'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
