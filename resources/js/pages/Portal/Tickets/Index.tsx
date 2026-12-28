import { Link, router, useForm } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import { SortableTh, nextSortDirection } from '../../../components/SortableTable';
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
    search: string;
    status: string;
    category: string;
    sort: string;
    dir: string;
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function PortalTicketsIndex({
    tickets,
    subscriptions,
    has_customer,
    pagination,
    search: initialSearch,
    status: initialStatus,
    category: initialCategory,
    sort: activeSort,
    dir: activeDir,
}: Props) {
    const [search, setSearch] = useState(initialSearch);
    const [status, setStatus] = useState(initialStatus);
    const [category, setCategory] = useState(initialCategory);

    const form = useForm({
        subscription_id: subscriptions[0]?.id?.toString() ?? '',
        category: 'gangguan',
        priority: 'medium',
        subject: '',
        description: '',
    });

    const visit = (next: { search?: string; status?: string; category?: string; sort?: string; dir?: string }) => {
        const params: Record<string, string> = {};
        if (next.search) params.search = next.search;
        if (next.status) params.status = next.status;
        if (next.category) params.category = next.category;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/portal/tickets', params, { preserveState: true, replace: true });
    };

    const handleFilter = (e: FormEvent) => {
        e.preventDefault();
        visit({ search, status, category, sort: activeSort, dir: activeDir });
    };

    const handleReset = () => {
        setSearch('');
        setStatus('');
        setCategory('');
        router.get('/portal/tickets', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visit({
            search: initialSearch,
            status: initialStatus,
            category: initialCategory,
            sort: key,
            dir: nextDir,
        });
    };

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
                <div className={`${has_customer ? 'lg:col-span-2' : 'lg:col-span-3'} space-y-4`}>
                    <form
                        onSubmit={handleFilter}
                        className="rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-sm flex flex-wrap items-center gap-2"
                    >
                        <input
                            type="search"
                            value={search}
                            onChange={(e) => setSearch(e.target.value)}
                            placeholder="Search ticket # or subject..."
                            className="flex-1 min-w-[160px] rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm text-slate-900"
                        />
                        <select
                            value={category}
                            onChange={(e) => setCategory(e.target.value)}
                            className="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm text-slate-800"
                        >
                            <option value="">All Categories</option>
                            <option value="gangguan">Service Outage</option>
                            <option value="tagihan">Billing</option>
                            <option value="pemasangan">Installation</option>
                            <option value="lainnya">Other</option>
                        </select>
                        <select
                            value={status}
                            onChange={(e) => setStatus(e.target.value)}
                            className="rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm text-slate-800"
                        >
                            <option value="">All Statuses</option>
                            <option value="open">OPEN</option>
                            <option value="in_progress">IN PROGRESS</option>
                            <option value="resolved">RESOLVED</option>
                            <option value="closed">CLOSED</option>
                        </select>
                        <button
                            type="submit"
                            className="rounded-xl bg-slate-800 hover:bg-slate-900 px-3.5 py-1.5 text-sm font-semibold text-white cursor-pointer"
                        >
                            Filter
                        </button>
                        {(initialSearch || initialStatus || initialCategory) && (
                            <button
                                type="button"
                                onClick={handleReset}
                                className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-3 py-1.5 text-sm font-semibold text-slate-600 cursor-pointer"
                            >
                                Reset
                            </button>
                        )}
                    </form>

                    {tickets.length === 0 ? (
                        <EmptyState
                            title="No support tickets found"
                            description="No tickets match your filter, or create a new ticket using the form on the left."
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
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Category"
                                                sortKey="category"
                                                activeKey={activeSort}
                                                direction={activeDir}
                                                onSort={handleSort}
                                                className="px-5 py-3"
                                            />
                                            <SortableTh
                                                label="Status"
                                                sortKey="status"
                                                activeKey={activeSort}
                                                direction={activeDir}
                                                onSort={handleSort}
                                                className="px-5 py-3"
                                            />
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
                                <Pagination
                                    meta={pagination}
                                    baseUrl="/portal/tickets"
                                    params={{
                                        search: initialSearch,
                                        status: initialStatus,
                                        category: initialCategory,
                                        sort: activeSort,
                                        dir: activeDir,
                                    }}
                                />
                            </div>
                        </div>
                    )}
                </div>
            </div>
        </AppLayout>
    );
}
