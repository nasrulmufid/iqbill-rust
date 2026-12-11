import { Form, Head, usePage } from '@inertiajs/react';
import type { SharedProps } from '../../types';

type LoginProps = {
    company_name: string;
};

export default function Login({ company_name }: LoginProps) {
    const { flashStatus } = usePage<SharedProps>().props;

    return (
        <>
            <Head title={`Sign in — ${company_name}`} />
            <div className="min-h-screen bg-gradient-to-br from-slate-950 via-slate-900 to-indigo-950 flex items-center justify-center p-4">
                <div className="w-full max-w-md space-y-6">
                    <div className="text-center">
                        <img
                            src="/images/iqbill-logo-192.png"
                            alt={company_name}
                            className="mx-auto h-16 w-16 rounded-full object-contain ring-2 ring-white/20 shadow-lg shadow-indigo-950/60"
                        />
                        <h1 className="mt-3 text-2xl font-bold tracking-tight text-white">{company_name}</h1>
                        <p className="mt-1 text-xs font-medium text-indigo-300">
                            Billing RT/RW Net &amp; Management PPPOE Mikrotik REST API
                        </p>
                        <p className="mt-1.5 text-sm text-slate-400">
                            Sign in to Customer Portal or Operations Backoffice
                        </p>
                    </div>

                    <div className="rounded-2xl bg-white p-6 sm:p-8 shadow-2xl border border-slate-200/80 space-y-5">
                        {flashStatus && (
                            <div className="rounded-xl border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-sm text-amber-800">
                                {flashStatus}
                            </div>
                        )}

                        <Form action="/login" method="post" className="space-y-5">
                            {({ errors, processing }) => (
                                <>
                                    <div>
                                        <label htmlFor="email" className="block text-sm font-medium text-slate-700">
                                            Email or Portal Username
                                        </label>
                                        <input
                                            id="email"
                                            name="email"
                                            type="text"
                                            autoComplete="username"
                                            autoFocus
                                            required
                                            placeholder="name@domain.com or 261117001"
                                            className="mt-1.5 h-11 w-full rounded-xl border border-slate-300 bg-white px-3.5 text-sm text-slate-900 placeholder:text-slate-400 shadow-sm"
                                        />
                                        {errors.email && <p className="mt-1 text-xs text-rose-600">{errors.email}</p>}
                                    </div>

                                    <div>
                                        <label htmlFor="password" className="block text-sm font-medium text-slate-700">
                                            Password
                                        </label>
                                        <input
                                            id="password"
                                            name="password"
                                            type="password"
                                            autoComplete="current-password"
                                            required
                                            placeholder="••••••••"
                                            className="mt-1.5 h-11 w-full rounded-xl border border-slate-300 bg-white px-3.5 text-sm text-slate-900 placeholder:text-slate-400 shadow-sm"
                                        />
                                        {errors.password && (
                                            <p className="mt-1 text-xs text-rose-600">{errors.password}</p>
                                        )}
                                    </div>

                                    <label className="flex items-center gap-2 text-sm text-slate-600 select-none cursor-pointer">
                                        <input
                                            type="checkbox"
                                            name="remember"
                                            value="1"
                                            className="h-4 w-4 rounded border-slate-300"
                                        />
                                        Remember me
                                    </label>

                                    <button
                                        type="submit"
                                        disabled={processing}
                                        className="w-full min-h-12 rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-3 text-sm font-semibold text-white shadow-sm transition-colors cursor-pointer"
                                    >
                                        {processing ? 'Signing in...' : 'Sign In'}
                                    </button>
                                </>
                            )}
                        </Form>
                    </div>
                </div>
            </div>
        </>
    );
}
