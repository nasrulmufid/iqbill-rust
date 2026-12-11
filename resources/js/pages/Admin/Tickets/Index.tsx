import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type TicketRow = {
    id: number;
    ticket_number: string;
    customer_id: number;
    customer_name: string;
    customer_code: string;
    package_name: string | null;
    category: string;
    priority: string;
    subject: string;
    status: string;
    assigned_to_name: string | null;
    created_at: string;
};

type Props = {
    tickets: TicketRow[];
    pagination: PaginationMeta;
    status: string;
    priority: string;
};

export default function AdminTicketsIndex({
    tickets,
    pagination,
    status: initialStatus,
    priority: initialPriority,
}: Props) {
    const [status, setStatus] = useState(initialStatus);
    const [priority, setPriority] = useState(initialPriority);

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        router.get('/admin/tickets', { status, priority }, { preserveState: true, replace: true });
    };

    return (
        <AppLayout
            title="Support Tickets"
            subtitle="Manage customer trouble tickets, technician claims, and internal notes."
            actions={
                <form onSubmit={handleFilter} className="flex flex-wrap items-center gap-2">
                    <select
                        value={status}
                        onChange={(e) => setStatus(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Statuses</option>
                        <option value="open">OPEN</option>
                        <option value="in_progress">IN PROGRESS</option>
                        <option value="resolved">RESOLVED</option>
                        <option value="closed">CLOSED</option>
                    </select>
                    <select
                        value={priority}
                        onChange={(e) => setPriority(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Priorities</option>
                        <option value="low">LOW</option>
                        <option value="medium">MEDIUM</option>
                        <option value="high">HIGH</option>
                        <option value="urgent">URGENT</option>
                    </select>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                    >
                        Filter
                    </button>
                </form>
            }
        >
            {tickets.length === 0 ? (
                <EmptyState
                    title="No support tickets found"
                    description="Customer support tickets submitted from the portal will appear here."
                />
            ) : (
                <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                    <div className="overflow-x-auto">
                        <table className="min-w-full divide-y divide-slate-100 text-sm">
                            <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                <tr>
                                    <th className="px-5 py-3.5">Ticket</th>
                                    <th className="px-5 py-3.5">Customer</th>
                                    <th className="px-5 py-3.5">Priority</th>
                                    <th className="px-5 py-3.5">Status</th>
                                    <th className="px-5 py-3.5">Technician</th>
                                    <th className="px-5 py-3.5 text-right">Actions</th>
                                </tr>
                            </thead>
                            <tbody className="divide-y divide-slate-100">
                                {tickets.map((t) => (
                                    <tr key={t.id} className="hover:bg-slate-50/70">
                                        <td className="px-5 py-3.5">
                                            <Link
                                                href={`/admin/tickets/${t.id}`}
                                                className="font-mono text-xs font-bold text-indigo-600 hover:underline"
                                            >
                                                {t.ticket_number}
                                            </Link>
                                            <p className="font-medium text-slate-900">{t.subject}</p>
                                            <p className="text-[11px] uppercase text-slate-400">{t.category}</p>
                                        </td>
                                        <td className="px-5 py-3.5">
                                            <Link
                                                href={`/admin/customers/${t.customer_id}`}
                                                className="font-medium text-slate-900 hover:text-indigo-600"
                                            >
                                                {t.customer_name}
                                            </Link>
                                            <p className="text-xs text-slate-500">
                                                {t.package_name ?? t.customer_code}
                                            </p>
                                        </td>
                                        <td className="px-5 py-3.5">
                                            <StatusBadge status={t.priority} />
                                        </td>
                                        <td className="px-5 py-3.5">
                                            <StatusBadge status={t.status} />
                                        </td>
                                        <td className="px-5 py-3.5 text-xs text-slate-600">
                                            {t.assigned_to_name ?? <span className="text-slate-400">Unassigned</span>}
                                        </td>
                                        <td className="px-5 py-3.5 text-right whitespace-nowrap">
                                            <div className="inline-flex items-center gap-1.5">
                                                {!t.assigned_to_name && (
                                                    <button
                                                        type="button"
                                                        onClick={() => router.post(`/admin/tickets/${t.id}/claim`)}
                                                        className="rounded-lg bg-indigo-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                                                    >
                                                        Claim Ticket
                                                    </button>
                                                )}
                                                <Link
                                                    href={`/admin/tickets/${t.id}`}
                                                    className="rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-200"
                                                >
                                                    Manage
                                                </Link>
                                            </div>
                                        </td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                    <div className="px-5 py-3 border-t border-slate-100">
                        <Pagination meta={pagination} baseUrl="/admin/tickets" params={{ status, priority }} />
                    </div>
                </div>
            )}
        </AppLayout>
    );
}
