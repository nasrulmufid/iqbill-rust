import { router } from '@inertiajs/react';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type Props = {
    pma: {
        enabled: boolean;
        token_ttl_minutes: number;
        has_active_session: boolean;
        expires_at: string | null;
        remaining_seconds: number;
        token_preview: string | null;
        phpmyadmin_path: string;
        phpmyadmin_full_url: string;
    };
};

function formatRemaining(seconds: number): string {
    const mins = Math.floor(seconds / 60);
    const secs = seconds % 60;
    if (mins <= 0) return `${secs}s`;
    return `${mins}m ${secs}s`;
}

export default function DatabaseConsoleIndex({ pma }: Props) {
    const handleActivate = () => {
        router.post('/admin/database/session');
    };

    const handleRevoke = () => {
        router.delete('/admin/database/session');
    };

    return (
        <AppLayout
            title="Database Management (phpMyAdmin)"
            subtitle="Private phpMyAdmin gateway served under your application base URL with SuperAdmin session + encrypted token protection."
        >
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                <div className="lg:col-span-2 rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-5">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <div>
                            <h2 className="text-base font-semibold text-slate-900">SuperAdmin phpMyAdmin Access</h2>
                            <p className="text-xs text-slate-500 mt-0.5">
                                Proxy URL: <span className="font-mono text-slate-700">{pma.phpmyadmin_full_url}</span>
                            </p>
                        </div>
                        <StatusBadge
                            status={pma.has_active_session ? 'active' : pma.enabled ? 'pending' : 'disabled'}
                            label={
                                pma.has_active_session ? 'TOKEN ACTIVE' : pma.enabled ? 'TOKEN REQUIRED' : 'DISABLED'
                            }
                        />
                    </div>

                    <div className="rounded-xl border border-slate-200 bg-slate-50 p-4 text-xs space-y-2">
                        <div className="flex justify-between">
                            <span className="text-slate-500">Access Policy</span>
                            <span className="font-semibold text-slate-800">
                                SuperAdmin Login + Encrypted Session Token ({pma.token_ttl_minutes} min TTL)
                            </span>
                        </div>
                        <div className="flex justify-between">
                            <span className="text-slate-500">MySQL Login Mode</span>
                            <span className="font-semibold text-emerald-700">
                                Auto-login (internal Docker network only, no public port)
                            </span>
                        </div>
                        {pma.has_active_session && (
                            <>
                                <div className="flex justify-between">
                                    <span className="text-slate-500">Token Fingerprint</span>
                                    <span className="font-mono text-slate-700">{pma.token_preview}</span>
                                </div>
                                <div className="flex justify-between">
                                    <span className="text-slate-500">Valid Until</span>
                                    <span className="font-mono text-slate-800">
                                        {pma.expires_at} ({formatRemaining(pma.remaining_seconds)} left)
                                    </span>
                                </div>
                            </>
                        )}
                    </div>

                    <div className="flex flex-wrap items-center gap-3">
                        {pma.enabled && !pma.has_active_session && (
                            <button
                                type="button"
                                onClick={handleActivate}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2.5 text-xs font-semibold text-white shadow-sm cursor-pointer"
                            >
                                Activate SuperAdmin Token ({pma.token_ttl_minutes}m)
                            </button>
                        )}
                        {pma.enabled && pma.has_active_session && (
                            <>
                                <a
                                    href={pma.phpmyadmin_path}
                                    target="_blank"
                                    rel="noopener noreferrer"
                                    className="inline-flex items-center gap-1.5 rounded-xl bg-emerald-600 hover:bg-emerald-700 px-4 py-2.5 text-xs font-semibold text-white shadow-sm"
                                >
                                    Open phpMyAdmin ↗
                                </a>
                                <button
                                    type="button"
                                    onClick={handleActivate}
                                    className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3.5 py-2.5 text-xs font-semibold text-slate-700 cursor-pointer"
                                >
                                    Refresh Token
                                </button>
                                <button
                                    type="button"
                                    onClick={handleRevoke}
                                    className="rounded-xl border border-rose-200 bg-rose-50 hover:bg-rose-100 px-3.5 py-2.5 text-xs font-semibold text-rose-700 cursor-pointer"
                                >
                                    Revoke Access
                                </button>
                            </>
                        )}
                    </div>
                </div>

                <div className="rounded-2xl border border-amber-200/80 bg-amber-50/70 p-6 shadow-sm space-y-3">
                    <h3 className="text-sm font-bold text-amber-950">Safety Guidelines</h3>
                    <ul className="space-y-2 text-xs text-amber-900 list-disc pl-4">
                        <li>
                            Always create a backup in <span className="font-semibold">Backup &amp; Restore</span> before
                            editing or deleting production rows.
                        </li>
                        <li>
                            Never modify <code className="font-mono">_migrations</code>,{' '}
                            <code className="font-mono">sessions</code>, or encrypted columns (
                            <code className="font-mono">*_encrypted</code>) manually.
                        </li>
                        <li>
                            Deleting a row in <code className="font-mono">invoices</code> automatically deletes linked{' '}
                            <code className="font-mono">payments</code> (cascade), but does{' '}
                            <span className="font-semibold">not</span> revert{' '}
                            <code className="font-mono">subscriptions.next_billing_date</code> or MikroTik status.
                        </li>
                        <li>Revoke your token immediately after finishing database maintenance.</li>
                    </ul>
                </div>
            </div>
        </AppLayout>
    );
}
