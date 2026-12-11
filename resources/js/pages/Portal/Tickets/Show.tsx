import { Link, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type ReplyRow = {
    id: number;
    user_name: string;
    is_staff: boolean;
    message: string;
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
    service: {
        service_username: string;
        package_name: string | null;
    } | null;
    replies: ReplyRow[];
};

export default function PortalTicketShow({ ticket, service, replies }: Props) {
    const form = useForm({ message: '' });

    const handleReply = (e: FormEvent) => {
        e.preventDefault();
        form.post(`/portal/tickets/${ticket.id}/reply`, {
            onSuccess: () => form.reset('message'),
        });
    };

    return (
        <AppLayout
            title={`${ticket.ticket_number} — ${ticket.subject}`}
            subtitle={`Current status: ${ticket.status.replace('_', ' ').toUpperCase()}`}
            actions={
                <Link
                    href="/portal/tickets"
                    className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-700"
                >
                    Back
                </Link>
            }
        >
            <div className="max-w-3xl space-y-5">
                <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                            <StatusBadge status={ticket.status} />
                            <StatusBadge status={ticket.priority} />
                        </div>
                        <span className="text-xs text-slate-400">Created {ticket.created_at}</span>
                    </div>
                    <p className="text-sm text-slate-800 whitespace-pre-wrap leading-relaxed">{ticket.description}</p>
                    {service && (
                        <p className="text-xs text-slate-500">
                            Service: <span className="font-mono font-semibold">{service.service_username}</span>
                            {service.package_name ? ` (${service.package_name})` : ''}
                        </p>
                    )}
                    {ticket.resolution_notes && (
                        <div className="rounded-xl bg-emerald-50 border border-emerald-200 p-3 text-xs text-emerald-800">
                            <strong>Resolution Notes:</strong> {ticket.resolution_notes}
                        </div>
                    )}
                </div>

                {/* Standalone Reply Cards */}
                {replies.map((r) => (
                    <div
                        key={r.id}
                        className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-sm space-y-1.5"
                    >
                        <div className="flex items-center justify-between gap-2 text-xs">
                            <span className="font-semibold text-slate-900">
                                {r.user_name}
                                {r.is_staff && <span className="ml-1.5 text-indigo-600 font-medium">(Support)</span>}
                            </span>
                            {r.created_at && <span className="text-slate-400">{r.created_at}</span>}
                        </div>
                        <p className="text-sm text-slate-800 whitespace-pre-wrap">{r.message}</p>
                    </div>
                ))}

                {/* Separate Reply Form Card */}
                {ticket.status !== 'closed' && (
                    <form
                        onSubmit={handleReply}
                        className="bg-white rounded-2xl border border-slate-200/80 p-6 shadow-sm space-y-3"
                    >
                        <h3 className="font-bold text-slate-900">Send Reply</h3>
                        <textarea
                            required
                            rows={3}
                            value={form.data.message}
                            onChange={(e) => form.setData('message', e.target.value)}
                            placeholder="Write your reply here..."
                            className="w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2.5 text-sm text-slate-900"
                        />
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Sending...' : 'Send Reply'}
                        </button>
                    </form>
                )}
            </div>
        </AppLayout>
    );
}
