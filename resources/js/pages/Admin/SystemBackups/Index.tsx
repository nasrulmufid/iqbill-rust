import { router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout, { notifyCopy } from '../../../layouts/AppLayout';

type BackupRow = {
    id: number;
    scope: string;
    trigger_source: string;
    filename: string;
    file_size_bytes: number;
    checksum_sha256: string;
    encryption_cipher: string;
    tables_count: number;
    records_count: number;
    notes: string | null;
    telegram_sent_at: string | null;
    created_at: string | null;
};

type ScheduleProps = {
    auto_backup_enabled: boolean;
    auto_backup_scope: string;
    auto_backup_schedule: string;
    auto_backup_time: string;
    auto_backup_day_of_week: number;
    auto_backup_day_of_month: number;
    auto_backup_retention_count: number;
    has_passphrase: boolean;
    auto_backup_send_telegram: boolean;
    auto_backup_telegram_chat_id: string | null;
    auto_backup_last_run_at: string | null;
    auto_backup_last_status: string | null;
    auto_backup_last_error: string | null;
};

type AuditRow = {
    id: number;
    action: string;
    new_values: Record<string, unknown> | null;
    created_at: string | null;
};

type Props = {
    backups: BackupRow[];
    storage_stats?: { total_count: number; total_size_bytes: number };
    backup_audits?: AuditRow[];
    schedule: ScheduleProps;
};

function generateStrongKey(): string {
    const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*';
    const arr = new Uint8Array(20);
    crypto.getRandomValues(arr);
    return Array.from(arr, (b) => chars[b % chars.length]).join('');
}

const SYS_BACKUP_SORT_ACCESSORS = {
    filename: (b: BackupRow) => b.filename,
    scope: (b: BackupRow) => `${b.scope} ${b.trigger_source}`,
    contents: (b: BackupRow) => b.records_count,
    checksum: (b: BackupRow) => b.checksum_sha256,
};

const SYS_AUDIT_SORT_ACCESSORS = {
    action: (a: AuditRow) => a.action,
    details: (a: AuditRow) => (a.new_values ? JSON.stringify(a.new_values) : ''),
    created_at: (a: AuditRow) => a.created_at,
};

export default function SystemBackupsIndex({ backups, storage_stats, backup_audits = [], schedule }: Props) {
    const [showCreateModal, setShowCreateModal] = useState(false);
    const [showUploadModal, setShowUploadModal] = useState(false);
    const [restoreTarget, setRestoreTarget] = useState<BackupRow | null>(null);
    const [restorePassphrase, setRestorePassphrase] = useState('');
    const [backupSearch, setBackupSearch] = useState('');
    const [scopeFilter, setScopeFilter] = useState('');
    const [auditSearch, setAuditSearch] = useState('');

    const filteredBackups = useMemo(() => {
        const q = backupSearch.trim().toLowerCase();
        return backups.filter((b) => {
            if (scopeFilter && b.scope !== scopeFilter) return false;
            if (!q) return true;
            return (
                b.filename.toLowerCase().includes(q) ||
                b.scope.toLowerCase().includes(q) ||
                b.trigger_source.toLowerCase().includes(q) ||
                b.checksum_sha256.toLowerCase().includes(q) ||
                (b.notes ?? '').toLowerCase().includes(q)
            );
        });
    }, [backups, backupSearch, scopeFilter]);

    const {
        sortedItems: sortedBackups,
        sortKey: backupSortKey,
        sortDir: backupSortDir,
        toggleSort: toggleBackupSort,
    } = useClientSort(filteredBackups, SYS_BACKUP_SORT_ACCESSORS);

    const filteredAudits = useMemo(() => {
        const q = auditSearch.trim().toLowerCase();
        if (!q) return backup_audits;
        return backup_audits.filter(
            (a) =>
                a.action.toLowerCase().includes(q) ||
                (a.new_values ? JSON.stringify(a.new_values).toLowerCase().includes(q) : false),
        );
    }, [backup_audits, auditSearch]);

    const {
        sortedItems: sortedAudits,
        sortKey: auditSortKey,
        sortDir: auditSortDir,
        toggleSort: toggleAuditSort,
    } = useClientSort(filteredAudits, SYS_AUDIT_SORT_ACCESSORS);

    const createForm = useForm({
        scope: 'full',
        passphrase: '',
        notes: '',
    });

    const scheduleForm = useForm({
        auto_backup_enabled: schedule.auto_backup_enabled,
        auto_backup_scope: schedule.auto_backup_scope,
        auto_backup_schedule: schedule.auto_backup_schedule,
        auto_backup_time: schedule.auto_backup_time,
        auto_backup_day_of_week: schedule.auto_backup_day_of_week,
        auto_backup_day_of_month: schedule.auto_backup_day_of_month,
        auto_backup_retention_count: schedule.auto_backup_retention_count,
        auto_backup_passphrase: '',
        auto_backup_send_telegram: schedule.auto_backup_send_telegram,
        auto_backup_telegram_chat_id: schedule.auto_backup_telegram_chat_id ?? '',
    });

    const uploadForm = useForm<{ file: File | null; passphrase: string }>({
        file: null,
        passphrase: '',
    });

    const totalSizeKb = (
        (storage_stats?.total_size_bytes ?? backups.reduce((a, b) => a + b.file_size_bytes, 0)) / 1024
    ).toFixed(1);

    const handleCreate = (e: FormEvent) => {
        e.preventDefault();
        createForm.post('/admin/system-backups', {
            onSuccess: () => {
                setShowCreateModal(false);
                createForm.reset('passphrase', 'notes');
            },
        });
    };

    const handleSchedule = (e: FormEvent) => {
        e.preventDefault();
        scheduleForm.put('/admin/system-backups/schedule', {
            onSuccess: () => scheduleForm.setData('auto_backup_passphrase', ''),
        });
    };

    const handleRestoreUpload = (e: FormEvent) => {
        e.preventDefault();
        if (!uploadForm.data.file) return;
        uploadForm.post('/admin/system-backups/restore-upload', {
            forceFormData: true,
            onSuccess: () => {
                setShowUploadModal(false);
                uploadForm.reset();
            },
        });
    };

    const handleRestoreStored = (e: FormEvent) => {
        e.preventDefault();
        if (!restoreTarget) return;
        router.post(
            `/admin/system-backups/${restoreTarget.id}/restore`,
            { passphrase: restorePassphrase },
            {
                onSuccess: () => {
                    setRestoreTarget(null);
                    setRestorePassphrase('');
                },
            },
        );
    };

    const handleDelete = (b: BackupRow) => {
        if (window.confirm(`Delete backup archive ${b.filename}?`)) {
            router.delete(`/admin/system-backups/${b.id}`);
        }
    };

    return (
        <AppLayout
            title="System Backup & Restore"
            subtitle="Create AES-256-GCM encrypted backups of the database and application configuration, schedule automated Telegram delivery, or restore securely."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        onClick={() => setShowUploadModal(true)}
                        className="rounded-xl border border-amber-300 bg-amber-50 hover:bg-amber-100 px-3.5 py-2 text-sm font-semibold text-amber-800 cursor-pointer"
                    >
                        Restore from File
                    </button>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/system-backups/run-now')}
                        className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3.5 py-2 text-sm font-semibold text-indigo-700 cursor-pointer"
                    >
                        Run Auto Backup Now
                    </button>
                    <button
                        type="button"
                        onClick={() => setShowCreateModal(true)}
                        className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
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
                        Create Encrypted Backup
                    </button>
                </div>
            }
        >
            {/* Security Posture Banner — Light Indigo Callout matching backups/index.blade.php */}
            <div className="rounded-2xl border border-indigo-200 bg-indigo-50/70 p-4 text-xs text-indigo-950 flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-indigo-600 text-white">
                        <svg className="h-5 w-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2}>
                            <path
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                d="M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"
                            />
                        </svg>
                    </div>
                    <div className="space-y-0.5">
                        <p className="font-bold text-indigo-950">End-to-End Encrypted &amp; Cross-Server Portable</p>
                        <p className="text-indigo-900/90">
                            All system archives (<code className="font-mono">.iqb</code>) are compressed and encrypted
                            at rest with authenticated AES-256 + SHA-256 integrity verification. Downloads enforce{' '}
                            <code className="font-mono">no-store</code>.
                        </p>
                    </div>
                </div>
                <StatusBadge
                    status={schedule.auto_backup_enabled ? 'active' : 'pending'}
                    label={schedule.auto_backup_enabled ? 'Auto-Backup Active' : 'Manual Only'}
                />
            </div>

            {/* 4 Summary KPI Cards */}
            <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
                <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <p className="text-xs text-slate-500">Stored Archives</p>
                    <p className="mt-1 text-2xl font-bold font-mono text-slate-900">{backups.length}</p>
                </div>
                <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <p className="text-xs text-slate-500">Total Archive Size</p>
                    <p className="mt-1 text-2xl font-bold font-mono text-indigo-700">{totalSizeKb} KB</p>
                </div>
                <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <p className="text-xs text-slate-500">Schedule Policy</p>
                    <p className="mt-1 text-sm font-bold text-slate-900 uppercase">
                        {schedule.auto_backup_schedule} · {schedule.auto_backup_time} WIB
                    </p>
                    <p className="text-[11px] text-slate-500">Keep last {schedule.auto_backup_retention_count}</p>
                </div>
                <div className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <p className="text-xs text-slate-500">Last Auto-Backup</p>
                    <p className="mt-1 text-xs font-mono font-semibold text-slate-900">
                        {schedule.auto_backup_last_run_at ?? 'Never'}
                    </p>
                    {schedule.auto_backup_last_status && (
                        <div className="mt-1">
                            <StatusBadge status={schedule.auto_backup_last_status} />
                        </div>
                    )}
                </div>
            </div>

            {/* Automated Schedule Config */}
            <form
                onSubmit={handleSchedule}
                className="rounded-2xl border border-slate-200/80 bg-white p-5 shadow-sm space-y-4"
            >
                <h2 className="text-sm font-bold text-slate-900">Automated Backup Schedule (Asia/Jakarta)</h2>
                {schedule.auto_backup_last_error && (
                    <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-900">
                        <strong>Last Auto-Backup Notice:</strong> {schedule.auto_backup_last_error}
                    </div>
                )}
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Backup Scope</label>
                        <select
                            value={scheduleForm.data.auto_backup_scope}
                            onChange={(e) => scheduleForm.setData('auto_backup_scope', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm"
                        >
                            <option value="full">Full (Database + Config)</option>
                            <option value="database">Database Only</option>
                            <option value="config">App Configuration Only</option>
                        </select>
                    </div>
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Schedule Frequency</label>
                        <select
                            value={scheduleForm.data.auto_backup_schedule}
                            onChange={(e) => scheduleForm.setData('auto_backup_schedule', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm"
                        >
                            <option value="daily">Daily</option>
                            <option value="weekly">Weekly</option>
                            <option value="monthly">Monthly</option>
                        </select>
                    </div>
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Run Time (WIB, 24h)</label>
                        <input
                            type="time"
                            value={scheduleForm.data.auto_backup_time}
                            onChange={(e) => scheduleForm.setData('auto_backup_time', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm font-mono"
                        />
                    </div>
                    {scheduleForm.data.auto_backup_schedule === 'weekly' && (
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Day of Week</label>
                            <select
                                value={scheduleForm.data.auto_backup_day_of_week}
                                onChange={(e) =>
                                    scheduleForm.setData('auto_backup_day_of_week', Number(e.target.value))
                                }
                                className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm"
                            >
                                <option value={0}>Sunday</option>
                                <option value={1}>Monday</option>
                                <option value={2}>Tuesday</option>
                                <option value={3}>Wednesday</option>
                                <option value={4}>Thursday</option>
                                <option value={5}>Friday</option>
                                <option value={6}>Saturday</option>
                            </select>
                        </div>
                    )}
                    {scheduleForm.data.auto_backup_schedule === 'monthly' && (
                        <div>
                            <label className="block text-xs font-medium text-slate-700 mb-1">Day of Month (1–28)</label>
                            <input
                                type="number"
                                min={1}
                                max={28}
                                value={scheduleForm.data.auto_backup_day_of_month}
                                onChange={(e) =>
                                    scheduleForm.setData('auto_backup_day_of_month', Number(e.target.value))
                                }
                                className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm font-mono"
                            />
                        </div>
                    )}
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Local Retention (Auto Backups)
                        </label>
                        <input
                            type="number"
                            min={1}
                            max={90}
                            value={scheduleForm.data.auto_backup_retention_count}
                            onChange={(e) =>
                                scheduleForm.setData('auto_backup_retention_count', Number(e.target.value))
                            }
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm font-mono"
                        />
                    </div>
                    <div className="sm:col-span-2">
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Auto Passphrase {schedule.has_passphrase && '(saved — blank to keep)'}
                        </label>
                        <div className="flex gap-2">
                            <input
                                type="password"
                                value={scheduleForm.data.auto_backup_passphrase}
                                onChange={(e) => scheduleForm.setData('auto_backup_passphrase', e.target.value)}
                                className="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            />
                            <button
                                type="button"
                                onClick={() => {
                                    const k = generateStrongKey();
                                    scheduleForm.setData('auto_backup_passphrase', k);
                                    void navigator.clipboard
                                        .writeText(k)
                                        .then(() => notifyCopy('Generated strong key & copied!'));
                                }}
                                className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3 py-2 text-xs font-semibold text-indigo-700 cursor-pointer"
                            >
                                Generate Strong Key
                            </button>
                        </div>
                    </div>
                    <div className="sm:col-span-2">
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Telegram Chat ID Override
                        </label>
                        <input
                            type="text"
                            value={scheduleForm.data.auto_backup_telegram_chat_id}
                            onChange={(e) => scheduleForm.setData('auto_backup_telegram_chat_id', e.target.value)}
                            placeholder="Uses default Telegram Chat ID if blank"
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm font-mono"
                        />
                    </div>
                </div>
                <div className="flex flex-wrap items-center justify-between gap-4 pt-2 border-t border-slate-100">
                    <div className="flex flex-wrap items-center gap-6">
                        <label className="flex items-center gap-2 text-xs font-medium text-slate-700">
                            <input
                                type="checkbox"
                                checked={scheduleForm.data.auto_backup_enabled}
                                onChange={(e) => scheduleForm.setData('auto_backup_enabled', e.target.checked)}
                            />
                            Enable Automated Backups
                        </label>
                        <label className="flex items-center gap-2 text-xs font-medium text-slate-700">
                            <input
                                type="checkbox"
                                checked={scheduleForm.data.auto_backup_send_telegram}
                                onChange={(e) => scheduleForm.setData('auto_backup_send_telegram', e.target.checked)}
                            />
                            Deliver to Telegram Automatically
                        </label>
                    </div>
                    <button
                        type="submit"
                        disabled={scheduleForm.processing}
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                    >
                        {scheduleForm.processing ? 'Saving...' : 'Save Schedule'}
                    </button>
                </div>
            </form>

            {/* Stored Backups Table */}
            {backups.length > 0 && (
                <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm">
                    <input
                        type="search"
                        value={backupSearch}
                        onChange={(e) => setBackupSearch(e.target.value)}
                        placeholder="Filter archive filename, notes, or SHA-256..."
                        className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
                    <select
                        value={scopeFilter}
                        onChange={(e) => setScopeFilter(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Scopes</option>
                        <option value="full">Full</option>
                        <option value="database">Database</option>
                        <option value="config">Config</option>
                    </select>
                    {(backupSearch || scopeFilter) && (
                        <button
                            type="button"
                            onClick={() => {
                                setBackupSearch('');
                                setScopeFilter('');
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
                    title={backups.length === 0 ? 'No Encrypted System Backups Yet' : 'No Matching Backups'}
                    description={
                        backups.length === 0
                            ? 'Create a manual encrypted archive or enable automated scheduled backups above.'
                            : 'Adjust your search keyword or scope filter.'
                    }
                    action={
                        backups.length === 0 ? (
                            <button
                                type="button"
                                onClick={() => setShowCreateModal(true)}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                            >
                                + Create Encrypted Backup
                            </button>
                        ) : undefined
                    }
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                    <table className="min-w-full divide-y divide-slate-100 text-xs">
                        <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                            <tr>
                                <SortableTh
                                    label="Archive"
                                    sortKey="filename"
                                    activeKey={backupSortKey}
                                    direction={backupSortDir}
                                    onSort={toggleBackupSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Scope / Source"
                                    sortKey="scope"
                                    activeKey={backupSortKey}
                                    direction={backupSortDir}
                                    onSort={toggleBackupSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="Contents"
                                    sortKey="contents"
                                    activeKey={backupSortKey}
                                    direction={backupSortDir}
                                    onSort={toggleBackupSort}
                                    className="px-4 py-3"
                                />
                                <SortableTh
                                    label="SHA-256"
                                    sortKey="checksum"
                                    activeKey={backupSortKey}
                                    direction={backupSortDir}
                                    onSort={toggleBackupSort}
                                    className="px-4 py-3"
                                />
                                <th className="px-4 py-3 text-right">Actions</th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedBackups.map((b) => (
                                <tr key={b.id} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-3">
                                        <p className="font-mono font-semibold text-slate-900">{b.filename}</p>
                                        <p className="text-[11px] text-slate-500">
                                            {(b.file_size_bytes / 1024).toFixed(1)} KB · {b.created_at ?? '-'}
                                        </p>
                                        {b.notes && <p className="text-slate-600 mt-0.5">{b.notes}</p>}
                                    </td>
                                    <td className="px-4 py-3">
                                        <span className="uppercase font-semibold text-slate-800">{b.scope}</span> ·{' '}
                                        {b.trigger_source}
                                        {b.telegram_sent_at && (
                                            <p className="text-[11px] text-emerald-700 font-medium">
                                                Delivered to Telegram
                                            </p>
                                        )}
                                    </td>
                                    <td className="px-4 py-3 text-slate-600">
                                        {b.tables_count} tables · {b.records_count} records
                                    </td>
                                    <td className="px-4 py-3 font-mono text-[11px] text-slate-500">
                                        {b.checksum_sha256.slice(0, 14)}…
                                    </td>
                                    <td className="px-4 py-3 text-right space-x-2.5">
                                        <a
                                            href={`/admin/system-backups/${b.id}/download`}
                                            className="font-semibold text-indigo-600 hover:underline"
                                        >
                                            Download
                                        </a>
                                        <button
                                            type="button"
                                            onClick={() => router.post(`/admin/system-backups/${b.id}/send-telegram`)}
                                            className="font-semibold text-sky-700 hover:underline cursor-pointer"
                                        >
                                            Telegram
                                        </button>
                                        <button
                                            type="button"
                                            onClick={() => {
                                                setRestoreTarget(b);
                                                setRestorePassphrase('');
                                            }}
                                            className="font-semibold text-amber-700 hover:underline cursor-pointer"
                                        >
                                            Restore
                                        </button>
                                        <button
                                            type="button"
                                            onClick={() => handleDelete(b)}
                                            className="font-semibold text-rose-600 hover:underline cursor-pointer"
                                        >
                                            Delete
                                        </button>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            {/* Backup & Restore Audit Log Table */}
            {backup_audits.length > 0 && (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                    <div className="border-b border-slate-100 px-5 py-3.5 flex flex-wrap items-center justify-between gap-2">
                        <h2 className="text-sm font-bold text-slate-900">Backup &amp; Restore Audit Log</h2>
                        <input
                            type="search"
                            value={auditSearch}
                            onChange={(e) => setAuditSearch(e.target.value)}
                            placeholder="Filter event or details..."
                            className="rounded-xl border border-slate-300 bg-white px-3 py-1 text-xs text-slate-900"
                        />
                    </div>
                    <table className="min-w-full divide-y divide-slate-100 text-xs">
                        <thead className="bg-slate-50 text-left text-[11px] font-semibold uppercase text-slate-500">
                            <tr>
                                <SortableTh
                                    label="Event"
                                    sortKey="action"
                                    activeKey={auditSortKey}
                                    direction={auditSortDir}
                                    onSort={toggleAuditSort}
                                    className="px-4 py-2.5"
                                />
                                <SortableTh
                                    label="Details"
                                    sortKey="details"
                                    activeKey={auditSortKey}
                                    direction={auditSortDir}
                                    onSort={toggleAuditSort}
                                    className="px-4 py-2.5"
                                />
                                <SortableTh
                                    label="Timestamp"
                                    sortKey="created_at"
                                    activeKey={auditSortKey}
                                    direction={auditSortDir}
                                    onSort={toggleAuditSort}
                                    className="px-4 py-2.5"
                                />
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-slate-100">
                            {sortedAudits.map((a) => (
                                <tr key={a.id} className="hover:bg-slate-50/70">
                                    <td className="px-4 py-2.5 font-mono font-semibold text-indigo-700">{a.action}</td>
                                    <td className="px-4 py-2.5 font-mono text-[11px] text-slate-600 max-w-md truncate">
                                        {a.new_values ? JSON.stringify(a.new_values) : '-'}
                                    </td>
                                    <td className="px-4 py-2.5 font-mono text-slate-500">{a.created_at ?? '-'}</td>
                                </tr>
                            ))}
                            {sortedAudits.length === 0 && (
                                <tr>
                                    <td colSpan={3} className="px-4 py-5 text-center text-slate-500">
                                        No audit log entries match your filter.
                                    </td>
                                </tr>
                            )}
                        </tbody>
                    </table>
                </div>
            )}

            {/* Modal 1: Create Encrypted Backup */}
            <Modal
                open={showCreateModal}
                onClose={() => setShowCreateModal(false)}
                title="Create Encrypted System Backup"
                subtitle="Generates an authenticated AES-256 .iqb snapshot with SHA-256 integrity hash"
                maxWidth="lg"
            >
                <form onSubmit={handleCreate} className="space-y-4">
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Backup Scope</label>
                        <select
                            value={createForm.data.scope}
                            onChange={(e) => createForm.setData('scope', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                        >
                            <option value="full">Full (Database + App Config &amp; Secrets)</option>
                            <option value="database">Database Tables Only</option>
                            <option value="config">App Config &amp; Templates Only</option>
                        </select>
                    </div>
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Optional Passphrase Lock
                        </label>
                        <div className="flex gap-2">
                            <input
                                type="password"
                                value={createForm.data.passphrase}
                                onChange={(e) => createForm.setData('passphrase', e.target.value)}
                                placeholder="Extra HMAC passphrase (optional)"
                                className="flex-1 rounded-xl border border-slate-300 px-3 py-2 text-sm"
                            />
                            <button
                                type="button"
                                onClick={() => {
                                    const k = generateStrongKey();
                                    createForm.setData('passphrase', k);
                                    void navigator.clipboard
                                        .writeText(k)
                                        .then(() => notifyCopy('Strong passphrase generated & copied!'));
                                }}
                                className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3 py-2 text-xs font-semibold text-indigo-700 cursor-pointer"
                            >
                                Generate Key
                            </button>
                        </div>
                    </div>
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Notes</label>
                        <input
                            type="text"
                            value={createForm.data.notes}
                            onChange={(e) => createForm.setData('notes', e.target.value)}
                            placeholder="e.g. Pre-upgrade snapshot"
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-2 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowCreateModal(false)}
                            className="rounded-xl border border-slate-200 px-4 py-2 text-xs font-medium text-slate-600 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={createForm.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                        >
                            {createForm.processing ? 'Creating...' : 'Create Backup Archive'}
                        </button>
                    </div>
                </form>
            </Modal>

            {/* Modal 2: Restore Stored Backup */}
            <Modal
                open={restoreTarget !== null}
                onClose={() => setRestoreTarget(null)}
                title={restoreTarget ? `Restore ${restoreTarget.filename}` : 'Restore Archive'}
                subtitle="Verifies SHA-256 checksum and decrypts configuration before applying"
                maxWidth="md"
            >
                <form onSubmit={handleRestoreStored} className="space-y-4">
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Passphrase (leave blank if archive is not passphrase-locked)
                        </label>
                        <input
                            type="password"
                            value={restorePassphrase}
                            onChange={(e) => setRestorePassphrase(e.target.value)}
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-2 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setRestoreTarget(null)}
                            className="rounded-xl border border-slate-200 px-4 py-2 text-xs font-medium text-slate-600 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            className="rounded-xl bg-amber-600 hover:bg-amber-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                        >
                            Verify &amp; Restore
                        </button>
                    </div>
                </form>
            </Modal>

            {/* Modal 3: Restore from Uploaded File */}
            <Modal
                open={showUploadModal}
                onClose={() => setShowUploadModal(false)}
                title="Restore from Uploaded Archive (.iqb)"
                subtitle="Upload an encrypted .iqb archive generated by IQ Bill"
                maxWidth="md"
            >
                <form onSubmit={handleRestoreUpload} className="space-y-4">
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">Backup Archive (.iqb)</label>
                        <input
                            type="file"
                            accept=".iqb,.json"
                            required
                            onChange={(e) => uploadForm.setData('file', e.target.files?.[0] ?? null)}
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-xs"
                        />
                    </div>
                    <div>
                        <label className="block text-xs font-medium text-slate-700 mb-1">
                            Passphrase (if protected)
                        </label>
                        <input
                            type="password"
                            value={uploadForm.data.passphrase}
                            onChange={(e) => uploadForm.setData('passphrase', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 px-3 py-2 text-sm"
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-2 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowUploadModal(false)}
                            className="rounded-xl border border-slate-200 px-4 py-2 text-xs font-medium text-slate-600 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={uploadForm.processing}
                            className="rounded-xl bg-amber-600 hover:bg-amber-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                        >
                            {uploadForm.processing ? 'Restoring...' : 'Upload & Restore'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
