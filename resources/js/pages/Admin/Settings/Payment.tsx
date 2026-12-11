import { Link, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import AppLayout, { notifyCopy } from '../../../layouts/AppLayout';

type SettingsProps = {
    company_name: string;
    company_address: string | null;
    company_phone: string | null;
    invoice_prefix: string;
    payment_prefix: string;
    default_due_days: number;
    grace_period_days: number;
    pregenerate_qris_on_invoice: boolean;
    usage_tracking_enabled: boolean;
    sumopod_environment: string;
    sumopod_sandbox_base_url: string | null;
    sumopod_live_base_url: string | null;
    sumopod_webhook_verification_mode: string;
    sumopod_fee_bearer: string;
    has_sumopod_api_key: boolean;
    has_sumopod_signing_secret: boolean;
    has_sumopod_webhook_token: boolean;
    wa_gateway_url: string | null;
    wa_basic_auth_user: string | null;
    wa_device_id: string | null;
    has_wa_api_token: boolean;
    has_wa_basic_auth_password: boolean;
    telegram_enabled: boolean;
    telegram_chat_id: string | null;
    telegram_notify_payment: boolean;
    telegram_notify_error: boolean;
    has_telegram_bot_token: boolean;
    has_google_maps_api_key: boolean;
};

type Props = {
    settings: SettingsProps;
    webhook_url: string;
};

const DEFAULT_SANDBOX = 'https://api-pay-sandbox.sumopod.com/api/v1/payments';
const DEFAULT_LIVE = 'https://api-pay.sumopod.com/api/v1/payments';

const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';
const LABEL_CLS = 'block text-sm font-medium text-slate-700';

export default function PaymentSettings({ settings, webhook_url }: Props) {
    const form = useForm({
        company_name: settings.company_name,
        company_address: settings.company_address ?? '',
        company_phone: settings.company_phone ?? '',
        invoice_prefix: settings.invoice_prefix,
        payment_prefix: settings.payment_prefix,
        default_due_days: settings.default_due_days,
        grace_period_days: settings.grace_period_days,
        pregenerate_qris_on_invoice: settings.pregenerate_qris_on_invoice,
        usage_tracking_enabled: settings.usage_tracking_enabled,
        sumopod_environment: settings.sumopod_environment,
        sumopod_sandbox_base_url: settings.sumopod_sandbox_base_url ?? DEFAULT_SANDBOX,
        sumopod_live_base_url: settings.sumopod_live_base_url ?? DEFAULT_LIVE,
        sumopod_api_key: '',
        sumopod_webhook_verification_mode: settings.sumopod_webhook_verification_mode,
        sumopod_signing_secret: '',
        sumopod_webhook_token: '',
        sumopod_fee_bearer: settings.sumopod_fee_bearer,
        wa_gateway_url: settings.wa_gateway_url ?? '',
        wa_api_token: '',
        wa_basic_auth_user: settings.wa_basic_auth_user ?? '',
        wa_basic_auth_password: '',
        wa_device_id: settings.wa_device_id ?? '',
        telegram_enabled: settings.telegram_enabled,
        telegram_bot_token: '',
        telegram_chat_id: settings.telegram_chat_id ?? '',
        telegram_notify_payment: settings.telegram_notify_payment,
        telegram_notify_error: settings.telegram_notify_error,
        google_maps_api_key: '',
    });

    const resolvedEndpoint =
        form.data.sumopod_environment === 'live'
            ? form.data.sumopod_live_base_url || DEFAULT_LIVE
            : form.data.sumopod_sandbox_base_url || DEFAULT_SANDBOX;

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.put('/admin/settings/payment', {
            onSuccess: () =>
                form.reset(
                    'sumopod_api_key',
                    'sumopod_signing_secret',
                    'sumopod_webhook_token',
                    'wa_api_token',
                    'wa_basic_auth_password',
                    'telegram_bot_token',
                    'google_maps_api_key',
                ),
        });
    };

    return (
        <AppLayout
            title="System & Integration Settings"
            subtitle="Configure ISP profile, Sumopod QRIS, PPPoE usage tracking, Go-WhatsApp, Admin Telegram Bot, and Google Maps API"
            actions={
                <>
                    <Link
                        href="/admin/whatsapp/device"
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-semibold text-slate-700 shadow-sm"
                    >
                        Go-WhatsApp Settings &amp; QR Scan
                    </Link>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/settings/sumopod/test-connection')}
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-semibold text-slate-700 shadow-sm cursor-pointer"
                    >
                        Test Sumopod
                    </button>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/settings/telegram/test')}
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-semibold text-slate-700 shadow-sm cursor-pointer"
                    >
                        Test Telegram
                    </button>
                </>
            }
        >
            <div className="max-w-4xl space-y-6">
                {/* Dedicated Sumopod Webhook Endpoint Card (matching legacy iqbill) */}
                <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm">
                    <div className="text-sm font-medium text-slate-700">Sumopod Webhook Endpoint URL</div>
                    <div className="mt-2 flex items-center gap-2">
                        <input
                            type="text"
                            readOnly
                            value={webhook_url}
                            className="w-full rounded-xl border border-slate-300 bg-slate-50 px-3.5 py-2 font-mono text-xs text-slate-700"
                        />
                        <button
                            type="button"
                            onClick={() =>
                                void navigator.clipboard
                                    .writeText(webhook_url)
                                    .then(() => notifyCopy('Webhook URL copied!'))
                            }
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700 cursor-pointer shrink-0"
                        >
                            Copy
                        </button>
                    </div>
                </div>

                <form onSubmit={handleSubmit} autoComplete="off" className="space-y-6">
                    {/* ISP Profile & Billing */}
                    <section className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <h3 className="text-base font-bold text-slate-900">ISP Profile &amp; Billing</h3>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label className={LABEL_CLS}>ISP Company Name</label>
                                <input
                                    type="text"
                                    required
                                    value={form.data.company_name}
                                    onChange={(e) => form.setData('company_name', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Support Phone / WhatsApp</label>
                                <input
                                    type="text"
                                    value={form.data.company_phone}
                                    onChange={(e) => form.setData('company_phone', e.target.value)}
                                    placeholder="0812xxxxxxxx"
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div className="sm:col-span-2">
                                <label className={LABEL_CLS}>Company Address</label>
                                <input
                                    type="text"
                                    value={form.data.company_address}
                                    onChange={(e) => form.setData('company_address', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Invoice Prefix</label>
                                <input
                                    type="text"
                                    required
                                    value={form.data.invoice_prefix}
                                    onChange={(e) => form.setData('invoice_prefix', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Payment Prefix</label>
                                <input
                                    type="text"
                                    required
                                    value={form.data.payment_prefix}
                                    onChange={(e) => form.setData('payment_prefix', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Default Due Days</label>
                                <input
                                    type="number"
                                    min={1}
                                    max={60}
                                    value={form.data.default_due_days}
                                    onChange={(e) => form.setData('default_due_days', Number(e.target.value))}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Global Isolation Grace Period (Days)</label>
                                <input
                                    type="number"
                                    min={0}
                                    max={30}
                                    value={form.data.grace_period_days}
                                    onChange={(e) => form.setData('grace_period_days', Number(e.target.value))}
                                    className={INPUT_CLS}
                                />
                            </div>
                        </div>
                        <div className="flex flex-col sm:flex-row gap-4 pt-1">
                            <label className="inline-flex items-center gap-2 text-sm text-slate-700">
                                <input
                                    type="checkbox"
                                    checked={form.data.pregenerate_qris_on_invoice}
                                    onChange={(e) => form.setData('pregenerate_qris_on_invoice', e.target.checked)}
                                    className="rounded border-slate-300"
                                />
                                Pre-generate QRIS (-01) when invoice is issued
                            </label>
                            <label className="inline-flex items-center gap-2 text-sm text-slate-700">
                                <input
                                    type="checkbox"
                                    checked={form.data.usage_tracking_enabled}
                                    onChange={(e) => form.setData('usage_tracking_enabled', e.target.checked)}
                                    className="rounded border-slate-300"
                                />
                                Enable PPPoE usage tracking
                            </label>
                        </div>
                    </section>

                    {/* Sumopod Managed Payment */}
                    <section className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2">
                            <div>
                                <h3 className="text-base font-bold text-slate-900">Sumopod Managed Payment</h3>
                                <p className="text-xs text-slate-500 mt-0.5">
                                    Configure Sandbox and Live Create Payment endpoints according to the Sumopod API.
                                </p>
                            </div>
                            <button
                                type="button"
                                onClick={() =>
                                    form.setData({
                                        ...form.data,
                                        sumopod_sandbox_base_url: DEFAULT_SANDBOX,
                                        sumopod_live_base_url: DEFAULT_LIVE,
                                    })
                                }
                                className="self-start sm:self-auto rounded-xl border border-slate-200 bg-slate-50 hover:bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-700 cursor-pointer"
                            >
                                Reset Default URLs
                            </button>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                            <div>
                                <label className={LABEL_CLS}>Environment</label>
                                <select
                                    value={form.data.sumopod_environment}
                                    onChange={(e) => form.setData('sumopod_environment', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="sandbox">Sandbox</option>
                                    <option value="live">Live Production</option>
                                </select>
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Webhook Verification</label>
                                <select
                                    value={form.data.sumopod_webhook_verification_mode}
                                    onChange={(e) => form.setData('sumopod_webhook_verification_mode', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="auto">Auto</option>
                                    <option value="signature">Svix Signature</option>
                                    <option value="token">X-Webhook-Token</option>
                                </select>
                            </div>
                            <div>
                                <label className={LABEL_CLS}>QRIS Fee Bearer</label>
                                <select
                                    value={form.data.sumopod_fee_bearer}
                                    onChange={(e) => form.setData('sumopod_fee_bearer', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="merchant">Merchant</option>
                                    <option value="customer">Customer</option>
                                </select>
                                <p className="mt-1 text-[11px] text-slate-500">
                                    Keep as Merchant if Sumopod Dashboard already adds QRIS fees to the customer to
                                    avoid double fees.
                                </p>
                            </div>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label className={LABEL_CLS}>Sandbox Base URL</label>
                                <input
                                    type="url"
                                    value={form.data.sumopod_sandbox_base_url}
                                    onChange={(e) => form.setData('sumopod_sandbox_base_url', e.target.value)}
                                    className={`${INPUT_CLS} font-mono text-xs`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Live Base URL</label>
                                <input
                                    type="url"
                                    value={form.data.sumopod_live_base_url}
                                    onChange={(e) => form.setData('sumopod_live_base_url', e.target.value)}
                                    className={`${INPUT_CLS} font-mono text-xs`}
                                />
                            </div>
                        </div>

                        <div className="rounded-xl bg-slate-50 border border-slate-200 px-3.5 py-2 text-xs text-slate-600 flex flex-wrap items-center justify-between gap-2">
                            <span>
                                Active Endpoint ({form.data.sumopod_environment.toUpperCase()}):{' '}
                                <code className="font-mono font-semibold text-indigo-700">{resolvedEndpoint}</code>
                            </span>
                            <span className="text-[11px] text-slate-400">Accepts /api/v1 or full /api/v1/payments</span>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                            <div>
                                <label className={LABEL_CLS}>
                                    API Key{' '}
                                    {settings.has_sumopod_api_key && <span className="text-emerald-600">(saved)</span>}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.sumopod_api_key}
                                    onChange={(e) => form.setData('sumopod_api_key', e.target.value)}
                                    placeholder={settings.has_sumopod_api_key ? 'Leave blank to keep' : 'sk_...'}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>
                                    Svix Signing Secret{' '}
                                    {settings.has_sumopod_signing_secret && (
                                        <span className="text-emerald-600">(saved)</span>
                                    )}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.sumopod_signing_secret}
                                    onChange={(e) => form.setData('sumopod_signing_secret', e.target.value)}
                                    placeholder={
                                        settings.has_sumopod_signing_secret ? 'Leave blank to keep' : 'whsec_...'
                                    }
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>
                                    Static Webhook Token{' '}
                                    {settings.has_sumopod_webhook_token && (
                                        <span className="text-emerald-600">(saved)</span>
                                    )}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.sumopod_webhook_token}
                                    onChange={(e) => form.setData('sumopod_webhook_token', e.target.value)}
                                    placeholder="Optional fallback token"
                                    className={INPUT_CLS}
                                />
                            </div>
                        </div>
                    </section>

                    {/* Go-WhatsApp Gateway */}
                    <section className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <h3 className="text-base font-bold text-slate-900">Go-WhatsApp Gateway</h3>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label className={LABEL_CLS}>GOWA Base URL</label>
                                <input
                                    type="url"
                                    value={form.data.wa_gateway_url}
                                    onChange={(e) => form.setData('wa_gateway_url', e.target.value)}
                                    placeholder="http://127.0.0.1:3000"
                                    className={`${INPUT_CLS} font-mono text-xs`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Device ID (Optional)</label>
                                <input
                                    type="text"
                                    value={form.data.wa_device_id}
                                    onChange={(e) => form.setData('wa_device_id', e.target.value)}
                                    className={`${INPUT_CLS} font-mono text-xs`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Basic Auth Username</label>
                                <input
                                    type="text"
                                    value={form.data.wa_basic_auth_user}
                                    onChange={(e) => form.setData('wa_basic_auth_user', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>
                                    Basic Auth Password{' '}
                                    {settings.has_wa_basic_auth_password && (
                                        <span className="text-emerald-600">(saved)</span>
                                    )}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.wa_basic_auth_password}
                                    onChange={(e) => form.setData('wa_basic_auth_password', e.target.value)}
                                    placeholder="Leave blank to keep"
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div className="sm:col-span-2">
                                <label className={LABEL_CLS}>
                                    Bearer API Token{' '}
                                    {settings.has_wa_api_token && <span className="text-emerald-600">(saved)</span>}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.wa_api_token}
                                    onChange={(e) => form.setData('wa_api_token', e.target.value)}
                                    placeholder="Leave blank to keep"
                                    className={INPUT_CLS}
                                />
                            </div>
                        </div>
                    </section>

                    {/* Admin Telegram Bot */}
                    <section className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h3 className="text-base font-bold text-slate-900">Admin Telegram Bot</h3>
                            <label className="inline-flex items-center gap-2 text-sm font-semibold text-indigo-700 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={form.data.telegram_enabled}
                                    onChange={(e) => form.setData('telegram_enabled', e.target.checked)}
                                />
                                Enable Telegram Bot
                            </label>
                        </div>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                            <div>
                                <label className={LABEL_CLS}>
                                    Bot Token (@BotFather){' '}
                                    {settings.has_telegram_bot_token && (
                                        <span className="text-emerald-600">(saved)</span>
                                    )}
                                </label>
                                <input
                                    type="password"
                                    value={form.data.telegram_bot_token}
                                    onChange={(e) => form.setData('telegram_bot_token', e.target.value)}
                                    placeholder="123456:ABC..."
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Admin Chat / Group ID</label>
                                <input
                                    type="text"
                                    value={form.data.telegram_chat_id}
                                    onChange={(e) => form.setData('telegram_chat_id', e.target.value)}
                                    placeholder="-100xxxxxxxxxx"
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                        </div>
                        <div className="flex flex-wrap gap-6 pt-1">
                            <label className="inline-flex items-center gap-2 text-sm text-slate-700 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={form.data.telegram_notify_payment}
                                    onChange={(e) => form.setData('telegram_notify_payment', e.target.checked)}
                                />
                                Incoming Payment Notifications (QRIS &amp; Cash)
                            </label>
                            <label className="inline-flex items-center gap-2 text-sm text-slate-700 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={form.data.telegram_notify_error}
                                    onChange={(e) => form.setData('telegram_notify_error', e.target.checked)}
                                />
                                System / Router / Gateway Error Alerts
                            </label>
                        </div>
                    </section>

                    {/* Google Maps JavaScript API */}
                    <section className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-3">
                        <div>
                            <h3 className="text-base font-bold text-slate-900">Google Maps JavaScript API</h3>
                            <p className="text-xs text-slate-500 mt-0.5">
                                Used to pin customer coordinates on the map and auto-fill installation addresses (Maps
                                JavaScript API + Geocoding API).
                            </p>
                        </div>
                        <div>
                            <label className={LABEL_CLS}>
                                Google Maps API Key{' '}
                                {settings.has_google_maps_api_key && <span className="text-emerald-600">(saved)</span>}
                            </label>
                            <input
                                type="password"
                                value={form.data.google_maps_api_key}
                                onChange={(e) => form.setData('google_maps_api_key', e.target.value)}
                                placeholder="AIza..."
                                className={INPUT_CLS}
                            />
                        </div>
                    </section>

                    <div>
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-6 py-3 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Saving Settings...' : 'Save All Settings'}
                        </button>
                    </div>
                </form>

                {/* Separate Bottom Test Telegram Card */}
                <div className="bg-white rounded-2xl border border-slate-200/80 p-5 flex flex-wrap items-center justify-between gap-4 shadow-sm">
                    <div>
                        <p className="text-sm font-bold text-slate-900">Test Admin Telegram Bot Connection</p>
                        <p className="text-xs text-slate-500">Save your settings before running the connection test.</p>
                    </div>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/settings/telegram/test')}
                        className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                    >
                        Send Test Telegram
                    </button>
                </div>
            </div>
        </AppLayout>
    );
}
