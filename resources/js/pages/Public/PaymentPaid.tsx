import { Head, Link } from '@inertiajs/react';

type Props = {
    invoice: {
        invoice_number: string;
        billing_period_start: string;
        billing_period_end: string;
        total_amount: string;
        paid_at: string | null;
    };
    masked_name: string;
    package_name: string;
    company_name: string;
};

export default function PaymentPaid({ invoice, masked_name, package_name, company_name }: Props) {
    return (
        <>
            <Head title={`Invoice Paid — ${company_name}`} />
            <div className="min-h-screen bg-slate-50 flex flex-col items-center justify-center p-4">
                <div className="mb-5 flex items-center gap-2.5">
                    <img
                        src="/images/iqbill-logo-192.png"
                        alt={company_name}
                        className="h-7 w-7 rounded-full object-cover ring-2 ring-indigo-500/20"
                    />
                    <span className="text-sm font-bold text-slate-900">{company_name}</span>
                </div>

                <div className="w-full max-w-md rounded-2xl bg-white p-8 shadow-sm border border-slate-200/80 text-center space-y-5">
                    <div className="mx-auto inline-flex h-16 w-16 items-center justify-center rounded-full bg-emerald-50 text-emerald-600 ring-8 ring-emerald-50/70">
                        <svg
                            className="h-9 w-9"
                            fill="none"
                            viewBox="0 0 24 24"
                            strokeWidth={2.2}
                            stroke="currentColor"
                        >
                            <path strokeLinecap="round" strokeLinejoin="round" d="m4.5 12.75 6 6 9-13.5" />
                        </svg>
                    </div>
                    <div className="space-y-1">
                        <h1 className="text-xl font-bold text-slate-900">Invoice Already Paid</h1>
                        <p className="text-sm text-slate-600">
                            Thank you, <span className="font-semibold text-slate-900">{masked_name}</span>. Your payment
                            for <span className="font-mono font-medium">{invoice.invoice_number}</span> is confirmed.
                        </p>
                    </div>

                    <div className="rounded-xl bg-slate-50 border border-slate-200/70 p-4 text-xs text-left space-y-2">
                        <div className="flex justify-between">
                            <span className="text-slate-500">Service Plan</span>
                            <span className="font-semibold text-slate-900">{package_name}</span>
                        </div>
                        <div className="flex justify-between">
                            <span className="text-slate-500">Billing Period</span>
                            <span className="font-mono text-slate-700">
                                {invoice.billing_period_start} – {invoice.billing_period_end}
                            </span>
                        </div>
                        {invoice.paid_at && (
                            <div className="flex justify-between">
                                <span className="text-slate-500">Paid At</span>
                                <span className="font-mono text-slate-700">{invoice.paid_at}</span>
                            </div>
                        )}
                        <div className="flex justify-between border-t border-slate-200 pt-2 text-sm">
                            <span className="font-semibold text-slate-700">Total Paid</span>
                            <span className="font-bold font-mono text-emerald-700">
                                Rp {Number(invoice.total_amount).toLocaleString('id-ID')}
                            </span>
                        </div>
                    </div>

                    <Link
                        href="/login"
                        className="inline-block w-full rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2.5 text-xs font-semibold text-white shadow-xs transition-colors"
                    >
                        Open Client Portal
                    </Link>
                </div>
            </div>
        </>
    );
}
