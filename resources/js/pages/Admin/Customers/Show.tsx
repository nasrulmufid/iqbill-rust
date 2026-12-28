import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import LeafletMapPicker from '../../../components/LeafletMapPicker';
import Modal from '../../../components/Modal';
import PppoeIpInput, { type IpCheckStatus } from '../../../components/PppoeIpInput';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type Customer = {
    id: number;
    customer_code: string;
    full_name: string;
    nik_npwp: string | null;
    phone_whatsapp: string;
    email: string | null;
    installation_address: string;
    latitude: string | null;
    longitude: string | null;
};

type PortalUserInfo = {
    id: number;
    username: string | null;
    email: string | null;
    is_active: boolean;
} | null;

type SubItem = {
    id: number;
    service_username: string;
    static_ip_address: string | null;
    last_connected_ip: string | null;
    package_name: string;
    router_name: string;
    status: string;
    billing_day: number;
    isolir_day: number | null;
    auto_isolate: boolean;
    next_billing_date: string;
    mikrotik_sync_status: string;
};

type InvoiceItem = {
    id: number;
    invoice_number: string;
    billing_period_start: string;
    billing_period_end: string;
    total_amount: string;
    status: string;
    due_date: string;
    paid_at: string | null;
};

type Props = {
    customer: Customer;
    portal_user: PortalUserInfo;
    subscriptions: SubItem[];
    invoices: InvoiceItem[];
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

function formatRupiah(v: string | number): string {
    const n = typeof v === 'number' ? v : Number.parseFloat(v || '0');
    return `Rp ${new Intl.NumberFormat('id-ID').format(Number.isFinite(n) ? n : 0)}`;
}

const CUSTOMER_INVOICE_SORT_ACCESSORS = {
    invoice_number: (inv: InvoiceItem) => inv.invoice_number,
    period: (inv: InvoiceItem) => inv.billing_period_start,
    due_date: (inv: InvoiceItem) => inv.due_date,
    total_amount: (inv: InvoiceItem) => Number.parseFloat(inv.total_amount || '0'),
    status: (inv: InvoiceItem) => inv.status,
};

export default function CustomerShow({ customer, portal_user, subscriptions, invoices }: Props) {
    const [activeSub, setActiveSub] = useState<SubItem | null>(null);
    const [activeDate, setActiveDate] = useState('');
    const [activeReason, setActiveReason] = useState('');
    const [pppoeSub, setPppoeSub] = useState<SubItem | null>(null);
    const [pppoeIpStatus, setPppoeIpStatus] = useState<IpCheckStatus>('empty');
    const [invoiceSearch, setInvoiceSearch] = useState('');
    const [invoiceStatus, setInvoiceStatus] = useState('');

    const filteredInvoices = useMemo(() => {
        const q = invoiceSearch.trim().toLowerCase();
        return invoices.filter((inv) => {
            if (invoiceStatus && inv.status !== invoiceStatus) return false;
            if (!q) return true;
            return (
                inv.invoice_number.toLowerCase().includes(q) ||
                inv.billing_period_start.includes(q) ||
                inv.due_date.includes(q)
            );
        });
    }, [invoices, invoiceSearch, invoiceStatus]);

    const {
        sortedItems: sortedInvoices,
        sortKey: invSortKey,
        sortDir: invSortDir,
        toggleSort: toggleInvSort,
    } = useClientSort(filteredInvoices, CUSTOMER_INVOICE_SORT_ACCESSORS);

    const profileForm = useForm({
        customer_code: customer.customer_code,
        full_name: customer.full_name,
        nik_npwp: customer.nik_npwp ?? '',
        phone_whatsapp: customer.phone_whatsapp,
        email: customer.email ?? '',
        installation_address: customer.installation_address,
        latitude: customer.latitude ?? '',
        longitude: customer.longitude ?? '',
    });

    const portalForm = useForm({
        username: portal_user?.username ?? customer.customer_code.replace(/^IQ-?/i, ''),
        email: portal_user?.email ?? customer.email ?? '',
        password: '',
        is_active: portal_user?.is_active ?? true,
    });

    const pppoeForm = useForm({
        service_username: '',
        service_password: '',
        static_ip_address: '',
        sync_to_mikrotik: true,
    });

    const captureCurrentLocation = () => {
        if (!navigator.geolocation) return;
        navigator.geolocation.getCurrentPosition((pos) => {
            profileForm.setData({
                ...profileForm.data,
                latitude: pos.coords.latitude.toFixed(6),
                longitude: pos.coords.longitude.toFixed(6),
            });
        });
    };

    const handleProfileSave = (e: FormEvent) => {
        e.preventDefault();
        profileForm.put(`/admin/customers/${customer.id}`);
    };

    const handlePortalSave = (e: FormEvent) => {
        e.preventDefault();
        portalForm.post(`/admin/customers/${customer.id}/portal-account`, {
            onSuccess: () => portalForm.setData('password', ''),
        });
    };

    const openActiveModal = (sub: SubItem) => {
        setActiveSub(sub);
        setActiveDate(sub.next_billing_date);
        setActiveReason('');
    };

    const openPppoeModal = (sub: SubItem) => {
        setPppoeSub(sub);
        pppoeForm.setData({
            service_username: sub.service_username,
            service_password: '',
            static_ip_address: sub.static_ip_address ?? '',
            sync_to_mikrotik: true,
        });
        pppoeForm.clearErrors();
        setPppoeIpStatus('empty');
    };

    const handlePppoeSave = (e: FormEvent) => {
        e.preventDefault();
        if (!pppoeSub) return;
        pppoeForm.transform((data) => ({
            ...data,
            service_username: data.service_username.trim(),
            service_password: data.service_password.trim() || null,
            static_ip_address: data.static_ip_address.trim() || null,
        }));
        pppoeForm.patch(`/admin/subscriptions/${pppoeSub.id}/pppoe-credentials`, {
            preserveScroll: true,
            onSuccess: () => {
                setPppoeSub(null);
                pppoeForm.reset();
                setPppoeIpStatus('empty');
            },
        });
    };

    const handleActivePeriod = (e: FormEvent) => {
        e.preventDefault();
        if (!activeSub || !activeDate) return;
        router.patch(
            `/admin/subscriptions/${activeSub.id}/active-period`,
            { next_billing_date: activeDate, reason: activeReason },
            {
                onSuccess: () => {
                    setActiveSub(null);
                    setActiveReason('');
                },
            },
        );
    };

    const todayIso = new Date().toISOString().slice(0, 10);
    const delta = useMemo(
        () => (activeSub ? diffDays(activeSub.next_billing_date, activeDate) : 0),
        [activeSub, activeDate],
    );
    const willAutoRestore = Boolean(activeSub && activeSub.status === 'isolated' && activeDate > todayIso);
    const staysIsolatedWarning = Boolean(activeSub && activeSub.status === 'isolated' && activeDate <= todayIso);

    const hasCoordinates = Boolean(profileForm.data.latitude && profileForm.data.longitude);
    const mapsUrl = hasCoordinates
        ? `https://www.google.com/maps?q=${encodeURIComponent(profileForm.data.latitude)},${encodeURIComponent(profileForm.data.longitude)}`
        : null;

    return (
        <AppLayout
            title={customer.full_name}
            subtitle={`Customer ID: ${customer.customer_code} · WhatsApp: ${customer.phone_whatsapp}`}
            actions={
                <Link
                    href="/admin/customers"
                    className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700 transition"
                >
                    &larr; Back to Customers
                </Link>
            }
        >
            <div className="space-y-6">
                {/* Top Row: Profile, Portal Account & Activity Summary */}
                <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                    {/* Customer Profile & Location Card */}
                    <form
                        onSubmit={handleProfileSave}
                        className="lg:col-span-2 rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4"
                    >
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div>
                                <h2 className="text-base font-bold text-slate-900">
                                    Profile &amp; Installation Location
                                </h2>
                                <p className="text-xs text-slate-500">
                                    Update identity, WhatsApp contact, and installation coordinates.
                                </p>
                            </div>
                            <div className="flex items-center gap-2">
                                <button
                                    type="button"
                                    onClick={captureCurrentLocation}
                                    className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                                >
                                    Use Current Location
                                </button>
                                {mapsUrl && (
                                    <a
                                        href={mapsUrl}
                                        target="_blank"
                                        rel="noreferrer"
                                        className="rounded-lg bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100"
                                    >
                                        Open Pin in Google Maps &rarr;
                                    </a>
                                )}
                            </div>
                        </div>

                        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                            <div>
                                <label className={LABEL_CLS}>Customer ID *</label>
                                <input
                                    required
                                    value={profileForm.data.customer_code}
                                    onChange={(e) => profileForm.setData('customer_code', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Full Name *</label>
                                <input
                                    required
                                    value={profileForm.data.full_name}
                                    onChange={(e) => profileForm.setData('full_name', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>WhatsApp No. *</label>
                                <input
                                    required
                                    value={profileForm.data.phone_whatsapp}
                                    onChange={(e) => profileForm.setData('phone_whatsapp', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Email</label>
                                <input
                                    type="email"
                                    value={profileForm.data.email}
                                    onChange={(e) => profileForm.setData('email', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>National ID / Tax ID</label>
                                <input
                                    value={profileForm.data.nik_npwp}
                                    onChange={(e) => profileForm.setData('nik_npwp', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div className="grid grid-cols-2 gap-2">
                                <div>
                                    <label className={LABEL_CLS}>Latitude</label>
                                    <input
                                        value={profileForm.data.latitude}
                                        onChange={(e) => profileForm.setData('latitude', e.target.value)}
                                        placeholder="-6.200000"
                                        className={`${INPUT_CLS} font-mono text-xs`}
                                    />
                                </div>
                                <div>
                                    <label className={LABEL_CLS}>Longitude</label>
                                    <input
                                        value={profileForm.data.longitude}
                                        onChange={(e) => profileForm.setData('longitude', e.target.value)}
                                        placeholder="106.816666"
                                        className={`${INPUT_CLS} font-mono text-xs`}
                                    />
                                </div>
                            </div>
                            <div className="sm:col-span-2 lg:col-span-3">
                                <label className={LABEL_CLS}>Installation Address *</label>
                                <textarea
                                    required
                                    rows={2}
                                    value={profileForm.data.installation_address}
                                    onChange={(e) => profileForm.setData('installation_address', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div className="sm:col-span-2 lg:col-span-3">
                                <LeafletMapPicker
                                    latitude={profileForm.data.latitude}
                                    longitude={profileForm.data.longitude}
                                    precision={6}
                                    heightClass="h-64"
                                    onChange={(lat, lng) =>
                                        profileForm.setData((prev) => ({
                                            ...prev,
                                            latitude: lat,
                                            longitude: lng,
                                        }))
                                    }
                                />
                            </div>
                        </div>

                        <div className="flex justify-end">
                            <button
                                type="submit"
                                disabled={profileForm.processing}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                            >
                                {profileForm.processing ? 'Saving...' : 'Save Profile'}
                            </button>
                        </div>
                    </form>

                    {/* Right Stack: Customer Portal Account + Activity Summary */}
                    <div className="space-y-6">
                        <form
                            onSubmit={handlePortalSave}
                            className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-3"
                        >
                            <h2 className="text-base font-bold text-slate-900">Customer Portal Account</h2>
                            <div>
                                <label className={LABEL_CLS}>Portal Login Username *</label>
                                <input
                                    required
                                    value={portalForm.data.username}
                                    onChange={(e) => portalForm.setData('username', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Portal Email (Optional)</label>
                                <input
                                    type="email"
                                    value={portalForm.data.email}
                                    onChange={(e) => portalForm.setData('email', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>New Password (Leave blank to keep unchanged)</label>
                                <input
                                    type="password"
                                    placeholder="Initial default: 12345678"
                                    value={portalForm.data.password}
                                    onChange={(e) => portalForm.setData('password', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 pt-1">
                                <input
                                    type="checkbox"
                                    checked={portalForm.data.is_active}
                                    onChange={(e) => portalForm.setData('is_active', e.target.checked)}
                                    className="h-4 w-4 rounded border-slate-300"
                                />
                                Portal Login Enabled
                            </label>
                            <button
                                type="submit"
                                disabled={portalForm.processing}
                                className="w-full rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-60 py-2.5 text-xs font-semibold text-white cursor-pointer"
                            >
                                {portalForm.processing ? 'Saving...' : 'Save Portal Account'}
                            </button>
                        </form>

                        <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-3">
                            <h2 className="text-base font-bold text-slate-900">Activity Summary</h2>
                            <div className="grid grid-cols-2 gap-3">
                                <div className="rounded-xl bg-slate-50 p-3">
                                    <p className="text-[11px] font-medium uppercase tracking-wider text-slate-500">
                                        Subscriptions
                                    </p>
                                    <p className="mt-1 text-xl font-bold text-slate-900">{subscriptions.length}</p>
                                </div>
                                <div className="rounded-xl bg-slate-50 p-3">
                                    <p className="text-[11px] font-medium uppercase tracking-wider text-slate-500">
                                        Total Invoices
                                    </p>
                                    <p className="mt-1 text-xl font-bold text-slate-900">{invoices.length}</p>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>

                {/* Service Connections & MikroTik Control Cards */}
                <section className="space-y-3">
                    <h2 className="text-lg font-bold text-slate-900">Service Connections &amp; MikroTik Control</h2>
                    {subscriptions.length === 0 ? (
                        <EmptyState
                            title="No subscriptions registered"
                            description="Assign an internet service package to this customer from the Subscriptions page."
                            action={
                                <Link
                                    href="/admin/subscriptions"
                                    className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700"
                                >
                                    Open Subscriptions
                                </Link>
                            }
                        />
                    ) : (
                        <div className="space-y-4">
                            {subscriptions.map((sub) => (
                                <div
                                    key={sub.id}
                                    className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4"
                                >
                                    <div className="flex flex-wrap items-start justify-between gap-4">
                                        <div className="space-y-1.5">
                                            <div className="flex flex-wrap items-center gap-2">
                                                <h3 className="text-lg font-bold text-slate-900">{sub.package_name}</h3>
                                                <StatusBadge status={sub.status} />
                                                {sub.mikrotik_sync_status !== 'synced' && (
                                                    <span className="inline-flex items-center rounded-full bg-amber-50 px-2.5 py-0.5 text-[11px] font-semibold text-amber-800 ring-1 ring-amber-200">
                                                        Router Sync: {sub.mikrotik_sync_status}
                                                    </span>
                                                )}
                                            </div>
                                            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-600">
                                                <span>
                                                    Router:{' '}
                                                    <strong className="text-slate-800">{sub.router_name}</strong>
                                                </span>
                                                <span>
                                                    PPPoE:{' '}
                                                    <span className="font-mono font-semibold text-indigo-700">
                                                        {sub.service_username}
                                                    </span>
                                                </span>
                                                <span>
                                                    PPPoE IP:{' '}
                                                    {sub.static_ip_address ? (
                                                        <span className="inline-flex items-center rounded-md bg-sky-50 px-2 py-0.5 font-mono text-[11px] font-semibold text-sky-800 ring-1 ring-sky-200">
                                                            {sub.static_ip_address}
                                                        </span>
                                                    ) : (
                                                        <span className="font-mono text-slate-400 italic">
                                                            Dynamic / Belum disinkronkan
                                                        </span>
                                                    )}
                                                </span>
                                                {sub.last_connected_ip &&
                                                    sub.last_connected_ip !== sub.static_ip_address && (
                                                        <span>
                                                            Connected IP:{' '}
                                                            <span className="inline-flex items-center rounded-md bg-amber-50 px-2 py-0.5 font-mono text-[11px] font-semibold text-amber-800 ring-1 ring-amber-200">
                                                                {sub.last_connected_ip}
                                                            </span>
                                                        </span>
                                                    )}
                                                <span>
                                                    Active until:{' '}
                                                    <span className="font-mono font-semibold text-slate-900">
                                                        {sub.next_billing_date}
                                                    </span>
                                                </span>
                                                <span>
                                                    Isolation Day:{' '}
                                                    <strong className="text-slate-800">
                                                        {sub.isolir_day
                                                            ? `Day ${sub.isolir_day} (23:59 WIB)`
                                                            : 'Follow Grace Period'}
                                                    </strong>{' '}
                                                    · {sub.auto_isolate ? 'Auto ON' : 'Auto OFF'}
                                                </span>
                                            </div>
                                        </div>

                                        <div className="flex flex-wrap items-center gap-2">
                                            <button
                                                type="button"
                                                onClick={() => openPppoeModal(sub)}
                                                className="inline-flex items-center gap-1.5 rounded-xl border border-violet-300 bg-violet-50 px-3 py-1.5 text-xs font-semibold text-violet-700 hover:bg-violet-100 cursor-pointer"
                                            >
                                                <svg
                                                    className="h-3.5 w-3.5"
                                                    fill="none"
                                                    viewBox="0 0 24 24"
                                                    stroke="currentColor"
                                                    strokeWidth={2}
                                                >
                                                    <path
                                                        strokeLinecap="round"
                                                        strokeLinejoin="round"
                                                        d="M15.75 5.25a3 3 0 013 3m3 0a6 6 0 01-7.029 5.912c-.563-.097-1.159.026-1.563.43L10.5 17.25H8.25v2.25H6v2.25H2.25v-2.818c0-.597.237-1.17.659-1.591l6.499-6.499c.404-.404.527-1 .43-1.563A6 6 0 1121.75 8.25z"
                                                    />
                                                </svg>
                                                Edit PPPoE
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => openActiveModal(sub)}
                                                className="inline-flex items-center gap-1.5 rounded-xl border border-indigo-300 bg-indigo-50 px-3 py-1.5 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 cursor-pointer"
                                            >
                                                <svg
                                                    className="h-3.5 w-3.5"
                                                    fill="none"
                                                    viewBox="0 0 24 24"
                                                    stroke="currentColor"
                                                    strokeWidth={2}
                                                >
                                                    <path
                                                        strokeLinecap="round"
                                                        strokeLinejoin="round"
                                                        d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"
                                                    />
                                                </svg>
                                                Edit Active Period
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => {
                                                    if (
                                                        window.confirm(
                                                            `Record cash payment & extend ${sub.service_username}?`,
                                                        )
                                                    ) {
                                                        router.post(`/admin/subscriptions/${sub.id}/receive-cash`);
                                                    }
                                                }}
                                                className="rounded-xl border border-emerald-300 bg-emerald-50 px-3 py-1.5 text-xs font-semibold text-emerald-700 hover:bg-emerald-100 cursor-pointer"
                                            >
                                                Receive Cash
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() => router.post(`/admin/subscriptions/${sub.id}/sync-ip`)}
                                                className="rounded-xl border border-sky-300 bg-sky-50 px-3 py-1.5 text-xs font-semibold text-sky-700 hover:bg-sky-100 cursor-pointer"
                                            >
                                                Tarik IP MikroTik
                                            </button>
                                            <button
                                                type="button"
                                                onClick={() =>
                                                    router.post(`/admin/subscriptions/${sub.id}/provision`, {
                                                        action: 'sync_secret',
                                                    })
                                                }
                                                className="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                                            >
                                                Sync MikroTik Secret
                                            </button>
                                        </div>
                                    </div>
                                </div>
                            ))}
                        </div>
                    )}
                </section>

                {/* Customer Invoices Table */}
                <section className="space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <h2 className="text-lg font-bold text-slate-900">Invoice History</h2>
                        {invoices.length > 0 && (
                            <div className="flex flex-wrap items-center gap-2">
                                <input
                                    type="search"
                                    value={invoiceSearch}
                                    onChange={(e) => setInvoiceSearch(e.target.value)}
                                    placeholder="Filter invoice # or date..."
                                    className="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-xs text-slate-900"
                                />
                                <select
                                    value={invoiceStatus}
                                    onChange={(e) => setInvoiceStatus(e.target.value)}
                                    className="rounded-xl border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-800"
                                >
                                    <option value="">All Statuses</option>
                                    <option value="unpaid">Unpaid</option>
                                    <option value="overdue">Overdue</option>
                                    <option value="paid">Paid</option>
                                    <option value="cancelled">Cancelled</option>
                                </select>
                            </div>
                        )}
                    </div>
                    {invoices.length === 0 ? (
                        <EmptyState
                            title="No invoices issued yet"
                            description="Invoices generated for this customer will appear here."
                        />
                    ) : (
                        <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                            <div className="overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-sm">
                                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                        <tr>
                                            <SortableTh
                                                label="Invoice"
                                                sortKey="invoice_number"
                                                activeKey={invSortKey}
                                                direction={invSortDir}
                                                onSort={toggleInvSort}
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Period"
                                                sortKey="period"
                                                activeKey={invSortKey}
                                                direction={invSortDir}
                                                onSort={toggleInvSort}
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Due Date"
                                                sortKey="due_date"
                                                activeKey={invSortKey}
                                                direction={invSortDir}
                                                onSort={toggleInvSort}
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Total"
                                                sortKey="total_amount"
                                                activeKey={invSortKey}
                                                direction={invSortDir}
                                                onSort={toggleInvSort}
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Status"
                                                sortKey="status"
                                                activeKey={invSortKey}
                                                direction={invSortDir}
                                                onSort={toggleInvSort}
                                                className="px-5 py-3"
                                            />
                                            <th className="px-5 py-3 text-right">Actions</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {sortedInvoices.map((inv) => (
                                            <tr key={inv.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3 font-mono text-xs font-semibold text-slate-900">
                                                    {inv.invoice_number}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                                                    {inv.billing_period_start} &rarr; {inv.billing_period_end}
                                                </td>
                                                <td className="px-5 py-3 font-mono text-xs text-slate-600">
                                                    {inv.due_date}
                                                </td>
                                                <td className="px-5 py-3 font-semibold text-slate-900 whitespace-nowrap">
                                                    {formatRupiah(inv.total_amount)}
                                                </td>
                                                <td className="px-5 py-3">
                                                    <StatusBadge status={inv.status} />
                                                </td>
                                                <td className="px-5 py-3 text-right">
                                                    <Link
                                                        href={`/admin/invoices/${inv.id}`}
                                                        className="text-xs font-semibold text-indigo-600 hover:underline"
                                                    >
                                                        Details
                                                    </Link>
                                                </td>
                                            </tr>
                                        ))}
                                        {sortedInvoices.length === 0 && (
                                            <tr>
                                                <td
                                                    colSpan={6}
                                                    className="px-5 py-6 text-center text-xs text-slate-500"
                                                >
                                                    No invoices match your filter.
                                                </td>
                                            </tr>
                                        )}
                                    </tbody>
                                </table>
                            </div>
                        </div>
                    )}
                </section>
            </div>

            {/* Edit Active Period Modal — matching iqbill-php */}
            <Modal
                open={Boolean(activeSub)}
                onClose={() => setActiveSub(null)}
                title="Edit Active Period"
                subtitle={activeSub ? `${activeSub.package_name} · PPPoE: ${activeSub.service_username}` : undefined}
                maxWidth="md"
            >
                <form onSubmit={handleActivePeriod} className="space-y-4">
                    {activeSub && (
                        <div className="rounded-xl bg-slate-50 border border-slate-200 p-3.5 flex items-center justify-between gap-2 text-xs">
                            <div>
                                <p className="text-[11px] uppercase tracking-wider text-slate-500">
                                    Current Active Until
                                </p>
                                <p className="font-mono font-bold text-slate-900 mt-0.5">
                                    {activeSub.next_billing_date}
                                </p>
                            </div>
                            <span className="text-slate-400 font-bold">&rarr;</span>
                            <div className="text-right">
                                <p className="text-[11px] uppercase tracking-wider text-slate-500">New Active Until</p>
                                <p className="font-mono font-bold text-indigo-700 mt-0.5">{activeDate || '-'}</p>
                            </div>
                        </div>
                    )}

                    <div className="flex items-center justify-between text-xs">
                        <span className="text-slate-500 font-medium">Adjustment:</span>
                        <span
                            className={`inline-flex items-center rounded-full px-2.5 py-0.5 font-mono text-[11px] font-semibold ${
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
                                                      activeDate || activeSub?.next_billing_date || todayIso,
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
                            date will restore its status to Active and queue MikroTik access restoration.
                        </div>
                    )}
                    {staysIsolatedWarning && (
                        <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-800">
                            <strong>Note:</strong> Selected date is today or in the past — this isolated subscription
                            will remain isolated.
                        </div>
                    )}

                    <div>
                        <label className={LABEL_CLS}>Reason / Note (optional)</label>
                        <input
                            type="text"
                            placeholder="e.g. Manual grace extension"
                            value={activeReason}
                            onChange={(e) => setActiveReason(e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setActiveSub(null)}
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

            {/* Edit PPPoE Credentials Modal */}
            <Modal
                open={Boolean(pppoeSub)}
                onClose={() => setPppoeSub(null)}
                title="Edit PPPoE Account"
                subtitle={pppoeSub ? `${pppoeSub.package_name} · Router: ${pppoeSub.router_name}` : undefined}
                maxWidth="md"
            >
                <form onSubmit={handlePppoeSave} className="space-y-4">
                    <div>
                        <label className={LABEL_CLS}>PPPoE Username *</label>
                        <input
                            type="text"
                            required
                            value={pppoeForm.data.service_username}
                            onChange={(e) => pppoeForm.setData('service_username', e.target.value)}
                            placeholder="pppoe_username"
                            className={`${INPUT_CLS} font-mono`}
                        />
                        {pppoeForm.errors.service_username && (
                            <p className="mt-1 text-[11px] font-medium text-rose-600">
                                {pppoeForm.errors.service_username}
                            </p>
                        )}
                    </div>

                    <div>
                        <label className={LABEL_CLS}>PPPoE Password Baru (Kosongkan jika tidak diubah)</label>
                        <input
                            type="text"
                            value={pppoeForm.data.service_password}
                            onChange={(e) => pppoeForm.setData('service_password', e.target.value)}
                            placeholder="Biarkan kosong untuk mempertahankan password lama"
                            className={`${INPUT_CLS} font-mono`}
                        />
                        {pppoeForm.errors.service_password && (
                            <p className="mt-1 text-[11px] font-medium text-rose-600">
                                {pppoeForm.errors.service_password}
                            </p>
                        )}
                    </div>

                    <PppoeIpInput
                        label="PPPoE IP / Remote Address (Opsional)"
                        placeholder="10.10.10.25"
                        value={pppoeForm.data.static_ip_address}
                        onChange={(val) => pppoeForm.setData('static_ip_address', val)}
                        excludeSubscriptionId={pppoeSub?.id ?? null}
                        error={pppoeForm.errors.static_ip_address}
                        onStatusChange={setPppoeIpStatus}
                        labelClassName={LABEL_CLS}
                        inputClassName={INPUT_CLS}
                    />

                    <label className="inline-flex items-center gap-2 text-xs font-medium text-slate-700 cursor-pointer">
                        <input
                            type="checkbox"
                            checked={pppoeForm.data.sync_to_mikrotik}
                            onChange={(e) => pppoeForm.setData('sync_to_mikrotik', e.target.checked)}
                            className="h-4 w-4 rounded border-slate-300"
                        />
                        Sinkronkan langsung ke MikroTik (otomatis rename secret jika username berubah)
                    </label>

                    <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setPppoeSub(null)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={
                                pppoeForm.processing ||
                                pppoeIpStatus === 'taken' ||
                                pppoeIpStatus === 'invalid' ||
                                pppoeIpStatus === 'checking'
                            }
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 disabled:cursor-not-allowed px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {pppoeForm.processing ? 'Saving...' : 'Save PPPoE'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
