import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type PortalTicketRow = {
    id: number;
    ticket_number: string;
    category: string;
    priority: string;
    subject: string;
    status: string;
    package_name: string | null;
    assigned_to_name: string | null;
    created_at: string;
};

type Props = {
    tickets: PortalTicketRow[];
    subscriptions: { id: number; label: string }[];
    has_customer: boolean;
    pagination: PaginationMeta;
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function PortalTicketsIndex({ tickets, subscriptions, has_customer, pagination }: Props) {
    const form = useForm({
        subscription_id: subscriptions[0]?.id?.toString() ?? '',
        category: 'gangguan',
        priority: 'medium',
        subject: '',
        description: '',
    });

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.transform((data) => ({
            ...data,
            subscription_id: data.subscription_id ? Number(data.subscription_id) : null,
        }));
        form.post('/portal/tickets', {
            onSuccess: () => form.reset('subject', 'description'),
        });
    };

    return (
        <AppLayout
            title="Support Tickets"
            subtitle="Report internet issues, billing inquiries, or installation requests directly to our NOC team."
        >
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6 items-start">
                {/* Left Inline Form Card — matching portal/tickets/index.blade.php */}
                {has_customer && (
                    <form
                        onSubmit={handleSubmit}
                        className="bg-white rounded-2xl border border-slate-200/80 p-6 space-y-3 h-fit shadow-sm"
                    >
                        <h2 className="text-base font-bold text-slate-900">Create New Ticket</h2>
                        {subscriptions.length > 0 && (
                            <div>
                                <label className={LABEL_CLS}>Related Service (Optional)</label>
                                <select
                                    value={form.data.subscription_id}
                                    onChange={(e) => form.setData('subscription_id', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="">-- General / All Services --</option>
                                    {subscriptions.map((s) => (
                                        <option key={s.id} value={s.id}>
                                            {s.label}
                                        </option>
                                    ))}
                                </select>
                            </div>
                        )}
                        <div className="grid grid-cols-2 gap-2.5">
                            <div>
                                <label className={LABEL_CLS}>Category</label>
                                <select
                                    value={form.data.category}
                                    onChange={(e) => form.setData('category', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="gangguan">Service Outage</option>
                                    <option value="tagihan">Billing</option>
                                    <option value="pemasangan">Installation</option>
                                    <option value="lainnya">Other</option>
                                </select>
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Priority</label>
                                <select
                                    value={form.data.priority}
                                    onChange={(e) => form.setData('priority', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="medium">Normal</option>
                                    <option value="high">High</option>
                                    <option value="urgent">Urgent</option>
                                    <option value="low">Low</option>
                                </select>
                            </div>
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Issue Subject *</label>
                            <input
                                type="text"
                                required
                                placeholder="e.g. Blinking LOS light / Slow speed"
                                value={form.data.subject}
                                onChange={(e) => form.setData('subject', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                        <div>
                            <label className={LABEL_CLS}>Issue Details *</label>
                            <textarea
                                required
                                rows={4}
                                placeholder="Describe the issue in detail..."
                                value={form.data.description}
                                onChange={(e) => form.setData('description', e.target.value)}
                                className={INPUT_CLS}
                            />
                        </div>
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="w-full min-h-11 rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Submitting...' : 'Submit Ticket'}
                        </button>
                    </form>
                )}

                {/* Right 2-Column Ticket Table */}
                <div className={has_customer ? 'lg:col-span-2' : 'lg:col-span-3'}>
                    {tickets.length === 0 ? (
                        <EmptyState
                            title="No support tickets yet"
                            description="If you have connection or billing issues, create a new ticket using the form on the left."
                        />
                    ) : (
                        <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                            <div className="overflow-x-auto">
                                <table className="min-w-full divide-y divide-slate-100 text-sm">
                                    <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                        <tr>
                                            <th className="px-5 py-3">Ticket</th>
                                            <th className="px-5 py-3">Category</th>
                                            <th className="px-5 py-3">Status</th>
                                            <th className="px-5 py-3 text-right">Actions</th>
                                        </tr>
                                    </thead>
                                    <tbody className="divide-y divide-slate-100">
                                        {tickets.map((t) => (
                                            <tr key={t.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3">
                                                    <p className="font-mono text-xs font-bold text-indigo-600">
                                                        {t.ticket_number}
                                                    </p>
                                                    <p className="font-semibold text-slate-900">{t.subject}</p>
                                                    <p className="text-xs text-slate-400">{t.created_at}</p>
                                                </td>
                                                <td className="px-5 py-3 text-xs uppercase text-slate-600">
                                                    {t.category}
                                                </td>
                                                <td className="px-5 py-3">
                                                    <StatusBadge status={t.status} />
                                                </td>
                                                <td className="px-5 py-3 text-right">
                                                    <Link
                                                        href={`/portal/tickets/${t.id}`}
                                                        className="rounded-lg bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100"
                                                    >
                                                        Open
                                                    </Link>
                                                </td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                            <div className="px-5 py-3 border-t border-slate-100">
                                <Pagination meta={pagination} baseUrl="/portal/tickets" />
                            </div>
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
