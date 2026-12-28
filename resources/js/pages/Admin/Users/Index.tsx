import { router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import Modal from '../../../components/Modal';
import { SortableTh, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';
import type { SharedProps, UserRole } from '../../../types';

type UserRow = {
    id: number;
    name: string;
    email: string | null;
    username: string | null;
    phone: string | null;
    role: UserRole;
    is_active: boolean;
    must_change_password: boolean;
    last_login_at: string | null;
    created_at: string;
};

type Props = {
    users: UserRow[];
    filters: {
        search: string;
        role: string;
    };
};

const LABEL_CLS = 'block text-xs font-medium text-slate-600';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

const EMPTY_FORM = {
    name: '',
    email: '',
    username: '',
    phone: '',
    role: 'noc' as UserRole,
    password: '',
    is_active: true,
    must_change_password: false,
};

const USER_SORT_ACCESSORS = {
    name: (u: UserRow) => u.name,
    role: (u: UserRow) => u.role,
    status: (u: UserRow) => (u.is_active ? 'active' : 'inactive'),
};

export default function UsersIndex({ users, filters }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const [search, setSearch] = useState(filters.search);
    const [roleFilter, setRoleFilter] = useState(filters.role);
    const [statusFilter, setStatusFilter] = useState<'all' | 'active' | 'inactive'>('all');
    const [showForm, setShowForm] = useState(false);
    const [editing, setEditing] = useState<UserRow | null>(null);

    const form = useForm({ ...EMPTY_FORM });

    const filteredUsers = useMemo(() => {
        if (statusFilter === 'all') return users;
        return users.filter((u) => (statusFilter === 'active' ? u.is_active : !u.is_active));
    }, [users, statusFilter]);

    const {
        sortedItems: sortedUsers,
        sortKey,
        sortDir,
        toggleSort,
    } = useClientSort(filteredUsers, USER_SORT_ACCESSORS);

    const applyFilter = (e: FormEvent) => {
        e.preventDefault();
        router.get('/admin/users', { search, role: roleFilter }, { preserveState: true });
    };

    const resetFilter = () => {
        setSearch('');
        setRoleFilter('all');
        setStatusFilter('all');
        router.get('/admin/users', {}, { preserveState: true });
    };

    const openCreate = () => {
        setEditing(null);
        form.setData({ ...EMPTY_FORM });
        form.clearErrors();
        setShowForm(true);
    };

    const openEdit = (u: UserRow) => {
        setEditing(u);
        form.setData({
            name: u.name,
            email: u.email ?? '',
            username: u.username ?? '',
            phone: u.phone ?? '',
            role: u.role,
            password: '',
            is_active: u.is_active,
            must_change_password: u.must_change_password,
        });
        form.clearErrors();
        setShowForm(true);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        if (editing) {
            form.put(`/admin/users/${editing.id}`, {
                onSuccess: () => setShowForm(false),
            });
        } else {
            form.post('/admin/users', {
                onSuccess: () => setShowForm(false),
            });
        }
    };

    const handleToggle = (u: UserRow) => {
        router.patch(`/admin/users/${u.id}/toggle`);
    };

    const handleDelete = (u: UserRow) => {
        if (window.confirm(`Delete user ${u.name}? This action cannot be undone.`)) {
            router.delete(`/admin/users/${u.id}`);
        }
    };

    const formErrors = Object.values(form.errors);

    return (
        <AppLayout
            title="Application User Management"
            subtitle="Manage Super Admin, Finance, NOC, and Customer Portal user access."
            actions={
                <button
                    type="button"
                    onClick={openCreate}
                    className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700 transition cursor-pointer"
                >
                    <svg className="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2.2}>
                        <path strokeLinecap="round" strokeLinejoin="round" d="M12 4v16m8-8H4" />
                    </svg>
                    Add User
                </button>
            }
        >
            <div className="space-y-5">
                {/* Filter Card */}
                <form
                    onSubmit={applyFilter}
                    className="bg-white rounded-2xl border border-slate-200/80 p-4 flex flex-wrap items-center gap-2 shadow-sm"
                >
                    <input
                        type="text"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search name, username, or email..."
                        className="flex-1 min-w-[200px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900"
                    />
                    <select
                        value={roleFilter}
                        onChange={(e) => setRoleFilter(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="all">All Roles</option>
                        <option value="super_admin">SUPER ADMIN</option>
                        <option value="finance">FINANCE</option>
                        <option value="noc">NOC</option>
                        <option value="customer">CUSTOMER</option>
                    </select>
                    <select
                        value={statusFilter}
                        onChange={(e) => setStatusFilter(e.target.value as 'all' | 'active' | 'inactive')}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="all">All Statuses</option>
                        <option value="active">Active</option>
                        <option value="inactive">Inactive</option>
                    </select>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white cursor-pointer"
                    >
                        Filter
                    </button>
                    {(filters.search || (filters.role && filters.role !== 'all') || statusFilter !== 'all') && (
                        <button
                            type="button"
                            onClick={resetFilter}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-600 cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                </form>

                {/* Users Table */}
                {sortedUsers.length === 0 ? (
                    <EmptyState
                        title="No users found"
                        description="No user accounts match your search, role, or status filter."
                        action={
                            <button
                                type="button"
                                onClick={openCreate}
                                className="rounded-xl bg-indigo-600 px-4 py-2 text-xs font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                            >
                                + Add User
                            </button>
                        }
                    />
                ) : (
                    <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-sm">
                                <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                    <tr>
                                        <SortableTh
                                            label="User"
                                            sortKey="name"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="Role"
                                            sortKey="role"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={sortKey}
                                            direction={sortDir}
                                            onSort={toggleSort}
                                        />
                                        <th className="px-5 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {sortedUsers.map((u) => {
                                        const isSelf = auth.user?.id === u.id;
                                        return (
                                            <tr key={u.id} className="hover:bg-slate-50/70">
                                                <td className="px-5 py-3.5">
                                                    <p className="font-semibold text-slate-900">{u.name}</p>
                                                    <p className="text-xs text-slate-500">
                                                        {[u.email, u.username ? `@${u.username}` : null, u.phone]
                                                            .filter(Boolean)
                                                            .join(' · ')}
                                                    </p>
                                                </td>
                                                <td className="px-5 py-3.5 font-mono text-xs font-semibold uppercase text-indigo-700">
                                                    {u.role.replace('_', ' ')}
                                                </td>
                                                <td className="px-5 py-3.5">
                                                    <StatusBadge status={u.is_active ? 'active' : 'inactive'} />
                                                </td>
                                                <td className="px-5 py-3.5 text-right whitespace-nowrap">
                                                    <div className="inline-flex items-center gap-1.5">
                                                        <button
                                                            type="button"
                                                            onClick={() => openEdit(u)}
                                                            className="rounded-lg bg-slate-100 px-2.5 py-1 text-xs font-semibold text-slate-700 hover:bg-slate-200 cursor-pointer"
                                                        >
                                                            Edit
                                                        </button>
                                                        {!isSelf && (
                                                            <button
                                                                type="button"
                                                                onClick={() => handleToggle(u)}
                                                                className="rounded-lg border border-slate-200 bg-white px-2.5 py-1 text-xs font-medium text-slate-700 hover:bg-slate-50 cursor-pointer"
                                                            >
                                                                {u.is_active ? 'Deactivate' : 'Activate'}
                                                            </button>
                                                        )}
                                                        {!isSelf && (
                                                            <button
                                                                type="button"
                                                                onClick={() => handleDelete(u)}
                                                                className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 cursor-pointer"
                                                            >
                                                                Delete
                                                            </button>
                                                        )}
                                                    </div>
                                                </td>
                                            </tr>
                                        );
                                    })}
                                </tbody>
                            </table>
                        </div>
                    </div>
                )}
            </div>

            {/* Add / Edit User Modal — Compact max-w-md vertical stack matching iqbill-php */}
            <Modal
                open={showForm}
                onClose={() => setShowForm(false)}
                title={editing ? 'Edit User' : 'Add New User'}
                subtitle={editing ? undefined : 'Create an access account for staff or portal users.'}
                maxWidth="md"
            >
                <form onSubmit={handleSubmit} className="space-y-3">
                    {formErrors.length > 0 && (
                        <div className="rounded-xl border border-rose-200 bg-rose-50 p-3 text-xs text-rose-700 space-y-1">
                            {formErrors.map((err, i) => (
                                <p key={i}>{err}</p>
                            ))}
                        </div>
                    )}

                    <div>
                        <label className={LABEL_CLS}>Full Name *</label>
                        <input
                            type="text"
                            required
                            placeholder="John Doe"
                            value={form.data.name}
                            onChange={(e) => form.setData('name', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div>
                        <label className={LABEL_CLS}>Login Email *</label>
                        <input
                            type="email"
                            placeholder="name@iqbill.local"
                            value={form.data.email}
                            onChange={(e) => form.setData('email', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div>
                        <label className={LABEL_CLS}>Username (Optional)</label>
                        <input
                            type="text"
                            placeholder="noc01"
                            value={form.data.username}
                            onChange={(e) => form.setData('username', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>

                    <div>
                        <label className={LABEL_CLS}>WhatsApp Number (Optional)</label>
                        <input
                            type="text"
                            placeholder="6281234567890"
                            value={form.data.phone}
                            onChange={(e) => form.setData('phone', e.target.value)}
                            className={`${INPUT_CLS} font-mono`}
                        />
                    </div>

                    <div>
                        <label className={LABEL_CLS}>Role *</label>
                        <select
                            required
                            value={form.data.role}
                            onChange={(e) => form.setData('role', e.target.value as UserRole)}
                            className={INPUT_CLS}
                        >
                            <option value="super_admin">SUPER ADMIN</option>
                            <option value="finance">FINANCE</option>
                            <option value="noc">NOC</option>
                            <option value="customer">CUSTOMER</option>
                        </select>
                    </div>

                    <div>
                        <label className={LABEL_CLS}>{editing ? 'New Password (Optional)' : 'Password *'}</label>
                        <input
                            type="password"
                            required={!editing}
                            minLength={editing ? undefined : 8}
                            placeholder={editing ? 'Leave blank to keep current password' : 'Minimum 8 characters'}
                            value={form.data.password}
                            onChange={(e) => form.setData('password', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div className="flex justify-end gap-2 pt-3 border-t border-slate-100">
                        <button
                            type="button"
                            onClick={() => setShowForm(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={form.processing}
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-5 py-2 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {form.processing ? 'Saving...' : editing ? 'Save' : 'Save User'}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
