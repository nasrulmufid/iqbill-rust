import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import StatusBadge from '../../components/StatusBadge';
import AppLayout from '../../layouts/AppLayout';

type Props = {
    profile: {
        name: string;
        username: string | null;
        email: string | null;
        phone: string | null;
    };
    customer: {
        customer_code: string;
        full_name: string;
        phone_whatsapp: string;
        installation_address: string;
    } | null;
    subscriptions: {
        id: number;
        service_username: string;
        package_name: string;
        router_name: string;
        next_billing_date: string;
        status: string;
    }[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function PortalAccount({ profile, customer, subscriptions }: Props) {
    const profileForm = useForm({
        email: profile.email ?? '',
    });

    const passwordForm = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });

    const saveProfile = (e: FormEvent) => {
        e.preventDefault();
        profileForm.put('/portal/account/profile');
    };

    const savePassword = (e: FormEvent) => {
        e.preventDefault();
        passwordForm.put('/portal/account/password', {
            onSuccess: () => passwordForm.reset(),
        });
    };

    return (
        <AppLayout
            title="Profile & Account Security"
            subtitle="View your customer account details, connection parameters, and update your portal password."
        >
            <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
                {/* Left Column: Customer Identity + Registered Connection Parameters */}
                <div className="lg:col-span-6 space-y-5">
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <h2 className="text-base font-bold text-slate-900">Customer Identity</h2>
                        <dl className="divide-y divide-slate-100 text-sm">
                            {customer && (
                                <div className="py-2.5 flex justify-between gap-4">
                                    <dt className="text-slate-500">Customer ID</dt>
                                    <dd className="font-mono font-semibold text-indigo-700">
                                        {customer.customer_code}
                                    </dd>
                                </div>
                            )}
                            <div className="py-2.5 flex justify-between gap-4">
                                <dt className="text-slate-500">Portal Login Username</dt>
                                <dd className="font-mono font-medium text-slate-900">{profile.username ?? '—'}</dd>
                            </div>
                            <div className="py-2.5 flex justify-between gap-4">
                                <dt className="text-slate-500">Full Name</dt>
                                <dd className="font-semibold text-slate-900">{customer?.full_name ?? profile.name}</dd>
                            </div>
                            <div className="py-2.5 flex justify-between gap-4">
                                <dt className="text-slate-500">WhatsApp No.</dt>
                                <dd className="font-mono text-slate-700">
                                    {customer?.phone_whatsapp ?? profile.phone ?? '—'}
                                </dd>
                            </div>
                            {customer && (
                                <div className="py-2.5 flex justify-between gap-4">
                                    <dt className="text-slate-500 shrink-0">Installation Address</dt>
                                    <dd className="text-right text-slate-700">{customer.installation_address}</dd>
                                </div>
                            )}
                        </dl>
                    </div>

                    <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4">
                        <h2 className="text-base font-bold text-slate-900">Registered Connection Parameters</h2>
                        {subscriptions.length === 0 ? (
                            <p className="text-xs text-slate-500">
                                No active internet services linked to this account.
                            </p>
                        ) : (
                            <div className="space-y-3">
                                {subscriptions.map((sub) => (
                                    <div
                                        key={sub.id}
                                        className="rounded-xl border border-slate-200 bg-slate-50/70 p-4 space-y-2"
                                    >
                                        <div className="flex items-center justify-between gap-2">
                                            <p className="font-bold text-slate-900">{sub.package_name}</p>
                                            <StatusBadge status={sub.status} />
                                        </div>
                                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-1.5 text-xs text-slate-600">
                                            <p>
                                                PPPoE Username:{' '}
                                                <span className="font-mono font-semibold text-indigo-700">
                                                    {sub.service_username}
                                                </span>
                                            </p>
                                            <p>
                                                POP:{' '}
                                                <span className="font-medium text-slate-800">{sub.router_name}</span>
                                            </p>
                                            <p className="sm:col-span-2">
                                                Active Until:{' '}
                                                <span className="font-mono font-semibold text-slate-800">
                                                    {sub.next_billing_date}
                                                </span>
                                            </p>
                                        </div>
                                    </div>
                                ))}
                            </div>
                        )}
                    </div>
                </div>

                {/* Right Column: Notification Email + Change Portal Password */}
                <div className="lg:col-span-6 space-y-5">
                    <form
                        onSubmit={saveProfile}
                        className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4"
                    >
                        <div>
                            <h2 className="text-base font-bold text-slate-900">Notification Email</h2>
                            <p className="mt-0.5 text-xs text-slate-500">
                                Update the email address associated with your customer portal account.
                            </p>
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Email Address</label>
                            <input
                                type="email"
                                value={profileForm.data.email}
                                onChange={(e) => profileForm.setData('email', e.target.value)}
                                className={INPUT_CLS}
                            />
                            {profileForm.errors.email && (
                                <p className="text-xs text-rose-600 mt-1">{profileForm.errors.email}</p>
                            )}
                        </div>
                        <div className="flex justify-end">
                            <button
                                type="submit"
                                disabled={profileForm.processing}
                                className="rounded-xl bg-slate-900 hover:bg-slate-800 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white cursor-pointer"
                            >
                                {profileForm.processing ? 'Saving...' : 'Save Email'}
                            </button>
                        </div>
                    </form>

                    <form
                        onSubmit={savePassword}
                        className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4"
                    >
                        <div>
                            <h2 className="text-base font-bold text-slate-900">Change Portal Password</h2>
                            <p className="mt-0.5 text-xs text-slate-500">
                                Use a strong password you don&apos;t use elsewhere.
                            </p>
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Current Password *</label>
                            <input
                                type="password"
                                required
                                value={passwordForm.data.current_password}
                                onChange={(e) => passwordForm.setData('current_password', e.target.value)}
                                className={INPUT_CLS}
                            />
                            {passwordForm.errors.current_password && (
                                <p className="text-xs text-rose-600 mt-1">{passwordForm.errors.current_password}</p>
                            )}
                        </div>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                            <div>
                                <label className={LABEL_CLS}>New Password *</label>
                                <input
                                    type="password"
                                    required
                                    minLength={8}
                                    value={passwordForm.data.password}
                                    onChange={(e) => passwordForm.setData('password', e.target.value)}
                                    className={INPUT_CLS}
                                />
                                {passwordForm.errors.password && (
                                    <p className="text-xs text-rose-600 mt-1">{passwordForm.errors.password}</p>
                                )}
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Confirm New Password *</label>
                                <input
                                    type="password"
                                    required
                                    minLength={8}
                                    value={passwordForm.data.password_confirmation}
                                    onChange={(e) => passwordForm.setData('password_confirmation', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                        </div>
                        <div className="flex justify-end">
                            <button
                                type="submit"
                                disabled={passwordForm.processing}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                            >
                                {passwordForm.processing ? 'Updating...' : 'Update Password'}
                            </button>
                        </div>
                    </form>
                </div>
            </div>
        </AppLayout>
    );
}
