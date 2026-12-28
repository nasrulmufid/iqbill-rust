import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import AppLayout from '../../../layouts/AppLayout';

type BackupRow = {
    id: number;
    router_name: string;
    backup_type: string;
    filename: string;
    file_size_bytes: number;
    notes: string | null;
    created_at: string | null;
};

type RouterOption = {
    id: number;
    name: string;
    host: string;
};

type Props = {
    backups: BackupRow[];
    routers: RouterOption[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

function formatBytes(bytes: number): string {
    if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${bytes} B`;
}

const BACKUP_SORT_ACCESSORS = {
    filename: (b: BackupRow) => b.filename,
    size: (b: BackupRow) => b.file_size_bytes,
    created_at: (b: BackupRow) => b.created_at,
};

export default function MikrotikBackups({ backups, routers }: Props) {
    const [showModal, setShowModal] = useState(false);
    const [search, setSearch] = useState('');
    const [routerFilter, setRouterFilter] = useState('');

    const routerNames = useMemo(() => Array.from(new Set(backups.map((b) => b.router_name))).sort(), [backups]);

    const filteredBackups = useMemo(() => {
        const q = search.trim().toLowerCase();
        return backups.filter((b) => {
            if (routerFilter && b.router_name !== routerFilter) return false;
            if (!q) return true;
            return (
                b.filename.toLowerCase().includes(q) ||
                b.router_name.toLowerCase().includes(q) ||
                (b.notes ?? '').toLowerCase().includes(q)
            );
        });
    }, [backups, search, routerFilter]);

    const {
        sortedItems: sortedBackups,
        sortKey,
        sortDir,
        toggleSort,
    } = useClientSort(filteredBackups, BACKUP_SORT_ACCESSORS);

    const form = useForm({
        mikrotik_router_id: routers[0]?.id ?? 0,
        notes: '',
    });

    const handleCreate = (e: FormEvent) => {
        e.preventDefault();
        form.post('/admin/mikrotik/backups', {
            onSuccess: () => {
                setShowModal(false);
                form.reset('notes');
            },
        });
    };

    const handleDelete = (b: BackupRow) => {
        if (window.confirm(`Delete router backup ${b.filename}?`)) {
            router.delete(`/admin/mikrotik/backups/${b.id}`);
        }
    };

    return (
        <AppLayout
            title="MikroTik Configuration Backups (.rsc)"
            subtitle="Export .rsc configuration scripts directly from MikroTik v6 or v7 routers into secure storage."
            actions={
                <button
                    type="button"
                    onClick={() => setShowModal(true)}
                    disabled={routers.length === 0}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-50 px-4 py-2 text-sm font-semibold text-white shadow-sm transition cursor-pointer"
                >
                    <svg className="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2.2}>
                        <path strokeLinecap="round" strokeLinejoin="round" d="M12 4v16m8-8H4" />
                    </svg>
                    Create .rsc Backup
                </button>
            }
        >
            <Modal
                open={showModal}
                onClose={() => setShowModal(false)}
                title="Create New Backup (.rsc)"
                subtitle="Export configuration script directly from MikroTik."
                maxWidth="md"
            >
                <form onSubmit={handleCreate} className="space-y-4">
                    <div>
                        <label className={LABEL_CLS}>Select MikroTik Router *</label>
                        <select
                            required
                            value={form.data.mikrotik_router_id}
                            onChange={(e) => form.setData('mikrotik_router_id', Number(e.target.value))}
                            className={INPUT_CLS}
                        >
                            <option value="">-- Select Router --</option>
                            {routers.map((r) => (
                                <option key={r.id} value={r.id}>
                                    {r.name} ({r.host})
                                </option>
                            ))}
                        </select>
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Backup Notes (Optional)</label>
                        <input
                            type="text"
                            value={form.data.notes}
                            onChange={(e) => form.setData('notes', e.target.value)}
                            placeholder="e.g. Before firewall change"
                            className={INPUT_CLS}
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-3 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowModal(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Exporting...' : 'Export & Save .rsc'}
                        </button>
                    </div>
                </form>
            </Modal>

            {backups.length > 0 && (
                <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <input
                        type="search"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Filter filename, router, or notes..."
                        className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
                    {routerNames.length > 0 && (
                        <select
                            value={routerFilter}
                            onChange={(e) => setRouterFilter(e.target.value)}
                            className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                        >
                            <option value="">All Routers</option>
                            {routerNames.map((name) => (
                                <option key={name} value={name}>
                                    {name}
                                </option>
                            ))}
                        </select>
                    )}
                    {(search || routerFilter) && (
                        <button
                            type="button"
                            onClick={() => {
                                setSearch('');
                                setRouterFilter('');
                            }}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                </div>
            )}

            {sortedBackups.length === 0 ? (
                <EmptyState
                    title={backups.length === 0 ? 'No backup files yet' : 'No matching backup files'}
                    description={
                        backups.length === 0
                            ? 'Click the button below to take your first .rsc configuration snapshot from a MikroTik router.'
                            : 'Adjust your search keyword or router filter.'
                    }
                    action={
                        backups.length === 0 && routers.length > 0 ? (
                            <button
                                type="button"
                                onClick={() => setShowModal(true)}
                                className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                            >
                                + Create .rsc Backup
                            </button>
                        ) : undefined
                    }
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-100 text-sm">
                        <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                            <tr>
                                <SortableTh
                                    label="Router & File"
                                    sortKey="filename"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-5 py-3"
                                />
                                <SortableTh
                                    label="Size"
                                    sortKey="size"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-5 py-3"
                                />
                                <SortableTh
                                    label="Date"
                                    sortKey="created_at"
                                    activeKey={sortKey}
                                    direction={sortDir}
                                    onSort={toggleSort}
                                    className="px-5 py-3"
                                />
                                <th className="px-5 py-3 text-right">Actions</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedBackups.map((b) => (
                                <tr key={b.id} className="hover:bg-slate-50/70">
                                    <td className="px-5 py-3">
                                        <p className="font-mono text-xs font-semibold text-slate-900">{b.filename}</p>
                                        <p className="text-xs text-slate-500">
                                            {b.router_name}
                                            {b.notes ? ` · ${b.notes}` : ''}
                                        </p>
                                    </td>
                                    <td className="px-5 py-3 font-mono text-xs text-slate-600 whitespace-nowrap">
                                        {formatBytes(b.file_size_bytes)}
                                    </td>
                                    <td className="px-5 py-3 font-mono text-xs text-slate-500 whitespace-nowrap">
                                        {b.created_at ?? '-'}
                                    </td>
                                    <td className="px-5 py-3 text-right whitespace-nowrap">
                                        <div className="inline-flex items-center gap-1.5">
                                            <a
                                                href={`/admin/mikrotik/backups/${b.id}/download`}
                                                className="rounded-lg bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 transition"
                                            >
                                                Download
                                            </a>
                                            <button
                                                type="button"
                                                onClick={() => handleDelete(b)}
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
            )}
        </AppLayout>
    );
}
