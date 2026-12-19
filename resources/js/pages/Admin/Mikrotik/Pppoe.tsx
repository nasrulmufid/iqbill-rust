import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type RouterOption = {
    id: number;
    name: string;
    host: string;
    ros_version_type: string;
};

type ActiveSession = {
    id: string;
    name: string;
    address: string;
    uptime: string;
    caller_id: string;
};

type SecretInfo = {
    id: string;
    name: string;
    profile: string;
    remote_address: string;
    disabled: boolean;
    comment: string;
};

type ProfileInfo = {
    id: string;
    name: string;
    local_address: string;
    remote_address: string;
    rate_limit: string;
};

type TrafficSample = {
    interface: string;
    rx_bps: number;
    tx_bps: number;
    rx_mbps: number;
    tx_mbps: number;
};

type Props = {
    routers: RouterOption[];
    selected_router_id: number | null;
    active_sessions: ActiveSession[];
    secrets: SecretInfo[];
    profiles?: ProfileInfo[];
    error_message: string | null;
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function MikrotikPppoe({
    routers,
    selected_router_id,
    active_sessions,
    secrets,
    profiles = [],
    error_message,
}: Props) {
    const [tab, setTab] = useState<'active' | 'secrets' | 'profiles'>('active');
    const [showSecretModal, setShowSecretModal] = useState(false);
    const [showProfileModal, setShowProfileModal] = useState(false);
    const [monitorUser, setMonitorUser] = useState<string | null>(null);
    const [traffic, setTraffic] = useState<TrafficSample | null>(null);
    const [trafficErr, setTrafficErr] = useState<string | null>(null);

    const secretForm = useForm({
        router_id: selected_router_id ?? 0,
        name: '',
        password: '',
        profile: profiles[0]?.name ?? 'default',
        comment: '',
    });

    const profileForm = useForm({
        router_id: selected_router_id ?? 0,
        name: '',
        local_address: '',
        remote_address: '',
        rate_limit: '',
    });

    useEffect(() => {
        if (!monitorUser || !selected_router_id) {
            setTraffic(null);
            setTrafficErr(null);
            return;
        }
        const poll = () => {
            void fetch(
                `/admin/mikrotik/pppoe/traffic?router_id=${selected_router_id}&username=${encodeURIComponent(monitorUser)}`,
                { headers: { Accept: 'application/json' } },
            )
                .then(async (res) => {
                    const data = (await res.json()) as TrafficSample & { error?: string };
                    if (!res.ok || data.error) {
                        setTrafficErr(data.error ?? 'Unable to sample interface traffic.');
                    } else {
                        setTrafficErr(null);
                        setTraffic(data);
                    }
                })
                .catch(() => setTrafficErr('Traffic request failed.'));
        };
        poll();
        const timer = setInterval(poll, 3000);
        return () => clearInterval(timer);
    }, [monitorUser, selected_router_id]);

    const selectRouter = (routerId: string) => {
        setMonitorUser(null);
        router.get('/admin/mikrotik/pppoe', { router_id: routerId }, { preserveState: false });
    };

    const handleDisconnect = (sess: ActiveSession) => {
        if (!selected_router_id) return;
        if (window.confirm(`Disconnect active PPPoE session "${sess.name}" (${sess.address})?`)) {
            router.post('/admin/mikrotik/pppoe/disconnect', {
                router_id: selected_router_id,
                session_id: sess.id,
            });
        }
    };

    const handleCreateSecret = (e: FormEvent) => {
        e.preventDefault();
        if (!selected_router_id) return;
        secretForm.transform((d) => ({ ...d, router_id: selected_router_id }));
        secretForm.post('/admin/mikrotik/pppoe/secrets', {
            onSuccess: () => {
                setShowSecretModal(false);
                secretForm.reset('name', 'password', 'comment');
            },
        });
    };

    const handleToggleSecret = (sec: SecretInfo) => {
        if (!selected_router_id) return;
        router.post('/admin/mikrotik/pppoe/secrets/toggle', {
            router_id: selected_router_id,
            secret_id: sec.id,
            disabled: !sec.disabled,
        });
    };

    const handleDeleteSecret = (sec: SecretInfo) => {
        if (!selected_router_id) return;
        if (window.confirm(`Delete PPPoE secret "${sec.name}" from router?`)) {
            router.post('/admin/mikrotik/pppoe/secrets/delete', {
                router_id: selected_router_id,
                item_id: sec.id,
            });
        }
    };

    const handleCreateProfile = (e: FormEvent) => {
        e.preventDefault();
        if (!selected_router_id) return;
        profileForm.transform((d) => ({ ...d, router_id: selected_router_id }));
        profileForm.post('/admin/mikrotik/pppoe/profiles', {
            onSuccess: () => {
                setShowProfileModal(false);
                profileForm.reset('name', 'local_address', 'remote_address', 'rate_limit');
            },
        });
    };

    const handleDeleteProfile = (prof: ProfileInfo) => {
        if (!selected_router_id) return;
        if (window.confirm(`Delete PPPoE profile "${prof.name}" from router?`)) {
            router.post('/admin/mikrotik/pppoe/profiles/delete', {
                router_id: selected_router_id,
                item_id: prof.id,
            });
        }
    };

    return (
        <AppLayout
            title="PPPoE Management & Traffic Monitor"
            subtitle="Manage active sessions, secrets, bandwidth profiles, and real-time traffic per MikroTik router."
            actions={
                routers.length > 0 ? (
                    <div className="flex flex-wrap items-center gap-2">
                        <select
                            value={selected_router_id ?? ''}
                            onChange={(e) => selectRouter(e.target.value)}
                            className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-800 shadow-sm"
                        >
                            {routers.map((r) => (
                                <option key={r.id} value={r.id}>
                                    {r.name} ({r.ros_version_type.toUpperCase()})
                                </option>
                            ))}
                        </select>
                        <button
                            type="button"
                            onClick={() => router.reload()}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700 cursor-pointer"
                        >
                            Reload
                        </button>
                    </div>
                ) : null
            }
        >
            {routers.length === 0 ? (
                <EmptyState
                    title="No active MikroTik routers"
                    description="Add at least one MikroTik router (v6 or v7) to manage PPPoE services."
                    action={
                        <Link
                            href="/admin/routers"
                            className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700"
                        >
                            Add Router
                        </Link>
                    }
                />
            ) : (
                <div className="space-y-5">
                    {error_message && (
                        <div className="rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-800">
                            {error_message}
                        </div>
                    )}

                    {/* Live Traffic Monitor Dark Card */}
                    {monitorUser && (
                        <div className="rounded-2xl bg-slate-900 text-white p-6 shadow-lg flex flex-col sm:flex-row sm:items-center sm:justify-between gap-4">
                            <div>
                                <p className="text-xs font-semibold uppercase tracking-wider text-indigo-300">
                                    Live Traffic Monitor (3s Polling)
                                </p>
                                <p className="mt-1 font-mono text-lg font-bold">
                                    {traffic?.interface ?? `<pppoe-${monitorUser}>`}
                                </p>
                                {trafficErr && <p className="mt-1 text-xs text-rose-300">{trafficErr}</p>}
                            </div>
                            <div className="flex flex-wrap items-center gap-6">
                                <div>
                                    <p className="text-xs text-slate-400">Download (Rx)</p>
                                    <p className="text-2xl font-bold font-mono text-emerald-400">
                                        {(traffic?.rx_mbps ?? 0).toFixed(2)}{' '}
                                        <span className="text-xs font-normal text-slate-300">Mbps</span>
                                    </p>
                                </div>
                                <div>
                                    <p className="text-xs text-slate-400">Upload (Tx)</p>
                                    <p className="text-2xl font-bold font-mono text-sky-400">
                                        {(traffic?.tx_mbps ?? 0).toFixed(2)}{' '}
                                        <span className="text-xs font-normal text-slate-300">Mbps</span>
                                    </p>
                                </div>
                                <button
                                    type="button"
                                    onClick={() => setMonitorUser(null)}
                                    className="rounded-xl bg-slate-800 hover:bg-slate-700 px-3 py-2 text-xs font-semibold text-slate-200 cursor-pointer"
                                >
                                    Close Monitor
                                </button>
                            </div>
                        </div>
                    )}

                    {/* Pill Tab Bar + Contextual Add Action */}
                    <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 pb-3">
                        <div className="flex flex-wrap items-center gap-2">
                            {(
                                [
                                    { key: 'active', label: 'Active Sessions' },
                                    { key: 'secrets', label: 'PPPoE Secrets' },
                                    { key: 'profiles', label: 'PPPoE Profiles' },
                                ] as const
                            ).map((t) => (
                                <button
                                    key={t.key}
                                    type="button"
                                    onClick={() => setTab(t.key)}
                                    className={`rounded-xl px-4 py-2 text-sm font-semibold transition cursor-pointer ${
                                        tab === t.key
                                            ? 'bg-indigo-600 text-white shadow-sm'
                                            : 'bg-white text-slate-600 border border-slate-200 hover:bg-slate-50'
                                    }`}
                                >
                                    {t.label}
                                </button>
                            ))}
                        </div>

                        {tab === 'secrets' && (
                            <button
                                type="button"
                                onClick={() => {
                                    secretForm.clearErrors();
                                    setShowSecretModal(true);
                                }}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm transition cursor-pointer"
                            >
                                + Add PPPoE Secret
                            </button>
                        )}
                        {tab === 'profiles' && (
                            <button
                                type="button"
                                onClick={() => {
                                    profileForm.clearErrors();
                                    setShowProfileModal(true);
                                }}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm transition cursor-pointer"
                            >
                                + Add PPPoE Profile
                            </button>
                        )}
                    </div>

                    {/* Tab 1: Active Sessions */}
                    {tab === 'active' &&
                        (active_sessions.length === 0 ? (
                            <EmptyState
                                title="No active PPPoE sessions"
                                description="Currently no PPPoE subscribers are connected on this router."
                            />
                        ) : (
                            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-sm">
                                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                        <tr>
                                            <th className="px-5 py-3">Username</th>
                                            <th className="px-5 py-3">IP Address</th>
                                            <th className="px-5 py-3">Caller ID (MAC)</th>
                                            <th className="px-5 py-3">Uptime</th>
                                            <th className="px-5 py-3 text-right">Actions</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {active_sessions.map((s) => (
                                            <tr key={s.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3 font-mono font-semibold text-slate-900">
                                                    {s.name}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-indigo-700">
                                                    {s.address}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-500">
                                                    {s.caller_id || '-'}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                                                    {s.uptime}
                                                </td>
                                                <td className="px-5 py-3 text-right whitespace-nowrap">
                                                    <div className="inline-flex items-center gap-1.5">
                                                        <button
                                                            type="button"
                                                            onClick={() => setMonitorUser(s.name)}
                                                            className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                                                        >
                                                            Traffic
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() => handleDisconnect(s)}
                                                            className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                                                        >
                                                            Disconnect
                                                        </button>
                                                    </div>
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        ))}

                    {/* Tab 2: PPPoE Secrets */}
                    {tab === 'secrets' &&
                        (secrets.length === 0 ? (
                            <EmptyState
                                title="No PPPoE secrets found"
                                description="Add a PPPoE secret directly on this router or sync from subscriptions."
                                action={
                                    <button
                                        type="button"
                                        onClick={() => setShowSecretModal(true)}
                                        className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                                    >
                                        + Add PPPoE Secret
                                    </button>
                                }
                            />
                        ) : (
                            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-sm">
                                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                        <tr>
                                            <th className="px-5 py-3">Username</th>
                                            <th className="px-5 py-3">Profile</th>
                                            <th className="px-5 py-3">Remote Address</th>
                                            <th className="px-5 py-3">Comment</th>
                                            <th className="px-5 py-3">Status</th>
                                            <th className="px-5 py-3 text-right">Actions</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {secrets.map((sec) => (
                                            <tr key={sec.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3 font-mono font-semibold text-slate-900">
                                                    {sec.name}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-700">
                                                    {sec.profile}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-indigo-700">
                                                    {sec.remote_address || (
                                                        <span className="text-slate-400 italic">Dynamic</span>
                                                    )}
                                                </td>
                                                <td className="px-5 py-3 text-xs text-slate-500">
                                                    {sec.comment || '-'}
                                                </td>
                                                <td className="px-5 py-3">
                                                    <StatusBadge status={sec.disabled ? 'inactive' : 'active'} />
                                                </td>
                                                <td className="px-5 py-3 text-right whitespace-nowrap">
                                                    <div className="inline-flex items-center gap-1.5">
                                                        <button
                                                            type="button"
                                                            onClick={() => handleToggleSecret(sec)}
                                                            className="rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 cursor-pointer"
                                                        >
                                                            {sec.disabled ? 'Enable' : 'Disable'}
                                                        </button>
                                                        <button
                                                            type="button"
                                                            onClick={() => handleDeleteSecret(sec)}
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
                        ))}

                    {/* Tab 3: PPPoE Profiles */}
                    {tab === 'profiles' &&
                        (profiles.length === 0 ? (
                            <EmptyState
                                title="No PPPoE profiles found"
                                description="Create a PPPoE bandwidth profile on this MikroTik router."
                                action={
                                    <button
                                        type="button"
                                        onClick={() => setShowProfileModal(true)}
                                        className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                                    >
                                        + Add PPPoE Profile
                                    </button>
                                }
                            />
                        ) : (
                            <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-sm">
                                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                        <tr>
                                            <th className="px-5 py-3">Profile Name</th>
                                            <th className="px-5 py-3">Local Address</th>
                                            <th className="px-5 py-3">Remote Pool / IP</th>
                                            <th className="px-5 py-3">Rate Limit</th>
                                            <th className="px-5 py-3 text-right">Actions</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {profiles.map((p) => (
                                            <tr key={p.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3 font-mono font-semibold text-slate-900">
                                                    {p.name}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                                                    {p.local_address || '-'}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                                                    {p.remote_address || '-'}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-700">
                                                    {p.rate_limit || '-'}
                                                </td>
                                                <td className="px-5 py-3 text-right whitespace-nowrap">
                                                    <button
                                                        type="button"
                                                        onClick={() => handleDeleteProfile(p)}
                                                        className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                                                    >
                                                        Delete
                                                    </button>
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        ))}
                </div>
            )}

            {/* Add PPPoE Secret Modal — Labeled vertical max-w-md matching iqbill-php */}
            <Modal
                open={showSecretModal}
                onClose={() => setShowSecretModal(false)}
                title="Add PPPoE Secret"
                subtitle="Create a new PPPoE account directly on the selected MikroTik router."
                maxWidth="md"
            >
                <form onSubmit={handleCreateSecret} className="space-y-3">
                    <div>
                        <label className={LABEL_CLS}>PPPoE Username *</label>
                        <input
                            type="text"
                            required
                            placeholder="e.g. cust.001"
                            value={secretForm.data.name}
                            onChange={(e) => secretForm.setData('name', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Password *</label>
                        <input
                            type="password"
                            required
                            autoComplete="new-password"
                            placeholder="Secret password"
                            value={secretForm.data.password}
                            onChange={(e) => secretForm.setData('password', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>
                    <div>
                        <label className={LABEL_CLS}>PPPoE Profile *</label>
                        {profiles.length > 0 ? (
                            <select
                                required
                                value={secretForm.data.profile}
                                onChange={(e) => secretForm.setData('profile', e.target.value)}
                                className={INPUT_CLS}
                            >
                                <option value="">-- Select Profile --</option>
                                {profiles.map((p) => (
                                    <option key={p.id} value={p.name}>
                                        {p.name}
                                    </option>
                                ))}
                            </select>
                        ) : (
                            <input
                                type="text"
                                required
                                placeholder="default"
                                value={secretForm.data.profile}
                                onChange={(e) => secretForm.setData('profile', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        )}
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Comment / Remote Note (Optional)</label>
                        <input
                            type="text"
                            placeholder="Optional comment"
                            value={secretForm.data.comment}
                            onChange={(e) => secretForm.setData('comment', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-3 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowSecretModal(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={secretForm.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {secretForm.processing ? 'Saving...' : 'Save Secret'}
                        </button>
                    </div>
                </form>
            </Modal>

            {/* Add PPPoE Profile Modal — Labeled vertical max-w-md matching iqbill-php */}
            <Modal
                open={showProfileModal}
                onClose={() => setShowProfileModal(false)}
                title="Add PPPoE Profile"
                subtitle="Define bandwidth rate-limit and IP pool settings on the router."
                maxWidth="md"
            >
                <form onSubmit={handleCreateProfile} className="space-y-3">
                    <div>
                        <label className={LABEL_CLS}>Profile Name *</label>
                        <input
                            type="text"
                            required
                            placeholder="e.g. prof-30m"
                            value={profileForm.data.name}
                            onChange={(e) => profileForm.setData('name', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Local Address</label>
                        <input
                            type="text"
                            placeholder="e.g. 10.10.0.1"
                            value={profileForm.data.local_address}
                            onChange={(e) => profileForm.setData('local_address', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Remote Pool / IP</label>
                        <input
                            type="text"
                            placeholder="e.g. pool-pppoe"
                            value={profileForm.data.remote_address}
                            onChange={(e) => profileForm.setData('remote_address', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Rate Limit</label>
                        <input
                            type="text"
                            placeholder="e.g. 15M/30M"
                            value={profileForm.data.rate_limit}
                            onChange={(e) => profileForm.setData('rate_limit', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>
                    <div className="flex justify-end gap-2 pt-3 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowProfileModal(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={profileForm.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {profileForm.processing ? 'Saving...' : 'Save Profile'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
