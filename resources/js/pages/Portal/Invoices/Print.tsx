import { Head, Link } from '@inertiajs/react';

type Props = {
    invoice: {
        id: number;
        invoice_number: string;
        public_token?: string;
        billing_period_start: string;
        billing_period_end: string;
        subtotal: string;
        tax_amount: string;
        gateway_fee_charged: string;
        total_amount: string;
        status: string;
        due_date: string;
        paid_at: string | null;
    };
    customer: {
        full_name: string;
        customer_code: string;
        phone_whatsapp: string;
        installation_address: string;
    };
    service: {
        service_username: string;
        package_name: string;
        speed_label: string;
    };
    company: {
        company_name: string;
        company_phone: string | null;
        company_address: string | null;
    };
};

export default function PortalInvoicePrint({ invoice, customer, service, company }: Props) {
    const isPaid = invoice.status === 'paid';

    return (
        <>
            <Head title={`Print ${invoice.invoice_number} — ${company.company_name}`} />
            <div className="min-h-screen bg-slate-100 py-8 px-4 print:bg-white print:p-0">
                <div className="no-print max-w-3xl mx-auto mb-4 flex items-center justify-between">
                    <Link
                        href={`/portal/invoices/${invoice.id}`}
                        className="rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-50"
                    >
                        ← Back to Invoice
                    </Link>
                    <div className="flex items-center gap-2">
                        <a
                            href={`/portal/invoices/${invoice.id}/download`}
                            className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3.5 py-2 text-xs font-semibold text-indigo-700"
                        >
                            Download PDF
                        </a>
                        <button
                            type="button"
                            onClick={() => window.print()}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                        >
                            Print Invoice
                        </button>
                    </div>
                </div>

                <div className="max-w-3xl mx-auto rounded-2xl bg-white shadow-md border border-slate-200 overflow-hidden print:shadow-none print:border-0">
                    {/* Branded Dark Header Banner */}
                    <div className="bg-slate-900 text-white px-8 py-6 flex flex-wrap items-center justify-between gap-4">
                        <div className="flex items-center gap-3.5">
                            <img
                                src="/images/iqbill-logo-192.png"
                                alt={company.company_name}
                                className="h-12 w-12 rounded-full object-cover ring-2 ring-indigo-500/40"
                            />
                            <div>
                                <h1 className="text-lg font-bold">{company.company_name}</h1>
                                {company.company_address && (
                                    <p className="text-xs text-slate-400">{company.company_address}</p>
                                )}
                                {company.company_phone && (
                                    <p className="text-xs text-slate-400 font-mono">{company.company_phone}</p>
                                )}
                            </div>
                        </div>
                        <div className="text-right">
                            <p className="text-[11px] uppercase tracking-wider text-slate-400">
                                {isPaid ? 'OFFICIAL PAYMENT RECEIPT' : 'MONTHLY INVOICE'}
                            </p>
                            <p className="font-mono text-base font-bold">{invoice.invoice_number}</p>
                            <span
                                className={`mt-1 inline-flex rounded-full px-2.5 py-0.5 text-[11px] font-bold uppercase ${
                                    isPaid ? 'bg-emerald-500/20 text-emerald-300' : 'bg-amber-500/20 text-amber-300'
                                }`}
                            >
                                {invoice.status}
                            </span>
                        </div>
                    </div>

                    <div className="p-8 space-y-6">
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-6 text-xs">
                            <div className="space-y-1">
                                <p className="font-semibold uppercase tracking-wider text-slate-400">Billed To</p>
                                <p className="text-sm font-bold text-slate-900">{customer.full_name}</p>
                                <p className="font-mono text-slate-600">{customer.customer_code}</p>
                                <p className="text-slate-600">{customer.installation_address}</p>
                                <p className="font-mono text-slate-600">{customer.phone_whatsapp}</p>
                            </div>
                            <div className="space-y-1 sm:text-right">
                                <p className="font-semibold uppercase tracking-wider text-slate-400">Invoice Info</p>
                                <p className="text-slate-700">
                                    Billing Period:{' '}
                                    <span className="font-mono font-semibold">
                                        {invoice.billing_period_start} – {invoice.billing_period_end}
                                    </span>
                                </p>
                                <p className="text-slate-700">
                                    Due Date: <span className="font-mono font-semibold">{invoice.due_date}</span>
                                </p>
                                <p className="text-slate-700">
                                    PPPoE Account:{' '}
                                    <span className="font-mono font-semibold">{service.service_username}</span>
                                </p>
                            </div>
                        </div>

                        <table className="min-w-full border border-slate-200 rounded-xl overflow-hidden text-sm">
                            <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                <tr>
                                    <th className="px-4 py-3">Description</th>
                                    <th className="px-4 py-3 text-right">Amount</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                <tr>
                                    <td className="px-4 py-3">
                                        <p className="font-semibold text-slate-900">{service.package_name}</p>
                                        <p className="text-xs text-slate-500">
                                            Speed {service.speed_label} · Period {invoice.billing_period_start} –{' '}
                                            {invoice.billing_period_end}
                                        </p>
                                    </td>
                                    <td className="px-4 py-3 text-right font-mono">
                                        Rp {Number(invoice.subtotal).toLocaleString('id-ID')}
                                    </td>
                                </tr>
                                {Number(invoice.tax_amount) > 0 && (
                                    <tr>
                                        <td className="px-4 py-3 text-slate-600">VAT / Tax</td>
                                        <td className="px-4 py-3 text-right font-mono">
                                            Rp {Number(invoice.tax_amount).toLocaleString('id-ID')}
                                        </td>
                                    </tr>
                                )}
                                {Number(invoice.gateway_fee_charged) > 0 && (
                                    <tr>
                                        <td className="px-4 py-3 text-slate-600">QRIS Payment Gateway Fee</td>
                                        <td className="px-4 py-3 text-right font-mono">
                                            Rp {Number(invoice.gateway_fee_charged).toLocaleString('id-ID')}
                                        </td>
                                    </tr>
                                )}
                            </tbody>
                            <tfoot className="bg-indigo-50/70 font-bold text-slate-900">
                                <tr>
                                    <td className="px-4 py-3.5">Grand Total</td>
                                    <td className="px-4 py-3.5 text-right font-mono text-indigo-700 text-base">
                                        Rp {Number(invoice.total_amount).toLocaleString('id-ID')}
                                    </td>
                                </tr>
                            </tfoot>
                        </table>

                        {isPaid ? (
                            <div className="rounded-xl border border-emerald-200 bg-emerald-50 p-4 text-xs text-emerald-900">
                                <p className="font-bold">PAID — Official Payment Receipt</p>
                                <p className="mt-1">
                                    Payment confirmed on <span className="font-mono">{invoice.paid_at ?? '-'}</span>.
                                    Thank you for your prompt payment.
                                </p>
                            </div>
                        ) : (
                            <div className="rounded-xl border border-amber-200 bg-amber-50 p-4 text-xs text-amber-900">
                                <p className="font-bold">UNPAID — Instant Payment Instructions</p>
                                <p className="mt-1">
                                    Pay instantly via QRIS through the Client Portal before{' '}
                                    <span className="font-mono font-semibold">{invoice.due_date}</span> to prevent
                                    automated MikroTik service isolation.
                                </p>
                            </div>
                        )}

                        <p className="text-center text-[11px] text-slate-400 border-t border-slate-100 pt-4">
                            This document is electronically generated by {company.company_name} and is valid without a
                            wet signature.
                        </p>
                    </div>
                </div>
            </div>
        </>
    );
}
