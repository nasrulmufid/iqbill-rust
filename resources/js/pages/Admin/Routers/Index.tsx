import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import { SortableTh, ipv4ToNumber, useClientSort } from '../../../components/SortableTable';
import AppLayout from '../../../layouts/AppLayout';

type RouterRow = {
    id: number;
    name: string;
    ros_version_type: string;
    host: string;
    api_port: number;
    rest_port: number;
    ssh_port: number;
    use_ssl: boolean;
    username: string;
    isolir_address_list: string;
    isolir_profile_name: string | null;
    is_active: boolean;
    is_reachable: boolean;
    ros_version: string | null;
    last_health_error: string | null;
    subscriptions_count: number;
    pending_sync_count?: number;
};

type PendingSubRow = {
    id: number;
    customer_id: number;
    customer_name: string;
    service_username: string;
    router_id: number;
    router_name: string;
    sync_status: string;
    pending_action: string | null;
    last_error: string | null;
};

type Props = {
    routers: RouterRow[];
    pending_subscriptions?: PendingSubRow[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

const EMPTY_FORM = {
    name: '',
    ros_version_type: 'v7',
    host: '',
    api_port: 8728,
    rest_port: 443,
    ssh_port: 22,
    use_ssl: true,
    username: '',
    password: '',
    isolir_address_list: 'ISOLIR',
    isolir_profile_name: '',
    is_active: true,
};

const ROUTER_SORT_ACCESSORS = {
    name: (r: RouterRow) => r.name,
    host: (r: RouterRow) => {
        const ip = ipv4ToNumber(r.host);
        return ip >= 0 ? ip : r.host;
    },
    firewall: (r: RouterRow) => r.isolir_address_list,
};

const PENDING_SORT_ACCESSORS = {
    customer: (s: PendingSubRow) => s.customer_name,
    router: (s: PendingSubRow) => s.router_name,
    action: (s: PendingSubRow) => s.pending_action ?? s.sync_status,
    error: (s: PendingSubRow) => s.last_error,
};

export default function RoutersIndex({ routers, pending_subscriptions = [] }: Props) {
    const [editing, setEditing] = useState<RouterRow | null>(null);
    const [showForm, setShowForm] = useState(false);
    const [routerSearch, setRouterSearch] = useState('');
    const [routerStatusFilter, setRouterStatusFilter] = useState<'all' | 'online' | 'offline' | 'inactive'>('all');
    const [pendingSearch, setPendingSearch] = useState('');

    const form = useForm({ ...EMPTY_FORM });

    const filteredRouters = useMemo(() => {
        const q = routerSearch.trim().toLowerCase();
        return routers.filter((r) => {
            if (routerStatusFilter === 'online' && !r.is_reachable) return false;
            if (routerStatusFilter === 'offline' && r.is_reachable) return false;
            if (routerStatusFilter === 'inactive' && r.is_active) return false;
            if (!q) return true;
            return (
                r.name.toLowerCase().includes(q) ||
                r.host.toLowerCase().includes(q) ||
                r.ros_version_type.toLowerCase().includes(q) ||
                (r.ros_version ?? '').toLowerCase().includes(q) ||
                r.isolir_address_list.toLowerCase().includes(q)
            );
        });
    }, [routers, routerSearch, routerStatusFilter]);

    const {
        sortedItems: sortedRouters,
        sortKey: routerSortKey,
        sortDir: routerSortDir,
        toggleSort: toggleRouterSort,
    } = useClientSort(filteredRouters, ROUTER_SORT_ACCESSORS);

    const filteredPending = useMemo(() => {
        const q = pendingSearch.trim().toLowerCase();
        if (!q) return pending_subscriptions;
        return pending_subscriptions.filter(
            (s) =>
                s.customer_name.toLowerCase().includes(q) ||
                s.service_username.toLowerCase().includes(q) ||
                s.router_name.toLowerCase().includes(q) ||
                (s.pending_action ?? s.sync_status).toLowerCase().includes(q) ||
                (s.last_error ?? '').toLowerCase().includes(q),
        );
    }, [pending_subscriptions, pendingSearch]);

    const {
        sortedItems: sortedPending,
        sortKey: pendingSortKey,
        sortDir: pendingSortDir,
        toggleSort: togglePendingSort,
    } = useClientSort(filteredPending, PENDING_SORT_ACCESSORS);

    const openCreate = () => {
        setEditing(null);
        form.setData({ ...EMPTY_FORM });
        form.clearErrors();
        setShowForm(true);
    };

    const openEdit = (r: RouterRow) => {
        setEditing(r);
        form.setData({
            name: r.name,
            ros_version_type: r.ros_version_type,
            host: r.host,
            api_port: r.api_port,
            rest_port: r.rest_port,
            ssh_port: r.ssh_port,
            use_ssl: r.use_ssl,
            username: r.username,
            password: '',
            isolir_address_list: r.isolir_address_list,
            isolir_profile_name: r.isolir_profile_name ?? '',
            is_active: r.is_active,
        });
        form.clearErrors();
        setShowForm(true);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        if (editing) {
            form.put(`/admin/routers/${editing.id}`, {
                onSuccess: () => setShowForm(false),
            });
        } else {
            form.post('/admin/routers', {
                onSuccess: () => setShowForm(false),
            });
        }
    };

    const handleDelete = (r: RouterRow) => {
        if (window.confirm(`Delete router ${r.name} (${r.host})?`)) {
            router.delete(`/admin/routers/${r.id}`);
        }
    };

    const runRouterAction = (r: RouterRow, action: string, confirmMsg?: string) => {
        if (confirmMsg && !window.confirm(confirmMsg)) {
            return;
        }
        router.post(`/admin/mikrotik/${r.id}/${action}`);
    };

    const formErrors = Object.values(form.errors);

    return (
        <AppLayout
            title="Multi-Router MikroTik"
            subtitle="Manage RouterOS v6/v7 connections, firewall isolation rules, PPPoE synchronization, and backups."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    {pending_subscriptions.length > 0 && (
                        <button
                            type="button"
                            onClick={() => router.post('/admin/mikrotik/reconcile-pending')}
                            className="rounded-xl bg-amber-600 px-4 py-2 text-sm font-semibold text-white shadow-sm hover:bg-amber-700 transition cursor-pointer"
                        >
                            Sync {pending_subscriptions.length} Pending
                        </button>
                    )}
                    <Link
                        href="/admin/mikrotik/backups"
                        className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 transition"
                    >
                        Backup .rsc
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
                        Add Router
                    </button>
                </div>
            }
        >
            <div className="space-y-6">
                {routers.length > 0 && (
                    <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                        <input
                            type="search"
                            value={routerSearch}
                            onChange={(e) => setRouterSearch(e.target.value)}
                            placeholder="Filter router name, host IP, ROS version, or address list..."
                            className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                        />
                        <select
                            value={routerStatusFilter}
                            onChange={(e) =>
                                setRouterStatusFilter(e.target.value as 'all' | 'online' | 'offline' | 'inactive')
                            }
                            className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                        >
                            <option value="all">All Statuses</option>
                            <option value="online">Online</option>
                            <option value="offline">Offline</option>
                            <option value="inactive">Inactive</option>
                        </select>
                        {(routerSearch || routerStatusFilter !== 'all') && (
                            <button
                                type="button"
                                onClick={() => {
                                    setRouterSearch('');
                                    setRouterStatusFilter('all');
                                }}
                                className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                            >
                                Reset
                            </button>
                        )}
                    </div>
                )}

                {sortedRouters.length === 0 ? (
                    <EmptyState
                        title={routers.length === 0 ? 'No MikroTik routers configured' : 'No matching routers'}
                        description={
                            routers.length === 0
                                ? 'Add your first RouterOS v6 or v7 router to manage PPPoE secrets, firewall isolation, and backups.'
                                : 'Adjust your search keyword or status filter.'
                        }
                        action={
                            routers.length === 0 ? (
                                <button
                                    type="button"
                                    onClick={openCreate}
                                    className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                                >
                                    + Add Router
                                </button>
                            ) : undefined
                        }
                    />
                ) : (
                    <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-sm">
                                <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                    <tr>
                                        <SortableTh
                                            label="Router & Version"
                                            sortKey="name"
                                            activeKey={routerSortKey}
                                            direction={routerSortDir}
                                            onSort={toggleRouterSort}
                                        />
                                        <SortableTh
                                            label="Address & Ports"
                                            sortKey="host"
                                            activeKey={routerSortKey}
                                            direction={routerSortDir}
                                            onSort={toggleRouterSort}
                                        />
                                        <SortableTh
                                            label="Firewall / List"
                                            sortKey="firewall"
                                            activeKey={routerSortKey}
                                            direction={routerSortDir}
                                            onSort={toggleRouterSort}
                                        />
                                        <th className="px-5 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {sortedRouters.map((r) => {
                                        const activePort = r.ros_version_type === 'v7' ? r.rest_port : r.api_port;
                                        return (
                                            <tr key={r.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3.5 space-y-1">
                                                    <div className="flex flex-wrap items-center gap-2">
                                                        <span className="font-semibold text-slate-900">{r.name}</span>
                                                        <span
                                                            className={`inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-bold uppercase ${
                                                                r.is_reachable
                                                                    ? 'bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200'
                                                                    : 'bg-rose-50 text-rose-700 ring-1 ring-rose-200'
                                                            }`}
                                                        >
                                                            {r.is_reachable ? 'Online' : 'Offline'}
                                                        </span>
                                                        {!r.is_active && (
                                                            <span className="inline-flex rounded-full bg-slate-100 px-2 py-0.5 text-[10px] font-semibold text-slate-500">
                                                                Inactive
                                                            </span>
                                                        )}
                                                    </div>
                                                    <div className="flex flex-wrap items-center gap-1.5">
                                                        <span className="inline-flex rounded-md bg-indigo-50 px-2 py-0.5 font-mono text-[10px] font-bold text-indigo-700 ring-1 ring-indigo-200">
                                                            {r.ros_version_type === 'v7'
                                                                ? 'ROS V7 (REST)'
                                                                : 'ROS V6 (API)'}
                                                        </span>
                                                        {r.ros_version && (
                                                            <span className="font-mono text-[11px] text-slate-500">
                                                                v{r.ros_version}
                                                            </span>
                                                        )}
                                                        {(r.pending_sync_count ?? 0) > 0 && (
                                                            <span className="inline-flex rounded-full bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-800 ring-1 ring-amber-200">
                                                                {r.pending_sync_count} Pending Sync
                                                            </span>
                                                        )}
                                                    </div>
                                                    {r.last_health_error && (
                                                        <p className="text-xs text-rose-600 max-w-md truncate">
                                                            {r.last_health_error}
                                                        </p>
                                                    )}
                                                </td>
                                                <td className="px-5 py-3.5">
                                                    <p className="font-mono text-xs font-semibold text-slate-800">
                                                        {r.host}:{activePort}
                                                    </p>
                                                    <p className="text-xs text-slate-500">
                                                        {r.subscriptions_count} subscription(s)
                                                    </p>
                                                </td>
                                                <td className="px-5 py-3.5">
                                                    <p className="font-mono text-xs font-semibold text-slate-800">
                                                        {r.isolir_address_list}
                                                    </p>
                                                    <p className="text-xs text-slate-500">
                                                        Profile: {r.isolir_profile_name || 'Router default'}
                                                    </p>
                                                </td>
                                                <td className="px-5 py-3.5 text-right whitespace-nowrap">
                                                    <div className="inline-flex flex-wrap justify-end items-center gap-1.5">
                                                        <button
                                                            type="button"
                                                            onClick={() => runRouterAction(r, 'test-connection')}
                                                            className="rounded-lg border border-slate-300 bg-white px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                                                        >
                                                            Test
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() =>
                                                                runRouterAction(
                                                                    r,
                                                                    'sync-from-db',
                                                                    `Sync all DB subscriptions to ${r.name}?`,
                                                                )
                                                            }
                                                            className="rounded-lg bg-emerald-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-emerald-700 cursor-pointer"
                                                        >
                                                            Sync DB &rarr; MikroTik
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() =>
                                                                runRouterAction(
                                                                    r,
                                                                    'sync-ips',
                                                                    `Tarik semua Remote Address (PPPoE IP) dari ${r.name} ke database IQBill?`,
                                                                )
                                                            }
                                                            className="rounded-lg border border-sky-200 bg-sky-50 px-2.5 py-1 text-xs font-semibold text-sky-700 hover:bg-sky-100 cursor-pointer"
                                                        >
                                                            Sync IP MikroTik &rarr; DB
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() =>
                                                                runRouterAction(
                                                                    r,
                                                                    'setup-firewall',
                                                                    `Install default isolation firewall rules on ${r.name}?`,
                                                                )
                                                            }
                                                            className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                                                        >
                                                            Setup Firewall
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() => openEdit(r)}
                                                            className="rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-200 cursor-pointer"
                                                        >
                                                            Edit
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() => handleDelete(r)}
                                                            className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                                                        >
                                                            Delete
                                                        </button>
                                                    </div>
                                                </td>
                                            </tr>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                    </div>
                )}

                {/* Pending Router Sync Queue */}
                {pending_subscriptions.length > 0 && (
                    <div className="rounded-2xl border border-amber-200 bg-white shadow-sm overflow-hidden">
                        <div className="flex flex-wrap items-center justify-between gap-3 bg-amber-50/70 border-b border-amber-200 px-5 py-4">
                            <div>
                                <h2 className="text-sm font-bold text-amber-950">
                                    Pending Router Sync Queue ({pending_subscriptions.length})
                                </h2>
                                <p className="text-xs text-amber-800">
                                    Subscriptions waiting for MikroTik provisioning (reconciled automatically every 2
                                    minutes by the scheduler).
                                </p>
                            </div>
                            <div className="flex flex-wrap items-center gap-2">
                                <input
                                    type="search"
                                    value={pendingSearch}
                                    onChange={(e) => setPendingSearch(e.target.value)}
                                    placeholder="Filter pending queue..."
                                    className="rounded-xl border border-amber-300 bg-white px-3 py-1.5 text-xs text-slate-900"
                                />
                                <button
                                    type="button"
                                    onClick={() => router.post('/admin/mikrotik/reconcile-pending')}
                                    className="rounded-xl bg-amber-600 hover:bg-amber-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                                >
                                    Reconcile All Now
                                </button>
                            </div>
                        </div>
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-xs">
                                <thead className="bg-slate-50 text-left uppercase tracking-wider text-slate-500">
                                    <tr>
                                        <SortableTh
                                            label="Customer"
                                            sortKey="customer"
                                            activeKey={pendingSortKey}
                                            direction={pendingSortDir}
                                            onSort={togglePendingSort}
                                            className="px-5 py-3"
                                        />
                                        <SortableTh
                                            label="Router"
                                            sortKey="router"
                                            activeKey={pendingSortKey}
                                            direction={pendingSortDir}
                                            onSort={togglePendingSort}
                                            className="px-5 py-3"
                                        />
                                        <SortableTh
                                            label="Pending Action"
                                            sortKey="action"
                                            activeKey={pendingSortKey}
                                            direction={pendingSortDir}
                                            onSort={togglePendingSort}
                                            className="px-5 py-3"
                                        />
                                        <SortableTh
                                            label="Last Error"
                                            sortKey="error"
                                            activeKey={pendingSortKey}
                                            direction={pendingSortDir}
                                            onSort={togglePendingSort}
                                            className="px-5 py-3"
                                        />
                                        <th className="px-5 py-3 text-right">Action</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {sortedPending.map((s) => (
                                        <tr key={s.id} className="hover:bg-slate-50/60">
                                            <td className="px-5 py-3">
                                                <Link
                                                    href={`/admin/customers/${s.customer_id}`}
                                                    className="font-semibold text-indigo-600 hover:underline"
                                                >
                                                    {s.customer_name}
                                                </Link>
                                                <p className="font-mono text-[11px] text-slate-500">
                                                    {s.service_username}
                                                </p>
                                            </td>
                                            <td className="px-5 py-3 font-medium text-slate-700">{s.router_name}</td>
                                            <td className="px-5 py-3">
                                                <span className="inline-flex rounded-md bg-amber-50 px-2 py-0.5 font-mono text-[11px] font-bold uppercase text-amber-800 ring-1 ring-amber-200">
                                                    {s.pending_action ?? s.sync_status}
                                                </span>
                                            </td>
                                            <td className="px-5 py-3 text-rose-600 max-w-xs truncate">
                                                {s.last_error ?? '-'}
                                            </td>
                                            <td className="px-5 py-3 text-right">
                                                <button
                                                    type="button"
                                                    onClick={() =>
                                                        router.post(`/admin/subscriptions/${s.id}/reconcile`)
                                                    }
                                                    className="rounded-lg bg-slate-900 hover:bg-slate-800 px-3 py-1.5 text-xs font-semibold text-white cursor-pointer"
                                                >
                                                    Sync Now
                                                </button>
                                            </td>
                                        </tr>
                                    ))}
                                    {sortedPending.length === 0 && (
                                        <tr>
                                            <td colSpan={5} className="px-5 py-6 text-center text-slate-500">
                                                No pending subscriptions match your filter.
                                            </td>
                                        </tr>
                                    )}
                                </tbody>
                            </table>
                        </div>
                    </div>
                )}
            </div>

            {/* Add / Edit Router Modal — Exact iqbill-php vertical max-w-lg layout */}
            <Modal
                open={showForm}
                onClose={() => setShowForm(false)}
                title={editing ? `Edit Router: ${editing.name}` : 'Add MikroTik Router'}
                subtitle="Configure RouterOS connection credentials, ports, and isolation parameters."
                maxWidth="lg"
            >
                <form onSubmit={handleSubmit} className="space-y-4">
                    {formErrors.length > 0 && (
                        <div className="rounded-xl border border-rose-200 bg-rose-50 p-3.5 text-xs text-rose-700 space-y-1">
                            {formErrors.map((err, i) => (
                                <p key={i}>{err}</p>
                            ))}
                        </div>
                    )}

                    <div>
                        <label className={LABEL_CLS}>Router Name *</label>
                        <input
                            type="text"
                            required
                            placeholder="NAS-CORE-01"
                            value={form.data.name}
                            onChange={(e) => form.setData('name', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div>
                        <label className={LABEL_CLS}>RouterOS Version &amp; Protocol *</label>
                        <select
                            value={form.data.ros_version_type}
                            onChange={(e) => form.setData('ros_version_type', e.target.value)}
                            className={INPUT_CLS}
                        >
                            <option value="v7">RouterOS v7 (REST API — recommended)</option>
                            <option value="v6">RouterOS v6 (Native Binary API)</option>
                        </select>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>Host / IP / DDNS *</label>
                        <input
                            type="text"
                            required
                            placeholder="192.168.88.1"
                            value={form.data.host}
                            onChange={(e) => form.setData('host', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>

                    <div className="grid grid-cols-3 gap-2">
                        <div>
                            <label className={LABEL_CLS}>API v6</label>
                            <input
                                type="number"
                                min={1}
                                max={65535}
                                value={form.data.api_port}
                                onChange={(e) => form.setData('api_port', Number(e.target.value))}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>REST v7</label>
                            <input
                                type="number"
                                min={1}
                                max={65535}
                                value={form.data.rest_port}
                                onChange={(e) => form.setData('rest_port', Number(e.target.value))}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>SSH</label>
                            <input
                                type="number"
                                min={1}
                                max={65535}
                                value={form.data.ssh_port}
                                onChange={(e) => form.setData('ssh_port', Number(e.target.value))}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-2">
                        <div>
                            <label className={LABEL_CLS}>API Username *</label>
                            <input
                                type="text"
                                required
                                placeholder="api-billing"
                                value={form.data.username}
                                onChange={(e) => form.setData('username', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>API Password {editing ? '(leave blank to keep)' : '*'}</label>
                            <input
                                type="password"
                                required={!editing}
                                placeholder={editing ? 'Leave blank to keep' : 'Password'}
                                value={form.data.password}
                                onChange={(e) => form.setData('password', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-2">
                        <div>
                            <label className={LABEL_CLS}>Isolation Address-List *</label>
                            <input
                                type="text"
                                required
                                placeholder="ISOLIR"
                                value={form.data.isolir_address_list}
                                onChange={(e) => form.setData('isolir_address_list', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Isolation Profile (Optional)</label>
                            <input
                                type="text"
                                placeholder="prof-isolir"
                                value={form.data.isolir_profile_name}
                                onChange={(e) => form.setData('isolir_profile_name', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-5 pt-1">
                        <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer">
                            <input
                                type="checkbox"
                                checked={form.data.use_ssl}
                                onChange={(e) => form.setData('use_ssl', e.target.checked)}
                                className="h-4 w-4 rounded border-slate-300"
                            />
                            Use HTTPS / API-SSL
                        </label>
                        {editing && (
                            <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={form.data.is_active}
                                    onChange={(e) => form.setData('is_active', e.target.checked)}
                                    className="h-4 w-4 rounded border-slate-300"
                                />
                                Active
                            </label>
                        )}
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
                            disabled={form.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Saving...' : editing ? 'Save Changes' : 'Save Router'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
