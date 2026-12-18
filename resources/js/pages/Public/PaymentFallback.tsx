import { Head, Link } from '@inertiajs/react';

type Props = {
    invoice: {
        invoice_number: string;
        billing_period_start: string;
        billing_period_end: string;
        total_amount: string;
        due_date: string;
        status: string;
    };
    masked_name: string;
    package_name: string;
    company: {
        company_name: string;
        company_phone: string | null;
        company_address: string | null;
    };
    error_message: string;
    retry_url?: string | null;
    retry_label?: string | null;
};

export default function PaymentFallback({
    invoice,
    masked_name,
    package_name,
    company,
    error_message,
    retry_url,
    retry_label,
}: Props) {
    return (
        <>
            <Head title={`Pay ${invoice.invoice_number} — ${company.company_name}`} />
            <div className="min-h-screen bg-slate-50 flex flex-col items-center justify-center p-4">
                <div className="mb-5 flex items-center gap-2.5">
                    <img
                        src="/images/iqbill-logo-192.png"
                        alt={company.company_name}
                        className="h-7 w-7 rounded-full object-cover ring-2 ring-indigo-500/20"
                    />
                    <span className="text-sm font-bold text-slate-900">{company.company_name}</span>
                </div>

                <div className="w-full max-w-md rounded-2xl bg-white p-8 shadow-sm border border-slate-200/80 space-y-5">
                    <div className="text-center space-y-2">
                        <div className="mx-auto inline-flex h-14 w-14 items-center justify-center rounded-full bg-amber-50 text-amber-600 ring-8 ring-amber-50/70">
                            <svg
                                className="h-7 w-7"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={2}
                                stroke="currentColor"
                            >
                                <path
                                    strokeLinecap="round"
                                    strokeLinejoin="round"
                                    d="M12 9v3.75m-9.303 3.376c-.866 1.5.217 3.374 1.948 3.374h14.71c1.73 0 2.813-1.874 1.948-3.374L13.949 3.378c-.866-1.5-3.032-1.5-3.898 0L2.697 16.126ZM12 15.75h.007v.008H12v-.008Z"
                                />
                            </svg>
                        </div>
                        <h1 className="text-lg font-bold text-slate-900">{invoice.invoice_number}</h1>
                        <p className="text-xs text-slate-500">Customer: {masked_name}</p>
                    </div>

                    <div className="rounded-xl bg-amber-50 border border-amber-200 p-4 text-xs text-amber-900">
                        {error_message}
                    </div>

                    <div className="rounded-xl bg-slate-50 border border-slate-200/70 p-4 text-xs space-y-2">
                        <div className="flex justify-between">
                            <span className="text-slate-500">Service Plan</span>
                            <span className="font-semibold text-slate-900">{package_name}</span>
                        </div>
                        <div className="flex justify-between">
                            <span className="text-slate-500">Due Date</span>
                            <span className="font-mono text-slate-700">{invoice.due_date}</span>
                        </div>
                        <div className="flex justify-between text-sm font-bold pt-2 border-t border-slate-200">
                            <span className="text-slate-700">Total Amount</span>
                            <span className="font-mono text-indigo-700">
                                Rp {Number(invoice.total_amount).toLocaleString('id-ID')}
                            </span>
                        </div>
                    </div>

                    {company.company_phone && (
                        <p className="text-center text-xs text-slate-500">Billing Support: {company.company_phone}</p>
                    )}

                    <div className="flex flex-col gap-2">
                        {retry_url ? (
                            <a
                                href={retry_url}
                                className="block w-full text-center rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2.5 text-xs font-semibold text-white shadow-xs"
                            >
                                {retry_label ?? 'Retry Connection'}
                            </a>
                        ) : (
                            <button
                                type="button"
                                onClick={() => window.location.reload()}
                                className="w-full rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2.5 text-xs font-semibold text-white shadow-xs cursor-pointer"
                            >
                                {retry_label ?? 'Retry Connection'}
                            </button>
                        )}
                        <Link
                            href="/login"
                            className="block w-full text-center rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-4 py-2 text-xs font-medium text-slate-700"
                        >
                            Sign in to Client Portal
                        </Link>
                    </div>
                </div>
            </div>
        </>
    );
}
