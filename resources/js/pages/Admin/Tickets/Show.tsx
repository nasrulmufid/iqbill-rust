import { Link, router, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type ReplyRow = {
    id: number;
    user_name: string;
    user_role: string;
    message: string;
    is_internal_note: boolean;
    created_at: string | null;
};

type Props = {
    ticket: {
        id: number;
        ticket_number: string;
        category: string;
        priority: string;
        subject: string;
        description: string;
        status: string;
        resolution_notes: string | null;
        assigned_to_name: string | null;
        created_at: string;
    };
    customer: {
        id: number;
        customer_code: string;
        full_name: string;
        phone_whatsapp: string;
    };
    service: {
        service_username: string;
        package_name: string | null;
    } | null;
    replies: ReplyRow[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function AdminTicketShow({ ticket, customer, service, replies }: Props) {
    const replyForm = useForm({
        message: '',
        is_internal_note: false,
    });

    const statusForm = useForm({
        status: ticket.status,
        resolution_notes: ticket.resolution_notes ?? '',
    });

    const handleReply = (e: FormEvent) => {
        e.preventDefault();
        replyForm.post(`/admin/tickets/${ticket.id}/reply`, {
            onSuccess: () => replyForm.reset('message', 'is_internal_note'),
        });
    };

    const handleStatus = (e: FormEvent) => {
        e.preventDefault();
        statusForm.patch(`/admin/tickets/${ticket.id}/status`);
    };

    return (
        <AppLayout
            title={`${ticket.ticket_number} — ${ticket.subject}`}
            subtitle={`${customer.full_name} (${customer.phone_whatsapp})`}
            actions={
                <div className="flex items-center gap-2">
                    {!ticket.assigned_to_name && (
                        <button
                            type="button"
                            onClick={() => router.post(`/admin/tickets/${ticket.id}/claim`)}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            Claim Ticket
                        </button>
                    )}
                    <Link
                        href="/admin/tickets"
                        className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700"
                    >
                        Back
                    </Link>
                </div>
            }
        >
            <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
                {/* Main Column: Description + Standalone Reply Cards + Reply Form Card */}
                <div className="lg:col-span-2 space-y-5">
                    <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-3">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex flex-wrap items-center gap-2">
                                <StatusBadge status={ticket.status} />
                                <StatusBadge status={ticket.priority} />
                                <span className="text-xs uppercase tracking-wider text-slate-400">
                                    {ticket.category}
                                </span>
                            </div>
                            <span className="text-xs text-slate-400">{ticket.created_at}</span>
                        </div>
                        <p className="text-sm text-slate-800 whitespace-pre-wrap leading-relaxed">
                            {ticket.description}
                        </p>
                        {service && (
                            <p className="text-xs text-slate-500 pt-2 border-t border-slate-100">
                                Related Service:{' '}
                                <span className="font-mono font-semibold text-indigo-600">
                                    {service.service_username}
                                </span>
                                {service.package_name ? ` (${service.package_name})` : ''}
                            </p>
                        )}
                    </div>

                    {/* Standalone Reply Cards */}
                    {replies.map((r) => (
                        <div
                            key={r.id}
                            className={`rounded-2xl border p-4 space-y-2 shadow-sm ${
                                r.is_internal_note ? 'border-amber-200 bg-amber-50/70' : 'border-slate-200 bg-white'
                            }`}
                        >
                            <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                                <div className="flex items-center gap-2">
                                    <span className="font-semibold text-slate-900">{r.user_name}</span>
                                    {r.is_internal_note && (
                                        <span className="rounded bg-amber-200/70 px-1.5 py-0.5 text-[10px] font-bold uppercase text-amber-800">
                                            INTERNAL NOTE
                                        </span>
                                    )}
                                </div>
                                {r.created_at && <span className="text-slate-400">{r.created_at}</span>}
                            </div>
                            <p className="text-sm text-slate-800 whitespace-pre-wrap">{r.message}</p>
                        </div>
                    ))}

                    {/* Separate Send Reply / Note Card */}
                    <form
                        onSubmit={handleReply}
                        className="bg-white rounded-2xl border border-slate-200/80 p-6 space-y-3 shadow-sm"
                    >
                        <h3 className="font-bold text-slate-900">Send Reply / Note</h3>
                        <textarea
                            required
                            rows={3}
                            placeholder="Write a reply to the customer or an internal technician note..."
                            value={replyForm.data.message}
                            onChange={(e) => replyForm.setData('message', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2.5 text-sm text-slate-900"
                        />
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <label className="inline-flex items-center gap-2 text-xs text-slate-600 cursor-pointer">
                                <input
                                    type="checkbox"
                                    checked={replyForm.data.is_internal_note}
                                    onChange={(e) => replyForm.setData('is_internal_note', e.target.checked)}
                                    className="rounded border-slate-300"
                                />
                                Internal note (not visible to customer)
                            </label>
                            <button
                                type="submit"
                                disabled={replyForm.processing}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                            >
                                {replyForm.processing ? 'Sending...' : 'Send Reply'}
                            </button>
                        </div>
                    </form>
                </div>

                {/* Right Column: Update Handling Card */}
                <form
                    onSubmit={handleStatus}
                    className="bg-white rounded-2xl border border-slate-200/80 p-6 space-y-4 h-fit shadow-sm"
                >
                    <h3 className="font-bold text-slate-900">Update Handling</h3>
                    <div className="rounded-xl bg-slate-50 p-3 text-xs space-y-1">
                        <p className="text-slate-500">
                            Assigned Technician:{' '}
                            <strong className="text-slate-900">{ticket.assigned_to_name ?? 'Unassigned'}</strong>
                        </p>
                        <p className="text-slate-500">
                            Customer:{' '}
                            <Link
                                href={`/admin/customers/${customer.id}`}
                                className="font-semibold text-indigo-600 hover:underline"
                            >
                                {customer.full_name} ({customer.customer_code})
                            </Link>
                        </p>
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Ticket Status</label>
                        <select
                            value={statusForm.data.status}
                            onChange={(e) => statusForm.setData('status', e.target.value)}
                            className={INPUT_CLS}
                        >
                            <option value="open">OPEN</option>
                            <option value="in_progress">IN PROGRESS</option>
                            <option value="resolved">RESOLVED</option>
                            <option value="closed">CLOSED</option>
                        </select>
                    </div>
                    <div>
                        <label className={LABEL_CLS}>Resolution Notes</label>
                        <textarea
                            rows={4}
                            value={statusForm.data.resolution_notes}
                            onChange={(e) => statusForm.setData('resolution_notes', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>
                    <button
                        type="submit"
                        disabled={statusForm.processing}
                        className="w-full rounded-xl bg-emerald-600 hover:bg-emerald-700 disabled:opacity-60 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                    >
                        {statusForm.processing ? 'Saving...' : 'Save Ticket Status'}
                    </button>
                </form>
            </div>
        </AppLayout>
    );
}
