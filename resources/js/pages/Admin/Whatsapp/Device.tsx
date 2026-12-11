import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useEffect, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import QrCodeSvg from '../../../components/QrCodeSvg';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type Props = {
    gateway_url: string | null;
    device_id: string | null;
    basic_auth_user?: string | null;
    has_basic_auth_password?: boolean;
    has_api_token?: boolean;
    device_status: {
        ok: boolean;
        devices: { id: string; name: string; status: string }[];
        error: string | null;
    };
};

const LABEL_CLS = 'block text-sm font-medium text-slate-700';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

function getXsrfHeader(): Record<string, string> {
    const xsrf = document.cookie
        .split('; ')
        .find((c) => c.startsWith('XSRF-TOKEN='))
        ?.split('=')[1];
    return xsrf ? { 'X-XSRF-TOKEN': decodeURIComponent(xsrf) } : {};
}

export default function WhatsappDevice({
    gateway_url,
    device_id,
    basic_auth_user,
    has_basic_auth_password,
    has_api_token,
    device_status,
}: Props) {
    const devices = device_status?.devices ?? [];
    const [qrDataUri, setQrDataUri] = useState<string | null>(null);
    const [qrLink, setQrLink] = useState<string | null>(null);
    const [qrSecondsLeft, setQrSecondsLeft] = useState<number>(0);
    const [qrLoading, setQrLoading] = useState(false);
    const [qrError, setQrError] = useState<string | null>(null);

    const [pairPhone, setPairPhone] = useState('');
    const [pairCode, setPairCode] = useState<string | null>(null);
    const [pairLoading, setPairLoading] = useState(false);
    const [pairError, setPairError] = useState<string | null>(null);

    const settingsForm = useForm({
        wa_gateway_url: gateway_url ?? '',
        wa_device_id: device_id ?? '',
        wa_basic_auth_user: basic_auth_user ?? '',
        wa_basic_auth_password: '',
        wa_api_token: '',
    });

    const testForm = useForm({
        phone: '',
        message: 'Hello! This is a test message from IQ Bill Go-WhatsApp.',
    });

    useEffect(() => {
        if (qrSecondsLeft <= 0) return;
        const t = setInterval(() => setQrSecondsLeft((s) => Math.max(0, s - 1)), 1000);
        return () => clearInterval(t);
    }, [qrSecondsLeft]);

    const generateQr = () => {
        setQrLoading(true);
        setQrError(null);
        void fetch('/admin/whatsapp/device/qr', {
            method: 'POST',
            headers: { Accept: 'application/json', ...getXsrfHeader() },
        })
            .then(async (res) => {
                const json = (await res.json().catch(() => ({}))) as {
                    ok?: boolean;
                    qr_data_uri?: string | null;
                    qr_link?: string | null;
                    duration?: number | null;
                    message?: string;
                };
                if (!res.ok || !json.ok || (!json.qr_data_uri && !json.qr_link)) {
                    setQrDataUri(null);
                    setQrLink(null);
                    setQrError(json.message ?? 'Failed to request QR login from Go-WhatsApp.');
                } else {
                    setQrDataUri(json.qr_data_uri ?? null);
                    setQrLink(json.qr_link ?? null);
                    setQrSecondsLeft(json.duration ?? 30);
                }
            })
            .catch(() => setQrError('Unable to reach server to request QR.'))
            .finally(() => setQrLoading(false));
    };

    const requestPairCode = (e: FormEvent) => {
        e.preventDefault();
        if (!pairPhone.trim()) return;
        setPairLoading(true);
        setPairError(null);
        setPairCode(null);
        void fetch('/admin/whatsapp/device/pair-code', {
            method: 'POST',
            headers: {
                Accept: 'application/json',
                'Content-Type': 'application/json',
                ...getXsrfHeader(),
            },
            body: JSON.stringify({ phone: pairPhone.trim() }),
        })
            .then(async (res) => {
                const json = (await res.json().catch(() => ({}))) as {
                    ok?: boolean;
                    pair_code?: string | null;
                    message?: string;
                };
                if (!res.ok || !json.ok || !json.pair_code) {
                    setPairError(json.message ?? 'Failed to generate pairing code.');
                } else {
                    setPairCode(json.pair_code);
                }
            })
            .catch(() => setPairError('Network error generating pairing code.'))
            .finally(() => setPairLoading(false));
    };

    const saveSettings = (e: FormEvent) => {
        e.preventDefault();
        settingsForm.put('/admin/whatsapp/device/settings', {
            onSuccess: () => {
                settingsForm.setData({
                    ...settingsForm.data,
                    wa_basic_auth_password: '',
                    wa_api_token: '',
                });
            },
        });
    };

    const sendTest = (e: FormEvent) => {
        e.preventDefault();
        testForm.post('/admin/whatsapp/device/test-send');
    };

    return (
        <AppLayout
            title="Go-WhatsApp Web Multidevice (GOWA)"
            subtitle="Configure GOWA Base URL & credentials, link your device via QR Scan / Pairing Code, and test message delivery."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <Link
                        href="/admin/whatsapp/broadcast"
                        className="rounded-xl border border-emerald-200 bg-emerald-50 hover:bg-emerald-100 px-4 py-2 text-sm font-semibold text-emerald-700 transition"
                    >
                        Bulk WA Broadcast
                    </Link>
                    <Link
                        href="/admin/whatsapp/templates"
                        className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm transition"
                    >
                        Manage Message Templates
                    </Link>
                </div>
            }
        >
            <div className="space-y-6">
                {/* Top Full-Width Server Settings Card — matching whatsapp-device-component.blade.php */}
                <form
                    onSubmit={saveSettings}
                    className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-5"
                >
                    <div className="flex flex-wrap items-start justify-between gap-4">
                        <div>
                            <h2 className="text-base font-bold text-slate-900">Go-WhatsApp Server Settings (GOWA)</h2>
                            <p className="mt-0.5 text-xs text-slate-500">
                                Set your GOWA endpoint (e.g.{' '}
                                <code className="font-mono text-slate-700">http://localhost:3000</code> or Docker{' '}
                                <code className="font-mono text-slate-700">http://gowa:3000</code>) and Basic Auth
                                credentials. You can also sync from <code className="font-mono">.env</code> using{' '}
                                <code className="font-mono text-indigo-700">laravel gowa:sync-config --force</code>.
                            </p>
                        </div>
                        <button
                            type="submit"
                            disabled={settingsForm.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {settingsForm.processing ? 'Saving...' : 'Save Configuration'}
                        </button>
                    </div>

                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                        <div>
                            <label className={LABEL_CLS}>GOWA Base URL</label>
                            <input
                                type="url"
                                value={settingsForm.data.wa_gateway_url}
                                onChange={(e) => settingsForm.setData('wa_gateway_url', e.target.value)}
                                placeholder="http://localhost:3000"
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Device ID (Auto-registered on GOWA v8+)</label>
                            <input
                                type="text"
                                value={settingsForm.data.wa_device_id}
                                onChange={(e) => settingsForm.setData('wa_device_id', e.target.value)}
                                placeholder="iqbill"
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Basic Auth Username</label>
                            <input
                                type="text"
                                value={settingsForm.data.wa_basic_auth_user}
                                onChange={(e) => settingsForm.setData('wa_basic_auth_user', e.target.value)}
                                placeholder="admin"
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>
                                Basic Auth Password{' '}
                                {has_basic_auth_password && <span className="text-emerald-600 text-xs">(saved)</span>}
                            </label>
                            <input
                                type="password"
                                value={settingsForm.data.wa_basic_auth_password}
                                onChange={(e) => settingsForm.setData('wa_basic_auth_password', e.target.value)}
                                placeholder="•••••••• (leave blank to keep unchanged)"
                                className={INPUT_CLS}
                            />
                        </div>
                        {has_api_token && (
                            <div className="sm:col-span-2">
                                <label className={LABEL_CLS}>
                                    Bearer API Token <span className="text-emerald-600 text-xs">(saved)</span>
                                </label>
                                <input
                                    type="password"
                                    value={settingsForm.data.wa_api_token}
                                    onChange={(e) => settingsForm.setData('wa_api_token', e.target.value)}
                                    placeholder="Leave blank to keep unchanged"
                                    className={INPUT_CLS}
                                />
                            </div>
                        )}
                    </div>
                </form>

                {/* Bottom 2-Column Grid: Connected Device Status + Send Test Message */}
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-6 items-start">
                    {/* Left: Connected Device Status, QR & Pairing Code */}
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div>
                                <h2 className="text-base font-bold text-slate-900">Connected Device Status</h2>
                                {device_id && (
                                    <p className="text-xs font-mono text-slate-500">Active Device ID: {device_id}</p>
                                )}
                            </div>
                            <div className="flex items-center gap-2">
                                <StatusBadge
                                    status={device_status?.ok ? 'connected' : 'disconnected'}
                                    label={device_status?.ok ? 'Gateway Online' : 'Offline'}
                                />
                                <button
                                    type="button"
                                    onClick={() => router.reload()}
                                    className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-1.5 text-xs font-semibold text-slate-700 cursor-pointer"
                                >
                                    Refresh Status
                                </button>
                            </div>
                        </div>

                        {device_status?.error && (
                            <div className="rounded-xl bg-amber-50 border border-amber-200 p-3 text-xs text-amber-900">
                                {device_status.error}
                            </div>
                        )}

                        {devices.length === 0 ? (
                            <EmptyState
                                title="No device linked yet"
                                description="Click Show Login QR or use Pairing Code below to link your WhatsApp number."
                            />
                        ) : (
                            <div className="divide-y divide-slate-100 rounded-xl border border-slate-200 bg-slate-50/70 px-4">
                                {devices.map((d) => (
                                    <div key={d.id} className="py-3 flex items-center justify-between text-xs">
                                        <div>
                                            <p className="font-semibold text-slate-900">{d.name}</p>
                                            <p className="font-mono text-slate-500">{d.id}</p>
                                        </div>
                                        <StatusBadge status={d.status} />
                                    </div>
                                ))}
                            </div>
                        )}

                        {/* Inline Action Row */}
                        <div className="flex flex-wrap items-center gap-2">
                            <button
                                type="button"
                                onClick={generateQr}
                                disabled={qrLoading}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                            >
                                {qrLoading ? 'Loading QR...' : 'Show Login QR'}
                            </button>
                            <button
                                type="button"
                                onClick={() => router.post('/admin/whatsapp/device/reconnect')}
                                className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2.5 text-sm font-semibold text-slate-700 cursor-pointer"
                            >
                                Reconnect
                            </button>
                            <button
                                type="button"
                                onClick={() => {
                                    if (window.confirm('Logout current WhatsApp session from GOWA?')) {
                                        router.post('/admin/whatsapp/device/logout');
                                    }
                                }}
                                className="rounded-xl border border-rose-200 bg-rose-50 hover:bg-rose-100 px-4 py-2.5 text-sm font-semibold text-rose-700 cursor-pointer"
                            >
                                Logout Device
                            </button>
                        </div>

                        {qrError && (
                            <p className="rounded-xl bg-rose-50 border border-rose-200 p-3 text-xs text-rose-800">
                                {qrError}
                            </p>
                        )}

                        {/* Conditional Indigo QR Panel */}
                        {(qrDataUri || qrLink) && (
                            <div className="rounded-2xl border border-indigo-200 bg-indigo-50/50 p-6 text-center space-y-3">
                                <p className="text-xs font-semibold text-indigo-900">
                                    Open WhatsApp &rarr; Linked Devices &rarr; Link a Device
                                </p>
                                <div className="flex justify-center">
                                    {qrDataUri ? (
                                        <img
                                            src={qrDataUri}
                                            alt="Go-WhatsApp QR Login"
                                            className="w-56 h-56 rounded-xl border border-slate-200 bg-white p-2 shadow-sm object-contain"
                                        />
                                    ) : (
                                        qrLink && <QrCodeSvg value={qrLink} size={220} alt="Go-WhatsApp QR Login" />
                                    )}
                                </div>
                                <p className="text-xs font-mono font-semibold text-indigo-800">
                                    {qrSecondsLeft > 0 ? `Valid for ${qrSecondsLeft}s` : 'QR expired'}
                                </p>
                                <button
                                    type="button"
                                    onClick={generateQr}
                                    className="text-xs font-semibold text-indigo-600 hover:underline cursor-pointer"
                                >
                                    Generate New QR
                                </button>
                            </div>
                        )}

                        {/* Alternative Pairing Code Section */}
                        <form onSubmit={requestPairCode} className="border-t border-slate-100 pt-4 space-y-3">
                            <p className="text-xs font-bold uppercase tracking-wider text-slate-500">
                                Alternative Login via Pairing Code
                            </p>
                            <div className="flex gap-2">
                                <input
                                    type="text"
                                    required
                                    value={pairPhone}
                                    onChange={(e) => setPairPhone(e.target.value)}
                                    placeholder="6281234567890"
                                    className="flex-1 rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm font-mono text-slate-900"
                                />
                                <button
                                    type="submit"
                                    disabled={pairLoading}
                                    className="rounded-xl bg-slate-800 hover:bg-slate-900 disabled:opacity-60 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                                >
                                    {pairLoading ? 'Generating...' : 'Request Code'}
                                </button>
                            </div>
                            {pairError && <p className="text-xs text-rose-600">{pairError}</p>}
                            {pairCode && (
                                <div className="rounded-xl bg-emerald-50 border border-emerald-200 p-4 text-center">
                                    <p className="text-[11px] font-semibold uppercase text-emerald-700">Pairing Code</p>
                                    <p className="mt-1 font-mono text-2xl font-bold tracking-[0.25em] text-emerald-900">
                                        {pairCode}
                                    </p>
                                </div>
                            )}
                        </form>
                    </div>

                    {/* Right: Send GOWA Test Message Card */}
                    <form
                        onSubmit={sendTest}
                        className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4 h-fit"
                    >
                        <div>
                            <h2 className="text-base font-bold text-slate-900">Send GOWA Test Message</h2>
                            <p className="mt-0.5 text-xs text-slate-500">
                                Make sure a device is connected before testing message delivery to a WhatsApp number.
                            </p>
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Recipient WhatsApp Number *</label>
                            <input
                                type="text"
                                required
                                placeholder="6281234567890"
                                value={testForm.data.phone}
                                onChange={(e) => testForm.setData('phone', e.target.value)}
                                className={`${INPUT_CLS} font-mono`}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Message Body *</label>
                            <textarea
                                required
                                rows={4}
                                value={testForm.data.message}
                                onChange={(e) => testForm.setData('message', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                        <button
                            type="submit"
                            disabled={testForm.processing}
                            className="w-full rounded-xl bg-emerald-600 hover:bg-emerald-700 disabled:opacity-60 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {testForm.processing ? 'Sending...' : 'Send Test Message'}
                        </button>
                    </form>
                </div>
            </div>
        </AppLayout>
    );
}
