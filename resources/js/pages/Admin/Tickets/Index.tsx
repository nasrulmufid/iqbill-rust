import { Link, router } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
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
    search: string;
    status: string;
    priority: string;
    sort: string;
    dir: string;
};

export default function AdminTicketsIndex({
    tickets,
    pagination,
    search: initialSearch,
    status: initialStatus,
    priority: initialPriority,
    sort: activeSort,
    dir: activeDir,
}: Props) {
    const [search, setSearch] = useState(initialSearch);
    const [status, setStatus] = useState(initialStatus);
    const [priority, setPriority] = useState(initialPriority);

    const visit = (next: { search?: string; status?: string; priority?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.search) params.search = next.search;
        if (next.status) params.status = next.status;
        if (next.priority) params.priority = next.priority;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/admin/tickets', params, { preserveState: true, replace: true });
    };

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        visit({ search, status, priority, sort: activeSort, dir: activeDir });
    };

    const handleReset = () => {
        setSearch('');
        setStatus('');
        setPriority('');
        router.get('/admin/tickets', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({
            search: initialSearch,
            status: initialStatus,
            priority: initialPriority,
            sort: key,
            dir: nextDir,
        });
    };

    return (
        <AppLayout
            title="Support Tickets"
            subtitle="Manage customer trouble tickets, technician claims, and internal notes."
            actions={
                <form onSubmit={handleFilter} className="flex flex-wrap items-center gap-2">
                    <input
                        type="search"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search ticket #, subject, customer..."
                        className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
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
                    {(initialSearch || initialStatus || initialPriority) && (
                        <button
                            type="button"
                            onClick={handleReset}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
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
                                    <SortableTh
                                        label="Ticket"
                                        sortKey="ticket_number"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                    />
                                    <SortableTh
                                        label="Customer"
                                        sortKey="customer_name"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                    />
                                    <SortableTh
                                        label="Priority"
                                        sortKey="priority"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                    />
                                    <SortableTh
                                        label="Status"
                                        sortKey="status"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                    />
                                    <SortableTh
                                        label="Technician"
                                        sortKey="assigned_to"
                                        activeKey={activeSort}
                                        direction={activeDir}
                                        onSort={handleSort}
                                    />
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
                        <Pagination
                            meta={pagination}
                            baseUrl="/admin/tickets"
                            params={{
                                search: initialSearch,
                                status: initialStatus,
                                priority: initialPriority,
                                sort: activeSort,
                                dir: activeDir,
                            }}
                        />
                    </div>
                </div>
            )}
        </AppLayout>
    );
}
