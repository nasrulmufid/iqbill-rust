import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type PackageRow = {
    id: number;
    code: string;
    name: string;
    description: string | null;
    service_type: string;
    mikrotik_profile_name: string;
    speed_download_mbps: number;
    speed_upload_mbps: number;
    burst_enabled: boolean;
    burst_limit_download: string | null;
    burst_limit_upload: string | null;
    burst_threshold_download: string | null;
    burst_threshold_upload: string | null;
    burst_time_download: number | null;
    burst_time_upload: number | null;
    priority: number | null;
    min_limit_download: string | null;
    min_limit_upload: string | null;
    mikrotik_rate_limit: string;
    price: string;
    tax_rate: string;
    is_active: boolean;
    router_ids: number[];
    subscriptions_count: number;
};

type RouterOption = {
    id: number;
    name: string;
    host: string;
    is_active: boolean;
};

type Props = {
    packages: PackageRow[];
    routers: RouterOption[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

const EMPTY_FORM = {
    code: '',
    name: '',
    description: '',
    mikrotik_profile_name: '',
    speed_download_mbps: 20,
    speed_upload_mbps: 10,
    burst_enabled: false,
    burst_limit_download: '',
    burst_limit_upload: '',
    burst_threshold_download: '',
    burst_threshold_upload: '',
    burst_time_download: '',
    burst_time_upload: '',
    priority: '',
    min_limit_download: '',
    min_limit_upload: '',
    price: '150000',
    tax_rate: '0',
    is_active: true,
    router_ids: [] as number[],
};

function formatKbps(kbps: number): string {
    const rounded = Math.max(1, Math.round(kbps));
    return rounded % 1000 === 0 ? `${rounded / 1000}M` : `${rounded}K`;
}

function formatRupiah(v: string | number): string {
    const n = typeof v === 'number' ? v : Number.parseFloat(v || '0');
    return `Rp ${new Intl.NumberFormat('id-ID').format(Number.isFinite(n) ? n : 0)}`;
}

const PACKAGE_SORT_ACCESSORS = {
    name: (p: PackageRow) => p.name,
    speed: (p: PackageRow) => p.speed_download_mbps,
    routers: (p: PackageRow) => p.router_ids.length,
    price: (p: PackageRow) => Number.parseFloat(p.price || '0'),
    status: (p: PackageRow) => (p.is_active ? 'active' : 'inactive'),
};

export default function PackagesIndex({ packages, routers }: Props) {
    const [editing, setEditing] = useState<PackageRow | null>(null);
    const [showForm, setShowForm] = useState(false);
    const [search, setSearch] = useState('');
    const [statusFilter, setStatusFilter] = useState<'all' | 'active' | 'inactive'>('all');

    const form = useForm({ ...EMPTY_FORM });

    const routersById = useMemo(() => new Map(routers.map((r) => [r.id, r])), [routers]);

    const filteredPackages = useMemo(() => {
        const q = search.trim().toLowerCase();
        return packages.filter((pkg) => {
            if (statusFilter === 'active' && !pkg.is_active) return false;
            if (statusFilter === 'inactive' && pkg.is_active) return false;
            if (!q) return true;
            return (
                pkg.name.toLowerCase().includes(q) ||
                pkg.code.toLowerCase().includes(q) ||
                pkg.mikrotik_profile_name.toLowerCase().includes(q) ||
                pkg.mikrotik_rate_limit.toLowerCase().includes(q)
            );
        });
    }, [packages, search, statusFilter]);

    const {
        sortedItems: sortedPackages,
        sortKey,
        sortDir,
        toggleSort,
    } = useClientSort(filteredPackages, PACKAGE_SORT_ACCESSORS);

    const openCreate = () => {
        setEditing(null);
        form.setData({ ...EMPTY_FORM });
        form.clearErrors();
        setShowForm(true);
    };

    const openEdit = (pkg: PackageRow) => {
        setEditing(pkg);
        form.setData({
            code: pkg.code,
            name: pkg.name,
            description: pkg.description ?? '',
            mikrotik_profile_name: pkg.mikrotik_profile_name,
            speed_download_mbps: pkg.speed_download_mbps,
            speed_upload_mbps: pkg.speed_upload_mbps,
            burst_enabled: pkg.burst_enabled,
            burst_limit_download: pkg.burst_limit_download ?? '',
            burst_limit_upload: pkg.burst_limit_upload ?? '',
            burst_threshold_download: pkg.burst_threshold_download ?? '',
            burst_threshold_upload: pkg.burst_threshold_upload ?? '',
            burst_time_download: pkg.burst_time_download?.toString() ?? '',
            burst_time_upload: pkg.burst_time_upload?.toString() ?? '',
            priority: pkg.priority?.toString() ?? '',
            min_limit_download: pkg.min_limit_download ?? '',
            min_limit_upload: pkg.min_limit_upload ?? '',
            price: pkg.price,
            tax_rate: pkg.tax_rate,
            is_active: pkg.is_active,
            router_ids: pkg.router_ids,
        });
        form.clearErrors();
        setShowForm(true);
    };

    const toggleRouter = (routerId: number) => {
        const exists = form.data.router_ids.includes(routerId);
        form.setData(
            'router_ids',
            exists ? form.data.router_ids.filter((id) => id !== routerId) : [...form.data.router_ids, routerId],
        );
    };

    const autoCalculateBurst = () => {
        const dl = Math.max(1, Number(form.data.speed_download_mbps) || 1);
        const ul = Math.max(1, Number(form.data.speed_upload_mbps) || 1);
        form.setData({
            ...form.data,
            burst_enabled: true,
            burst_limit_download: `${Math.ceil(dl * 1.5)}M`,
            burst_limit_upload: `${Math.ceil(ul * 1.5)}M`,
            burst_threshold_download: formatKbps(dl * 750),
            burst_threshold_upload: formatKbps(ul * 750),
            burst_time_download: '53',
            burst_time_upload: '53',
            priority: '8',
            min_limit_download: formatKbps(dl * 125),
            min_limit_upload: formatKbps(ul * 125),
        });
    };

    const liveRateLimit = useMemo(() => {
        const ul = `${Math.max(1, Number(form.data.speed_upload_mbps) || 1)}M`;
        const dl = `${Math.max(1, Number(form.data.speed_download_mbps) || 1)}M`;
        const base = `${ul}/${dl}`;
        if (!form.data.burst_enabled) return base;
        const blUl = form.data.burst_limit_upload.trim().toUpperCase() || ul;
        const blDl = form.data.burst_limit_download.trim().toUpperCase() || dl;
        const btUl = form.data.burst_threshold_upload.trim().toUpperCase() || ul;
        const btDl = form.data.burst_threshold_download.trim().toUpperCase() || dl;
        const tUl = form.data.burst_time_upload.trim() || '53';
        const tDl = form.data.burst_time_download.trim() || '53';
        const prio = form.data.priority.trim() || '8';
        const minUl = form.data.min_limit_upload.trim().toUpperCase();
        const minDl = form.data.min_limit_download.trim().toUpperCase();
        const limitAt = minUl || minDl ? ` ${minUl || '0'}/${minDl || '0'}` : '';
        return `${base} ${blUl}/${blDl} ${btUl}/${btDl} ${tUl}/${tDl} ${prio}${limitAt}`;
    }, [form.data]);

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            speed_download_mbps: Number(data.speed_download_mbps),
            speed_upload_mbps: Number(data.speed_upload_mbps),
            burst_limit_download: data.burst_limit_download.trim() || null,
            burst_limit_upload: data.burst_limit_upload.trim() || null,
            burst_threshold_download: data.burst_threshold_download.trim() || null,
            burst_threshold_upload: data.burst_threshold_upload.trim() || null,
            burst_time_download: data.burst_time_download ? Number(data.burst_time_download) : null,
            burst_time_upload: data.burst_time_upload ? Number(data.burst_time_upload) : null,
            priority: data.priority ? Number(data.priority) : null,
            min_limit_download: data.min_limit_download.trim() || null,
            min_limit_upload: data.min_limit_upload.trim() || null,
        }));

        if (editing) {
            form.put(`/admin/packages/${editing.id}`, {
                onSuccess: () => setShowForm(false),
            });
        } else {
            form.post('/admin/packages', {
                onSuccess: () => setShowForm(false),
            });
        }
    };

    const handleDelete = (pkg: PackageRow) => {
        if (window.confirm(`Delete package ${pkg.name} (${pkg.code})?`)) {
            router.delete(`/admin/packages/${pkg.id}`);
        }
    };

    const formErrors = Object.values(form.errors);

    return (
        <AppLayout
            title="Internet Service Packages"
            subtitle="Configure bandwidth speed, MikroTik PPPoE profiles, burst limits, pricing, and router availability."
            actions={
                <button
                    type="button"
                    onClick={openCreate}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700 transition cursor-pointer"
                >
                    <svg className="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2.2}>
                        <path strokeLinecap="round" strokeLinejoin="round" d="M12 4v16m8-8H4" />
                    </svg>
                    Add Package
                </button>
            }
        >
            <div className="space-y-4">
                {packages.length > 0 && (
                    <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                        <input
                            type="search"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder="Filter package name, code, PPPoE profile, or rate limit..."
                            className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                        />
                        <select
                            value={statusFilter}
                            onChange={(e) => setStatusFilter(e.target.value as 'all' | 'active' | 'inactive')}
                            className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                        >
                            <option value="all">All Statuses</option>
                            <option value="active">Active</option>
                            <option value="inactive">Inactive</option>
                        </select>
                        {(search || statusFilter !== 'all') && (
                            <button
                                type="button"
                                onClick={() => {
                                    setSearch('');
                                    setStatusFilter('all');
                                }}
                                className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                            >
                                Reset
                            </button>
                        )}
                    </div>
                )}

                {sortedPackages.length === 0 ? (
                    <EmptyState
                        title={packages.length === 0 ? 'No internet packages yet' : 'No matching packages'}
                        description={
                            packages.length === 0
                                ? 'Create your first service package with MikroTik PPPoE profile and monthly pricing.'
                                : 'Adjust your search keyword or status filter.'
                        }
                        action={
                            packages.length === 0 ? (
                                <button
                                    type="button"
                                    onClick={openCreate}
                                    className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                                >
                                    + Add Package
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
                                            label="Package"
                                            sortKey="name"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="Profile & Speed"
                                            sortKey="speed"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="MikroTik Routers"
                                            sortKey="routers"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="Price"
                                            sortKey="price"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <th className="px-5 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {sortedPackages.map((pkg) => (
                                        <tr key={pkg.id} className="hover:bg-slate-50/70">
                                            <td className="px-5 py-3.5">
                                                <p className="font-semibold text-slate-900">{pkg.name}</p>
                                                <p className="font-mono text-xs text-slate-500">
                                                    {pkg.code} &middot; {pkg.service_type.toUpperCase()}
                                                </p>
                                                {pkg.description && (
                                                    <p className="mt-0.5 text-xs text-slate-400 truncate max-w-xs">
                                                        {pkg.description}
                                                    </p>
                                                )}
                                            </td>
                                            <td className="px-5 py-3.5 space-y-1">
                                                <div className="flex flex-wrap items-center gap-1.5">
                                                    <span className="font-mono text-xs font-semibold text-slate-800">
                                                        {pkg.mikrotik_profile_name}
                                                    </span>
                                                    {pkg.burst_enabled && (
                                                        <span className="rounded-full bg-violet-50 px-2 py-0.5 text-[10px] font-bold uppercase text-violet-700 ring-1 ring-violet-200">
                                                            Burst
                                                        </span>
                                                    )}
                                                </div>
                                                <p className="text-xs text-slate-600">
                                                    &darr; {pkg.speed_download_mbps}M / &uarr; {pkg.speed_upload_mbps}M
                                                </p>
                                                <p className="font-mono text-[11px] text-indigo-700">
                                                    {pkg.mikrotik_rate_limit}
                                                </p>
                                            </td>
                                            <td className="px-5 py-3.5">
                                                {pkg.router_ids.length === 0 ? (
                                                    <span className="inline-flex rounded-full bg-slate-100 px-2.5 py-0.5 text-[11px] font-semibold text-slate-700">
                                                        All Routers
                                                    </span>
                                                ) : (
                                                    <div className="flex flex-wrap gap-1 max-w-xs">
                                                        {pkg.router_ids.map((rid) => {
                                                            const r = routersById.get(rid);
                                                            return (
                                                                <span
                                                                    key={rid}
                                                                    title={r?.host}
                                                                    className={`inline-flex rounded-md px-2 py-0.5 text-[11px] font-semibold ${
                                                                        r?.is_active
                                                                            ? 'bg-indigo-50 text-indigo-700 ring-1 ring-indigo-200'
                                                                            : 'bg-slate-100 text-slate-500'
                                                                    }`}
                                                                >
                                                                    {r?.name ?? `#${rid}`}
                                                                </span>
                                                            );
                                                        })}
                                                    </div>
                                                )}
                                            </td>
                                            <td className="px-5 py-3.5 whitespace-nowrap">
                                                <p className="font-semibold text-slate-900">
                                                    {formatRupiah(pkg.price)}
                                                </p>
                                                <p className="text-xs text-slate-500">VAT {pkg.tax_rate}%</p>
                                            </td>
                                            <td className="px-5 py-3.5">
                                                <StatusBadge status={pkg.is_active ? 'active' : 'inactive'} />
                                            </td>
                                            <td className="px-5 py-3.5 text-right whitespace-nowrap">
                                                <div className="inline-flex items-center gap-1.5">
                                                    <button
                                                        type="button"
                                                        onClick={() => openEdit(pkg)}
                                                        className="rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-200 transition cursor-pointer"
                                                    >
                                                        Edit
                                                    </button>
                                                    <button
                                                        type="button"
                                                        onClick={() => handleDelete(pkg)}
                                                        className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 transition cursor-pointer"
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
                    </div>
                )}
            </div>

            {/* Add / Edit Package Modal — Exact iqbill-php layout */}
            <Modal
                open={showForm}
                onClose={() => setShowForm(false)}
                title={editing ? `Edit Package: ${editing.name}` : 'Add Service Package'}
                subtitle="Configure MikroTik PPPoE profile, router availability, optional burst limit, and monthly pricing."
                maxWidth="2xl"
            >
                <form onSubmit={handleSubmit} className="space-y-4">
                    {formErrors.length > 0 && (
                        <div className="rounded-xl border border-rose-200 bg-rose-50 p-3.5 text-xs text-rose-700 space-y-1">
                            {formErrors.map((err, i) => (
                                <p key={i}>{err}</p>
                            ))}
                        </div>
                    )}

                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                        <div>
                            <label className={LABEL_CLS}>Package Code *</label>
                            <input
                                type="text"
                                required
                                placeholder="HOME-7M"
                                value={form.data.code}
                                onChange={(e) => form.setData('code', e.target.value)}
                                className={`${INPUT_CLS} font-mono uppercase`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Package Name *</label>
                            <input
                                type="text"
                                required
                                placeholder="Home Fiber 7 Mbps"
                                value={form.data.name}
                                onChange={(e) => form.setData('name', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>MikroTik Profile Name *</label>
                        <input
                            type="text"
                            required
                            placeholder="prof-home-7m"
                            value={form.data.mikrotik_profile_name}
                            onChange={(e) => form.setData('mikrotik_profile_name', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>

                    {/* Package Router Selector (matching package-router-selector.blade.php) */}
                    <div className="space-y-2">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2">
                                <label className="text-xs font-medium text-slate-600">
                                    MikroTik Routers (Multi-select supported)
                                </label>
                                <span className="inline-flex items-center rounded-full bg-indigo-50 px-2 py-0.5 text-[11px] font-semibold text-indigo-700 ring-1 ring-indigo-200">
                                    {form.data.router_ids.length === 0
                                        ? 'All Routers'
                                        : `${form.data.router_ids.length} selected`}
                                </span>
                            </div>
                            {routers.length > 0 && (
                                <div className="flex items-center gap-2 text-[11px] font-semibold">
                                    <button
                                        type="button"
                                        onClick={() =>
                                            form.setData(
                                                'router_ids',
                                                routers.map((r) => r.id),
                                            )
                                        }
                                        className="text-indigo-600 hover:underline cursor-pointer"
                                    >
                                        Select All
                                    </button>
                                    <span className="text-slate-300">&middot;</span>
                                    <button
                                        type="button"
                                        onClick={() => form.setData('router_ids', [])}
                                        className="text-slate-500 hover:underline cursor-pointer"
                                    >
                                        Reset (All)
                                    </button>
                                </div>
                            )}
                        </div>

                        {routers.length === 0 ? (
                            <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-800">
                                No MikroTik routers registered yet. This package will be available on all routers once
                                added.
                            </div>
                        ) : (
                            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 max-h-36 overflow-y-auto rounded-xl border border-slate-200 bg-slate-50/70 p-2.5">
                                {routers.map((r) => {
                                    const checked = form.data.router_ids.includes(r.id);
                                    return (
                                        <label
                                            key={r.id}
                                            className={`flex items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs cursor-pointer transition ${
                                                checked
                                                    ? 'border-indigo-400 bg-indigo-50/70 text-indigo-900'
                                                    : 'border-slate-200 bg-white text-slate-700 hover:bg-slate-50'
                                            }`}
                                        >
                                            <span className="flex items-center gap-2 min-w-0">
                                                <input
                                                    type="checkbox"
                                                    checked={checked}
                                                    onChange={() => toggleRouter(r.id)}
                                                    className="h-4 w-4 rounded border-slate-300"
                                                />
                                                <span className="truncate font-semibold">{r.name}</span>
                                            </span>
                                            <span className="flex items-center gap-1 shrink-0">
                                                <span className="rounded bg-slate-100 px-1.5 py-0.5 font-mono text-[10px] text-slate-600">
                                                    {r.host}
                                                </span>
                                                {!r.is_active && (
                                                    <span className="rounded bg-rose-50 px-1.5 py-0.5 text-[10px] font-semibold text-rose-700">
                                                        Off
                                                    </span>
                                                )}
                                            </span>
                                        </label>
                                    );
                                })}
                            </div>
                        )}
                        <p className="text-[11px] text-slate-400">
                            Leave unchecked to make this package available across all active MikroTik routers.
                        </p>
                    </div>

                    <div className="grid grid-cols-2 gap-3">
                        <div>
                            <label className={LABEL_CLS}>Download (Mbps) *</label>
                            <input
                                type="number"
                                min={1}
                                max={10000}
                                required
                                value={form.data.speed_download_mbps}
                                onChange={(e) => form.setData('speed_download_mbps', Number(e.target.value))}
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Upload (Mbps) *</label>
                            <input
                                type="number"
                                min={1}
                                max={10000}
                                required
                                value={form.data.speed_upload_mbps}
                                onChange={(e) => form.setData('speed_upload_mbps', Number(e.target.value))}
                                className={INPUT_CLS}
                            />
                        </div>
                    </div>

                    {/* Burst Limit Card */}
                    <div className="rounded-xl border border-slate-200 bg-slate-50/70 p-3.5 space-y-3">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <label className="inline-flex items-center gap-2 text-xs font-semibold text-slate-800 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={form.data.burst_enabled}
                                    onChange={(e) => form.setData('burst_enabled', e.target.checked)}
                                    className="h-4 w-4 rounded border-slate-300"
                                />
                                Enable MikroTik Burst Limit
                            </label>
                            <button
                                type="button"
                                onClick={autoCalculateBurst}
                                className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-[11px] font-semibold text-indigo-700 hover:bg-indigo-100 transition cursor-pointer"
                            >
                                Auto-Calculate Burst
                            </button>
                        </div>

                        {form.data.burst_enabled && (
                            <div className="space-y-3 pt-1">
                                <div className="grid grid-cols-2 gap-3">
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Limit Download (e.g. 11M)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="11M"
                                            value={form.data.burst_limit_download}
                                            onChange={(e) => form.setData('burst_limit_download', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Limit Upload (e.g. 11M)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="11M"
                                            value={form.data.burst_limit_upload}
                                            onChange={(e) => form.setData('burst_limit_upload', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                </div>

                                <div className="grid grid-cols-2 gap-3">
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Threshold Download (e.g. 5250K)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="5250K"
                                            value={form.data.burst_threshold_download}
                                            onChange={(e) => form.setData('burst_threshold_download', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Threshold Upload (e.g. 5250K)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="5250K"
                                            value={form.data.burst_threshold_upload}
                                            onChange={(e) => form.setData('burst_threshold_upload', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                </div>

                                <div className="grid grid-cols-3 gap-3">
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Time DL (sec)
                                        </label>
                                        <input
                                            type="number"
                                            min={1}
                                            placeholder="53"
                                            value={form.data.burst_time_download}
                                            onChange={(e) => form.setData('burst_time_download', e.target.value)}
                                            className={`${INPUT_CLS} font-mono text-xs`}
                                        />
                                    </div>
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Burst Time UL (sec)
                                        </label>
                                        <input
                                            type="number"
                                            min={1}
                                            placeholder="53"
                                            value={form.data.burst_time_upload}
                                            onChange={(e) => form.setData('burst_time_upload', e.target.value)}
                                            className={`${INPUT_CLS} font-mono text-xs`}
                                        />
                                    </div>
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Priority (1–8)
                                        </label>
                                        <input
                                            type="number"
                                            min={1}
                                            max={8}
                                            placeholder="8"
                                            value={form.data.priority}
                                            onChange={(e) => form.setData('priority', e.target.value)}
                                            className={`${INPUT_CLS} font-mono text-xs`}
                                        />
                                    </div>
                                </div>

                                <div className="grid grid-cols-2 gap-3">
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Limit At Download (optional, e.g. 875K)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="875K"
                                            value={form.data.min_limit_download}
                                            onChange={(e) => form.setData('min_limit_download', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                    <div>
                                        <label className="block text-[11px] font-medium text-slate-600">
                                            Limit At Upload (optional, e.g. 875K)
                                        </label>
                                        <input
                                            type="text"
                                            placeholder="875K"
                                            value={form.data.min_limit_upload}
                                            onChange={(e) => form.setData('min_limit_upload', e.target.value)}
                                            className={`${INPUT_CLS} font-mono uppercase text-xs`}
                                        />
                                    </div>
                                </div>
                            </div>
                        )}

                        <div className="rounded-lg bg-slate-900 px-3 py-2 text-[11px] text-slate-200 flex flex-wrap items-center justify-between gap-2">
                            <span>MikroTik rate-limit (UL/DL):</span>
                            <span className="font-mono font-semibold text-emerald-300">{liveRateLimit}</span>
                        </div>
                    </div>

                    <div className="grid grid-cols-2 gap-3">
                        <div>
                            <label className={LABEL_CLS}>Price (IDR) *</label>
                            <input
                                type="number"
                                min={0}
                                required
                                value={form.data.price}
                                onChange={(e) => form.setData('price', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>VAT (%)</label>
                            <input
                                type="number"
                                min={0}
                                max={100}
                                step="0.01"
                                value={form.data.tax_rate}
                                onChange={(e) => form.setData('tax_rate', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>Package Description (Optional)</label>
                        <textarea
                            rows={2}
                            placeholder="Suitable for residential browsing, streaming, and remote work."
                            value={form.data.description}
                            onChange={(e) => form.setData('description', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    {editing && (
                        <label className="inline-flex items-center gap-2 text-xs font-semibold text-slate-700 cursor-pointer">
                            <input
                                type="checkbox"
                                checked={form.data.is_active}
                                onChange={(e) => form.setData('is_active', e.target.checked)}
                                className="h-4 w-4 rounded border-slate-300"
                            />
                            Active Package
                        </label>
                    )}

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
                            {form.processing ? 'Saving...' : editing ? 'Save Changes' : 'Save Package'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
