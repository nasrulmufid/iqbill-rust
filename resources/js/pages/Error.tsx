import { Head, Link } from '@inertiajs/react';

interface Props {
    error: {
        status: number;
        message: string;
    };
}

export default function Error({ error }: Props) {
    return (
        <>
            <Head title={`${error.status} — IQ Bill`} />
            <div className="min-h-screen bg-slate-50 flex items-center justify-center p-4">
                <div className="w-full max-w-md rounded-2xl bg-white border border-slate-200/80 shadow-sm p-8 text-center space-y-5">
                    <img
                        src="/images/iqbill-logo-192.png"
                        alt="IQ Bill"
                        className="mx-auto h-12 w-12 rounded-full object-cover ring-2 ring-indigo-500/20"
                    />
                    <div className="inline-flex items-center justify-center rounded-xl bg-indigo-50 px-4 py-1.5 font-mono text-lg font-bold text-indigo-700 ring-1 ring-indigo-600/20">
                        HTTP {error.status}
                    </div>
                    <div className="space-y-1">
                        <h1 className="text-lg font-bold text-slate-900">Something went wrong</h1>
                        <p className="text-sm text-slate-500">{error.message}</p>
                    </div>
                    <Link
                        href="/"
                        className="inline-flex items-center justify-center rounded-xl bg-indigo-600 hover:bg-indigo-700 px-5 py-2.5 text-xs font-semibold text-white shadow-xs transition-colors"
                    >
                        Back to Home
                    </Link>
                </div>
            </div>
        </>
    );
}
