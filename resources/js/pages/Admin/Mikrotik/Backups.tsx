import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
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

export default function MikrotikBackups({ backups, routers }: Props) {
    const [showModal, setShowModal] = useState(false);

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

            {backups.length === 0 ? (
                <EmptyState
                    title="No backup files yet"
                    description="Click the button below to take your first .rsc configuration snapshot from a MikroTik router."
                    action={
                        routers.length > 0 ? (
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
                                <th className="px-5 py-3">Router &amp; File</th>
                                <th className="px-5 py-3">Size</th>
                                <th className="px-5 py-3">Date</th>
                                <th className="px-5 py-3 text-right">Actions</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {backups.map((b) => (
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
