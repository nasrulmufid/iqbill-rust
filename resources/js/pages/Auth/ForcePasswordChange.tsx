import { Form, Head, Link, usePage } from '@inertiajs/react';
import { useState } from 'react';
import type { SharedProps } from '../../types';

type ForcePasswordChangeProps = {
    company_name: string;
};

export default function ForcePasswordChange({ company_name }: ForcePasswordChangeProps) {
    const { auth } = usePage<SharedProps>().props;
    const [password, setPassword] = useState('');
    const [confirm, setConfirm] = useState('');

    const rules = [
        { label: 'At least 12 characters', ok: password.length >= 12 },
        { label: 'Contains alphabetic characters (A–Z / a–z)', ok: /[A-Za-z]/.test(password) },
        { label: 'Contains at least one number (0–9)', ok: /\d/.test(password) },
        { label: 'Confirmation matches new password', ok: password.length > 0 && password === confirm },
    ];

    return (
        <>
            <Head title={`Initial Security Setup — ${company_name}`} />
            <div className="min-h-screen bg-gradient-to-br from-slate-950 via-slate-900 to-indigo-950 flex items-center justify-center p-4">
                <div className="w-full max-w-lg space-y-6">
                    <div className="text-center space-y-3">
                        <div className="relative mx-auto inline-block">
                            <img
                                src="/images/iqbill-logo-192.png"
                                alt={company_name}
                                className="h-[3.75rem] w-[3.75rem] rounded-full object-contain ring-2 ring-white/20 shadow-xl"
                            />
                            <span className="absolute -bottom-1 -right-1 flex h-6 w-6 items-center justify-center rounded-full bg-amber-500 text-white ring-2 ring-slate-950">
                                <svg
                                    className="h-3.5 w-3.5"
                                    fill="none"
                                    viewBox="0 0 24 24"
                                    strokeWidth={2.2}
                                    stroke="currentColor"
                                >
                                    <path
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                        d="M16.5 10.5V6.75a4.5 4.5 0 1 0-9 0v3.75m-.75 11.25h10.5a2.25 2.25 0 0 0 2.25-2.25v-6.75a2.25 2.25 0 0 0-2.25-2.25H6.75a2.25 2.25 0 0 0-2.25 2.25v6.75a2.25 2.25 0 0 0 2.25 2.25Z"
                                    />
                                </svg>
                            </span>
                        </div>
                        <div className="inline-flex items-center gap-1.5 rounded-full bg-amber-500/15 border border-amber-400/30 px-3 py-1 text-[11px] font-semibold uppercase tracking-wide text-amber-300">
                            First-Deployment Security Requirement
                        </div>
                        <h1 className="text-2xl font-bold tracking-tight text-white">Set Super Admin Password</h1>
                        <p className="text-sm text-slate-300">
                            Replace the initial deployment password for <strong>{company_name}</strong> before accessing
                            the dashboard. This step only appears once.
                        </p>
                    </div>

                    <div className="rounded-2xl bg-white p-6 sm:p-8 shadow-2xl border border-slate-200/80 space-y-5">
                        {auth.user && (
                            <div className="flex items-center justify-between rounded-xl bg-slate-50 border border-slate-200 px-4 py-3 text-xs">
                                <div>
                                    <p className="text-[10px] font-semibold uppercase tracking-wider text-slate-500">
                                        SUPER ADMIN ACCOUNT
                                    </p>
                                    <p className="mt-0.5 font-mono font-semibold text-slate-900">
                                        {auth.user.email ?? auth.user.username}
                                    </p>
                                </div>
                                <span className="rounded-full bg-indigo-50 px-2.5 py-0.5 text-[11px] font-semibold uppercase text-indigo-700 ring-1 ring-indigo-200">
                                    SUPER ADMIN
                                </span>
                            </div>
                        )}

                        <Form action="/admin/setup-password" method="put" className="space-y-4">
                            {({ errors, processing }) => {
                                const errorList = Object.values(errors);
                                return (
                                    <>
                                        {errorList.length > 0 && (
                                            <div className="rounded-xl border border-rose-200 bg-rose-50 p-3.5 text-xs text-rose-700 space-y-1">
                                                {errorList.map((err, i) => (
                                                    <p key={i}>{err}</p>
                                                ))}
                                            </div>
                                        )}

                                        <div>
                                            <label
                                                htmlFor="current_password"
                                                className="block text-sm font-medium text-slate-700"
                                            >
                                                Current Deployment Password
                                            </label>
                                            <input
                                                id="current_password"
                                                name="current_password"
                                                type="password"
                                                autoFocus
                                                required
                                                placeholder="Enter initial deployment password"
                                                className="mt-1.5 h-11 w-full rounded-xl border border-slate-300 bg-white px-3.5 text-sm text-slate-900 shadow-sm"
                                            />
                                        </div>

                                        <div>
                                            <label
                                                htmlFor="password"
                                                className="block text-sm font-medium text-slate-700"
                                            >
                                                New Super Admin Password
                                            </label>
                                            <input
                                                id="password"
                                                name="password"
                                                type="password"
                                                minLength={12}
                                                required
                                                placeholder="Minimum 12 characters with letters & numbers"
                                                value={password}
                                                onChange={(e) => setPassword(e.target.value)}
                                                className="mt-1.5 h-11 w-full rounded-xl border border-slate-300 bg-white px-3.5 text-sm text-slate-900 shadow-sm"
                                            />
                                        </div>

                                        <div>
                                            <label
                                                htmlFor="password_confirmation"
                                                className="block text-sm font-medium text-slate-700"
                                            >
                                                Confirm New Password
                                            </label>
                                            <input
                                                id="password_confirmation"
                                                name="password_confirmation"
                                                type="password"
                                                minLength={12}
                                                required
                                                placeholder="Re-enter your new password"
                                                value={confirm}
                                                onChange={(e) => setConfirm(e.target.value)}
                                                className="mt-1.5 h-11 w-full rounded-xl border border-slate-300 bg-white px-3.5 text-sm text-slate-900 shadow-sm"
                                            />
                                        </div>

                                        <div className="rounded-xl bg-slate-50/80 border border-slate-200 p-3.5 space-y-1.5">
                                            <p className="text-xs font-semibold text-slate-700">
                                                Password Requirements:
                                            </p>
                                            {rules.map((r) => (
                                                <div
                                                    key={r.label}
                                                    className={`flex items-center gap-2 text-xs ${
                                                        r.ok ? 'text-emerald-700 font-medium' : 'text-slate-500'
                                                    }`}
                                                >
                                                    <span
                                                        className={`inline-block h-1.5 w-1.5 rounded-full ${
                                                            r.ok ? 'bg-emerald-500' : 'bg-slate-300'
                                                        }`}
                                                    />
                                                    {r.label}
                                                </div>
                                            ))}
                                        </div>

                                        <button
                                            type="submit"
                                            disabled={processing}
                                            className="w-full min-h-12 rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-3 text-sm font-semibold text-white shadow-sm transition-colors cursor-pointer"
                                        >
                                            {processing ? 'Updating...' : 'Save New Password & Continue'}
                                        </button>
                                    </>
                                );
                            }}
                        </Form>

                        <div className="border-t border-slate-100 pt-4 flex items-center justify-between text-xs text-slate-500">
                            <span>Signed in as {auth.user?.name ?? 'Super Admin'}</span>
                            <Link
                                href="/logout"
                                method="post"
                                as="button"
                                className="font-semibold text-slate-600 hover:text-rose-600 cursor-pointer"
                            >
                                Sign Out
                            </Link>
                        </div>
                    </div>
                </div>
            </div>
        </>
    );
}
