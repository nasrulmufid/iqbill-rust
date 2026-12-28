import { Link, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useEffect, useMemo, useState } from 'react';
import EmptyState from '../../../components/EmptyState';
import LeafletMapPicker from '../../../components/LeafletMapPicker';
import Modal from '../../../components/Modal';
import Pagination, { type PaginationMeta } from '../../../components/Pagination';
import PppoeIpInput, { type IpCheckStatus } from '../../../components/PppoeIpInput';
import { SortableTh, nextSortDirection, useClientSort } from '../../../components/SortableTable';
import StatusBadge from '../../../components/StatusBadge';
import AppLayout from '../../../layouts/AppLayout';

type CustomerListItem = {
    id: number;
    customer_code: string;
    full_name: string;
    phone_whatsapp: string;
    email: string | null;
    installation_address: string;
    portal_username: string | null;
    subscriptions_count: number;
    primary_status: string | null;
    primary_package: string | null;
    primary_next_billing: string | null;
};

type SelectOption = {
    id: number;
    label: string;
    extra: string | null;
};

type ImportRowFailure = {
    row: number;
    customer_code: string;
    full_name: string;
    service_username: string;
    reason: string;
};

type ImportReport = {
    total_rows: number;
    imported: number;
    updated: number;
    failed: number;
    isolated: number;
    invoices_created: number;
    failures: ImportRowFailure[];
};

type Props = {
    customers: CustomerListItem[];
    pagination: PaginationMeta;
    search: string;
    status: string;
    package_id: string;
    sort: string;
    dir: string;
    packages: SelectOption[];
    routers: SelectOption[];
};

const LABEL_CLS = 'block text-xs font-medium text-slate-700';
const INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

function parseImportReport(raw: unknown): ImportReport | null {
    if (!raw || typeof raw !== 'object') return null;
    const obj = raw as Record<string, unknown>;
    if (typeof obj.failed !== 'number' || !Array.isArray(obj.failures)) return null;
    return {
        total_rows: typeof obj.total_rows === 'number' ? obj.total_rows : 0,
        imported: typeof obj.imported === 'number' ? obj.imported : 0,
        updated: typeof obj.updated === 'number' ? obj.updated : 0,
        failed: obj.failed,
        isolated: typeof obj.isolated === 'number' ? obj.isolated : 0,
        invoices_created: typeof obj.invoices_created === 'number' ? obj.invoices_created : 0,
        failures: obj.failures
            .filter((item): item is Record<string, unknown> => Boolean(item && typeof item === 'object'))
            .map((item) => ({
                row: typeof item.row === 'number' ? item.row : 0,
                customer_code: typeof item.customer_code === 'string' ? item.customer_code : '',
                full_name: typeof item.full_name === 'string' ? item.full_name : '',
                service_username: typeof item.service_username === 'string' ? item.service_username : '',
                reason: typeof item.reason === 'string' ? item.reason : '',
            })),
    };
}

function escapeCsvCell(value: string): string {
    const safe = /^[=+\-@\t\r]/.test(value.trimStart()) ? `'${value}` : value;
    if (/[",\r\n]/.test(safe)) {
        return `"${safe.replace(/"/g, '""')}"`;
    }
    return safe;
}

function downloadFailedRowsCsv(report: ImportReport) {
    const header = ['row', 'customer_code', 'full_name', 'service_username', 'reason'];
    const lines = [
        header.join(','),
        ...report.failures.map((f) =>
            [
                String(f.row),
                escapeCsvCell(f.customer_code),
                escapeCsvCell(f.full_name),
                escapeCsvCell(f.service_username),
                escapeCsvCell(f.reason),
            ].join(','),
        ),
    ];
    const blob = new Blob([`${lines.join('\n')}\n`], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `customer-import-failed-${new Date().toISOString().slice(0, 10)}.csv`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
}

function normalizeWhatsappInput(raw: string): string {
    const digits = raw.replace(/\D/g, '');
    if (digits.startsWith('0')) return `62${digits.slice(1)}`;
    if (digits.startsWith('8')) return `62${digits}`;
    return digits;
}

const FAILURE_SORT_ACCESSORS = {
    row: (item: ImportRowFailure) => item.row,
    customer_code: (item: ImportRowFailure) => item.customer_code,
    full_name: (item: ImportRowFailure) => item.full_name,
    service_username: (item: ImportRowFailure) => item.service_username,
    reason: (item: ImportRowFailure) => item.reason,
};

export default function CustomersIndex({
    customers,
    pagination,
    search: initialSearch,
    status: initialStatus,
    package_id: initialPackageId,
    sort: activeSort,
    dir: activeDir,
    packages,
    routers,
}: Props) {
    const page = usePage();
    const flashedImportReport = useMemo(() => parseImportReport(page.flash?.import_report), [page.flash]);
    const [importReport, setImportReport] = useState<ImportReport | null>(flashedImportReport);
    const [failureQuery, setFailureQuery] = useState('');
    const [search, setSearch] = useState(initialSearch);
    const [statusFilter, setStatusFilter] = useState(initialStatus);
    const [packageFilter, setPackageFilter] = useState(initialPackageId);
    const [showCreate, setShowCreate] = useState(false);
    const [showBulk, setShowBulk] = useState(false);
    const [showImport, setShowImport] = useState(false);
    const [selectedIds, setSelectedIds] = useState<number[]>([]);
    const [geoNote, setGeoNote] = useState<string | null>(null);
    const [ipStatus, setIpStatus] = useState<IpCheckStatus>('empty');

    const filteredFailures = useMemo(() => {
        const list = importReport?.failures ?? [];
        const q = failureQuery.trim().toLowerCase();
        if (!q) return list;
        return list.filter(
            (f) =>
                String(f.row).includes(q) ||
                f.customer_code.toLowerCase().includes(q) ||
                f.full_name.toLowerCase().includes(q) ||
                f.service_username.toLowerCase().includes(q) ||
                f.reason.toLowerCase().includes(q),
        );
    }, [importReport, failureQuery]);

    const {
        sortedItems: sortedFailures,
        sortKey: failureSortKey,
        sortDir: failureSortDir,
        toggleSort: toggleFailureSort,
    } = useClientSort(filteredFailures, FAILURE_SORT_ACCESSORS);

    useEffect(() => {
        if (flashedImportReport) {
            setImportReport(flashedImportReport);
        }
    }, [flashedImportReport]);

    // Bulk modal local direction + positive day count
    const [bulkDirection, setBulkDirection] = useState<'extend' | 'reduce'>('extend');
    const [bulkDays, setBulkDays] = useState(7);

    const createForm = useForm({
        customer_code: '',
        full_name: '',
        nik_npwp: '',
        phone_whatsapp: '',
        email: '',
        installation_address: '',
        latitude: '',
        longitude: '',
        portal_username: '',
        portal_password: '',
        package_id: '',
        mikrotik_router_id: '',
        service_username: '',
        service_password: '',
        static_ip_address: '',
        isolir_profile_name: '',
        billing_day: '1',
        isolir_day: '',
        auto_isolate: true,
        payment_method: 'online',
    });

    const bulkForm = useForm({
        target_scope: 'all_active',
        customer_ids: [] as number[],
        delta_days: 7,
        reason: '',
    });

    const importForm = useForm<{ file: File | null }>({
        file: null,
    });

    const activeCustomersOnPage = useMemo(() => customers.filter((c) => c.primary_status === 'active'), [customers]);

    const selectedStats = useMemo(() => {
        const selectedSet = new Set(selectedIds);
        let active = 0;
        let nonActive = 0;
        for (const c of customers) {
            if (!selectedSet.has(c.id)) continue;
            if (c.primary_status === 'active') active += 1;
            else nonActive += 1;
        }
        return { total: selectedIds.length, active, nonActive };
    }, [customers, selectedIds]);

    const allPageSelected = customers.length > 0 && customers.every((c) => selectedIds.includes(c.id));

    const toggleSelectAll = () => {
        if (allPageSelected) {
            setSelectedIds([]);
        } else {
            setSelectedIds(customers.map((c) => c.id));
        }
    };

    const selectActiveOnPage = () => {
        setSelectedIds(activeCustomersOnPage.map((c) => c.id));
    };

    const toggleSelect = (id: number) => {
        setSelectedIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
    };

    const visitCustomers = (next: {
        search?: string;
        status?: string;
        package_id?: string;
        sort?: string;
        dir?: string;
    }) => {
        const params: Record<string, string> = {};
        if (next.search) params.search = next.search;
        if (next.status && next.status !== 'all') params.status = next.status;
        if (next.package_id) params.package_id = next.package_id;
        if (next.sort) {
            params.sort = next.sort;
            params.dir = next.dir || 'asc';
        }
        router.get('/admin/customers', params, { preserveState: true, replace: true });
    };

    const handleSearch = (e: FormEvent) => {
        e.preventDefault();
        visitCustomers({
            search,
            status: statusFilter,
            package_id: packageFilter,
            sort: activeSort,
            dir: activeDir,
        });
    };

    const resetSearch = () => {
        setSearch('');
        setStatusFilter('');
        setPackageFilter('');
        router.get('/admin/customers', {}, { preserveState: true, replace: true });
    };

    const handleSort = (key: string) => {
        const nextDir = nextSortDirection(activeSort, activeDir, key);
        visitCustomers({
            search: initialSearch,
            status: initialStatus,
            package_id: initialPackageId,
            sort: key,
            dir: nextDir,
        });
    };

    const openBulkModal = () => {
        bulkForm.setData('target_scope', selectedIds.length > 0 ? 'selected' : 'all_active');
        setShowBulk(true);
    };

    const useCurrentLocation = () => {
        if (!navigator.geolocation) {
            setGeoNote('Browser does not support Geolocation.');
            return;
        }
        setGeoNote('Detecting GPS coordinates...');
        navigator.geolocation.getCurrentPosition(
            (pos) => {
                createForm.setData({
                    ...createForm.data,
                    latitude: pos.coords.latitude.toFixed(7),
                    longitude: pos.coords.longitude.toFixed(7),
                });
                setGeoNote('GPS coordinates captured.');
            },
            () => setGeoNote('Unable to read GPS coordinates. You can enter Latitude & Longitude manually.'),
        );
    };

    const handleCreate = (e: FormEvent) => {
        e.preventDefault();
        createForm.transform((data) => ({
            ...data,
            latitude: data.latitude.trim() ? data.latitude.trim() : null,
            longitude: data.longitude.trim() ? data.longitude.trim() : null,
            static_ip_address: data.static_ip_address.trim() || null,
            isolir_profile_name: data.isolir_profile_name.trim() || null,
            package_id: data.package_id ? Number(data.package_id) : null,
            mikrotik_router_id: data.mikrotik_router_id ? Number(data.mikrotik_router_id) : null,
            billing_day: data.billing_day ? Number(data.billing_day) : null,
            isolir_day: data.isolir_day ? Number(data.isolir_day) : null,
        }));
        createForm.post('/admin/customers', {
            onSuccess: () => {
                setShowCreate(false);
                createForm.reset();
                setGeoNote(null);
                setIpStatus('empty');
            },
        });
    };

    const signedDeltaDays = bulkDirection === 'extend' ? Math.abs(bulkDays) : -Math.abs(bulkDays);
    const bulkSubmitDisabled =
        bulkForm.processing ||
        bulkDays < 1 ||
        bulkDays > 365 ||
        (bulkForm.data.target_scope === 'selected' && selectedStats.active === 0);

    const handleBulk = (e: FormEvent) => {
        e.preventDefault();
        bulkForm.transform((data) => ({
            ...data,
            customer_ids: data.target_scope === 'selected' ? selectedIds : [],
            delta_days: signedDeltaDays,
        }));
        bulkForm.post('/admin/customers/bulk-active-period', {
            onSuccess: () => {
                setShowBulk(false);
                setSelectedIds([]);
            },
        });
    };

    const handleImport = (e: FormEvent) => {
        e.preventDefault();
        importForm.post('/admin/customers/import', {
            forceFormData: true,
            onSuccess: () => {
                setShowImport(false);
                importForm.reset();
            },
        });
    };

    const handleDelete = (customer: CustomerListItem) => {
        if (window.confirm(`Delete customer ${customer.full_name} (${customer.customer_code})?`)) {
            router.delete(`/admin/customers/${customer.id}`);
        }
    };

    const broadcastHref =
        selectedIds.length > 0
            ? `/admin/whatsapp/broadcast?segment=manual&customer_ids=${selectedIds.join(',')}`
            : '/admin/whatsapp/broadcast';

    const createErrors = Object.values(createForm.errors);

    return (
        <AppLayout
            title="Customers List"
            subtitle="Manage customer details, service packages, PPPoE IPs, installation locations, and internet access status."
            actions={
                <div className="flex flex-wrap items-center gap-2">
                    <button
                        type="button"
                        onClick={openBulkModal}
                        className="inline-flex items-center gap-1.5 rounded-xl border border-indigo-200 bg-indigo-50 px-3.5 py-2 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 transition cursor-pointer"
                    >
                        <svg className="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2}>
                            <path
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z"
                            />
                        </svg>
                        Bulk Active Period{selectedIds.length > 0 ? ` (${selectedIds.length})` : ''}
                    </button>
                    <Link
                        href={broadcastHref}
                        className="inline-flex items-center gap-1.5 rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2 text-xs font-semibold text-emerald-700 hover:bg-emerald-100 transition"
                    >
                        <svg className="h-4 w-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2}>
                            <path
                                strokeLinecap="round"
                                strokeLinejoin="round"
                                d="M8 10h.01M12 10h.01M16 10h.01M21 12c0 4.418-4.03 8-9 8a9.863 9.863 0 01-4.255-.949L3 20l1.395-3.72C3.512 15.042 3 13.574 3 12c0-4.418 4.03-8 9-8s9 3.582 9 8z"
                            />
                        </svg>
                        {selectedIds.length > 0 ? `Send WA (${selectedIds.length} Selected)` : 'Broadcast WA'}
                    </Link>
                    <button
                        type="button"
                        onClick={() => setShowImport((v) => !v)}
                        className="rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-xs font-semibold text-slate-700 hover:bg-slate-50 transition cursor-pointer"
                    >
                        Import Excel
                    </button>
                    <a
                        href="/admin/customers/export"
                        className="rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2 text-xs font-semibold text-emerald-700 hover:bg-emerald-100 transition"
                    >
                        Export .xlsx
                    </a>
                    <button
                        type="button"
                        onClick={() => {
                            createForm.clearErrors();
                            setShowCreate(true);
                        }}
                        className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-600 px-4 py-2 text-sm font-semibold text-white shadow-sm hover:bg-indigo-700 transition cursor-pointer"
                    >
                        <svg
                            className="h-4 w-4"
                            fill="none"
                            viewBox="0 0 24 24"
                            stroke="currentColor"
                            strokeWidth={2.2}
                        >
                            <path strokeLinecap="round" strokeLinejoin="round" d="M12 4v16m8-8H4" />
                        </svg>
                        Add Customer
                    </button>
                </div>
            }
        >
            <div className="space-y-5">
                {/* Collapsible Import Excel Bar */}
                {showImport && (
                    <form
                        onSubmit={handleImport}
                        className="bg-white rounded-2xl border border-slate-200/80 p-4 space-y-2.5 shadow-sm"
                    >
                        <div className="flex flex-wrap items-center justify-between gap-3">
                            <div className="flex flex-wrap items-center gap-3">
                                <input
                                    type="file"
                                    accept=".xlsx,.csv"
                                    required
                                    onChange={(e) => importForm.setData('file', e.target.files?.[0] ?? null)}
                                    className="text-xs text-slate-600 file:mr-3 file:rounded-lg file:border-0 file:bg-indigo-50 file:px-3 file:py-2 file:text-xs file:font-semibold file:text-indigo-700 hover:file:bg-indigo-100"
                                />
                                <button
                                    type="submit"
                                    disabled={importForm.processing}
                                    className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                                >
                                    {importForm.processing ? 'Importing...' : 'Upload & Import'}
                                </button>
                            </div>
                            <a
                                href="/admin/customers/import-template"
                                className="text-xs font-semibold text-indigo-600 hover:text-indigo-700 hover:underline"
                            >
                                Download .xlsx Template
                            </a>
                        </div>
                        {importForm.errors.file && (
                            <p className="text-xs font-medium text-rose-600">{importForm.errors.file}</p>
                        )}
                        <p className="text-[11px] text-slate-500 leading-relaxed">
                            Migrasi billing lama: isi kolom{' '}
                            <code className="rounded bg-slate-100 px-1 py-0.5 font-mono text-slate-700">
                                expired_day
                            </code>{' '}
                            dengan tanggal lengkap (<code className="font-mono">DD-MM-YYYY</code>, mis.{' '}
                            <code className="font-mono">16-12-2026</code>). Jika sudah lewat hari ini layanan otomatis{' '}
                            <strong className="text-slate-700">Isolated</strong> + invoice{' '}
                            <strong className="text-slate-700">Overdue</strong>; jika masuk{' '}
                            <strong className="text-slate-700">H-7</strong> invoice otomatis terbit; jika &gt; H-7
                            invoice diterbitkan otomatis oleh scheduler saat H-7. Kolom{' '}
                            <code className="font-mono">billing_day</code> &amp;{' '}
                            <code className="font-mono">isolir_day</code> adalah tanggal siklus bulanan (opsional jika{' '}
                            <code className="font-mono">expired_day</code> diisi).
                        </p>
                    </form>
                )}

                {/* Import Validation Report */}
                {importReport && importReport.failed > 0 && (
                    <div className="rounded-2xl border border-rose-200 bg-white shadow-sm overflow-hidden">
                        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-rose-100 bg-rose-50/70 px-5 py-3.5">
                            <div>
                                <h3 className="text-sm font-bold text-rose-900">
                                    Laporan Validasi Import ({importReport.failed} baris gagal dari{' '}
                                    {importReport.total_rows} baris)
                                </h3>
                                <p className="mt-0.5 text-xs text-rose-700">
                                    Baru: <strong>{importReport.imported}</strong> &middot; Diperbarui:{' '}
                                    <strong>{importReport.updated}</strong> &middot; Isolated:{' '}
                                    <strong>{importReport.isolated}</strong> &middot; Invoice terbit:{' '}
                                    <strong>{importReport.invoices_created}</strong> &middot; Gagal:{' '}
                                    <strong>{importReport.failed}</strong>. Baris yang gagal tidak disimpan agar data
                                    tetap konsisten.
                                </p>
                            </div>
                            <div className="flex items-center gap-2">
                                {importReport.failures.length > 0 && (
                                    <button
                                        type="button"
                                        onClick={() => downloadFailedRowsCsv(importReport)}
                                        className="rounded-xl border border-rose-300 bg-white px-3 py-1.5 text-xs font-semibold text-rose-700 hover:bg-rose-50 transition cursor-pointer"
                                    >
                                        Download Baris Gagal (.csv)
                                    </button>
                                )}
                                <button
                                    type="button"
                                    onClick={() => setImportReport(null)}
                                    className="rounded-xl border border-slate-200 bg-white px-3 py-1.5 text-xs font-semibold text-slate-600 hover:bg-slate-50 transition cursor-pointer"
                                >
                                    Tutup
                                </button>
                            </div>
                        </div>

                        {importReport.failures.length > 0 && (
                            <>
                                <div className="border-b border-slate-100 bg-white px-4 py-2 flex items-center justify-between gap-2">
                                    <input
                                        type="search"
                                        value={failureQuery}
                                        onChange={(e) => setFailureQuery(e.target.value)}
                                        placeholder="Filter baris gagal (nama, PPPoE, alasan)..."
                                        className="w-full max-w-xs rounded-lg border border-slate-300 bg-white px-3 py-1 text-xs text-slate-900"
                                    />
                                    <span className="text-[11px] text-slate-500 whitespace-nowrap">
                                        {sortedFailures.length} / {importReport.failures.length} baris
                                    </span>
                                </div>
                                <div className="max-h-72 overflow-auto">
                                    <table className="min-w-full divide-y divide-slate-200 text-xs">
                                        <thead className="bg-slate-50 sticky top-0">
                                            <tr>
                                                <SortableTh
                                                    label="Baris"
                                                    sortKey="row"
                                                    activeKey={failureSortKey}
                                                    direction={failureSortDir}
                                                    onSort={toggleFailureSort}
                                                    className="px-4 py-2.5 text-left"
                                                />
                                                <SortableTh
                                                    label="Customer Code"
                                                    sortKey="customer_code"
                                                    activeKey={failureSortKey}
                                                    direction={failureSortDir}
                                                    onSort={toggleFailureSort}
                                                    className="px-4 py-2.5 text-left"
                                                />
                                                <SortableTh
                                                    label="Full Name"
                                                    sortKey="full_name"
                                                    activeKey={failureSortKey}
                                                    direction={failureSortDir}
                                                    onSort={toggleFailureSort}
                                                    className="px-4 py-2.5 text-left"
                                                />
                                                <SortableTh
                                                    label="PPPoE Username"
                                                    sortKey="service_username"
                                                    activeKey={failureSortKey}
                                                    direction={failureSortDir}
                                                    onSort={toggleFailureSort}
                                                    className="px-4 py-2.5 text-left"
                                                />
                                                <SortableTh
                                                    label="Alasan Gagal Validasi"
                                                    sortKey="reason"
                                                    activeKey={failureSortKey}
                                                    direction={failureSortDir}
                                                    onSort={toggleFailureSort}
                                                    className="px-4 py-2.5 text-left"
                                                />
                                            </tr>
                                        </thead>
                                        <tbody className="divide-y divide-slate-100 bg-white">
                                            {sortedFailures.map((item, idx) => (
                                                <tr key={`${item.row}-${idx}`} className="hover:bg-rose-50/40">
                                                    <td className="px-4 py-2 font-mono font-semibold text-slate-700 whitespace-nowrap">
                                                        #{item.row}
                                                    </td>
                                                    <td className="px-4 py-2 font-mono text-slate-700 whitespace-nowrap">
                                                        {item.customer_code || '-'}
                                                    </td>
                                                    <td className="px-4 py-2 text-slate-800 whitespace-nowrap">
                                                        {item.full_name || '-'}
                                                    </td>
                                                    <td className="px-4 py-2 font-mono text-slate-700 whitespace-nowrap">
                                                        {item.service_username || '-'}
                                                    </td>
                                                    <td className="px-4 py-2 text-rose-700">{item.reason}</td>
                                                </tr>
                                            ))}
                                            {sortedFailures.length === 0 && (
                                                <tr>
                                                    <td colSpan={5} className="px-4 py-4 text-center text-slate-500">
                                                        Tidak ada baris gagal yang cocok dengan filter.
                                                    </td>
                                                </tr>
                                            )}
                                        </tbody>
                                    </table>
                                </div>
                            </>
                        )}
                        {importReport.failed > importReport.failures.length && (
                            <div className="border-t border-rose-100 bg-rose-50/50 px-5 py-2 text-[11px] text-rose-700">
                                Menampilkan {importReport.failures.length} dari total {importReport.failed} baris yang
                                gagal.
                            </div>
                        )}
                    </div>
                )}

                {/* Search & Filter Card */}
                <form
                    onSubmit={handleSearch}
                    className="bg-white rounded-2xl border border-slate-200/80 p-4 flex flex-wrap items-center gap-2 shadow-sm"
                >
                    <input
                        type="search"
                        value={search}
                        onChange={(e) => setSearch(e.target.value)}
                        placeholder="Search Customer ID (IQ-...), name, WhatsApp, PPPoE username, or PPPoE IP..."
                        className="flex-1 min-w-[220px] rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900 placeholder:text-slate-400"
                    />
                    <select
                        value={statusFilter}
                        onChange={(e) => setStatusFilter(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800"
                    >
                        <option value="">All Statuses</option>
                        <option value="active">ACTIVE</option>
                        <option value="isolated">ISOLATED</option>
                        <option value="pending_installation">PENDING INSTALLATION</option>
                        <option value="suspended">SUSPENDED</option>
                        <option value="terminated">TERMINATED</option>
                    </select>
                    <select
                        value={packageFilter}
                        onChange={(e) => setPackageFilter(e.target.value)}
                        className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm text-slate-800 max-w-[220px]"
                    >
                        <option value="">All Packages</option>
                        {packages.map((p) => (
                            <option key={p.id} value={String(p.id)}>
                                {p.label}
                            </option>
                        ))}
                    </select>
                    <button
                        type="submit"
                        className="rounded-xl bg-slate-800 hover:bg-slate-900 px-4 py-2 text-sm font-semibold text-white transition cursor-pointer"
                    >
                        Filter
                    </button>
                    {(initialSearch || initialStatus || initialPackageId) && (
                        <button
                            type="button"
                            onClick={resetSearch}
                            className="rounded-xl border border-slate-300 bg-white hover:bg-slate-50 px-4 py-2 text-sm font-semibold text-slate-600 transition cursor-pointer"
                        >
                            Reset
                        </button>
                    )}
                    {activeCustomersOnPage.length > 0 && (
                        <button
                            type="button"
                            onClick={selectActiveOnPage}
                            className="rounded-xl border border-indigo-200 bg-indigo-50 hover:bg-indigo-100 px-3.5 py-2 text-xs font-semibold text-indigo-700 transition cursor-pointer"
                        >
                            Select Active on Page ({activeCustomersOnPage.length})
                        </button>
                    )}
                </form>

                {/* Selection Action Banner */}
                {selectedIds.length > 0 && (
                    <div className="rounded-2xl border border-indigo-200 bg-indigo-50 px-5 py-3 text-xs text-indigo-950 shadow-sm flex flex-wrap items-center justify-between gap-3">
                        <div className="font-medium">
                            <span className="font-bold">{selectedStats.total} customer(s) selected</span>
                            {' · '}
                            <span className="text-emerald-700 font-semibold">{selectedStats.active} Active</span>
                            {selectedStats.nonActive > 0 && (
                                <span className="text-amber-700">
                                    , {selectedStats.nonActive} Non-Active (skipped on bulk active period)
                                </span>
                            )}
                        </div>
                        <div className="flex flex-wrap items-center gap-2">
                            <button
                                type="button"
                                onClick={() => setSelectedIds([])}
                                className="rounded-lg border border-indigo-200 bg-white px-3 py-1.5 font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                            >
                                Clear Selection
                            </button>
                            <button
                                type="button"
                                onClick={openBulkModal}
                                className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-600 px-3 py-1.5 font-semibold text-white hover:bg-indigo-700 cursor-pointer"
                            >
                                Bulk Adjust Active Period
                            </button>
                            <Link
                                href={broadcastHref}
                                className="rounded-lg bg-emerald-600 px-3 py-1.5 font-semibold text-white hover:bg-emerald-700"
                            >
                                Open WA Broadcast Form &rarr;
                            </Link>
                        </div>
                    </div>
                )}

                {/* Customers Table */}
                {customers.length === 0 ? (
                    <EmptyState
                        title="No customers found"
                        description={
                            initialSearch || initialStatus || initialPackageId
                                ? 'No customer matches your active filters. Try adjusting or resetting the filter.'
                                : 'Register your first customer to provision PPPoE access and generate billing invoices.'
                        }
                        action={
                            <button
                                type="button"
                                onClick={() => setShowCreate(true)}
                                className="rounded-xl bg-indigo-600 hover:bg-indigo-700 px-4 py-2 text-xs font-semibold text-white cursor-pointer"
                            >
                                + Add Customer
                            </button>
                        }
                    />
                ) : (
                    <div className="rounded-2xl border border-slate-200/80 bg-white shadow-sm overflow-hidden">
                        <div className="overflow-x-auto">
                            <table className="min-w-full divide-y divide-slate-100 text-sm">
                                <thead className="bg-slate-50 text-left text-xs font-semibold uppercase tracking-wider text-slate-500">
                                    <tr>
                                        <th className="px-4 py-3.5 w-10">
                                            <input
                                                type="checkbox"
                                                checked={allPageSelected}
                                                onChange={toggleSelectAll}
                                                aria-label="Select all customers on page"
                                                className="h-4 w-4 rounded border-slate-300"
                                            />
                                        </th>
                                        <SortableTh
                                            label="Customer ID & Name"
                                            sortKey="name"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-4 py-3.5"
                                        />
                                        <SortableTh
                                            label="Contact & Portal"
                                            sortKey="contact"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-4 py-3.5"
                                        />
                                        <SortableTh
                                            label="Package & Services"
                                            sortKey="package"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-4 py-3.5"
                                        />
                                        <SortableTh
                                            label="Status"
                                            sortKey="status"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-4 py-3.5"
                                        />
                                        <SortableTh
                                            label="Active Until"
                                            sortKey="active_until"
                                            activeKey={activeSort}
                                            direction={activeDir}
                                            onSort={handleSort}
                                            className="px-4 py-3.5"
                                        />
                                        <th className="px-4 py-3.5 text-right">Actions</th>
                                    </tr>
                                </thead>
                                <tbody className="divide-y divide-slate-100">
                                    {customers.map((c) => (
                                        <tr key={c.id} className="hover:bg-slate-50/70 transition-colors">
                                            <td className="px-4 py-3.5">
                                                <input
                                                    type="checkbox"
                                                    checked={selectedIds.includes(c.id)}
                                                    onChange={() => toggleSelect(c.id)}
                                                    aria-label={`Select ${c.full_name}`}
                                                    className="h-4 w-4 rounded border-slate-300"
                                                />
                                            </td>
                                            <td className="px-4 py-3.5">
                                                <Link
                                                    href={`/admin/customers/${c.id}`}
                                                    className="font-mono text-xs font-bold text-indigo-600 hover:underline"
                                                >
                                                    {c.customer_code}
                                                </Link>
                                                <p className="font-semibold text-slate-900">{c.full_name}</p>
                                                <p className="text-xs text-slate-500 truncate max-w-xs">
                                                    {c.installation_address}
                                                </p>
                                            </td>
                                            <td className="px-4 py-3.5">
                                                <p className="font-mono text-xs font-medium text-slate-700">
                                                    {c.phone_whatsapp}
                                                </p>
                                                {c.portal_username && (
                                                    <p className="text-xs text-slate-500">
                                                        Portal:{' '}
                                                        <span className="font-mono text-indigo-600">
                                                            {c.portal_username}
                                                        </span>
                                                    </p>
                                                )}
                                            </td>
                                            <td className="px-4 py-3.5">
                                                <p className="font-medium text-slate-800">
                                                    {c.primary_package ?? 'No package'}
                                                </p>
                                                <p className="text-xs text-slate-500">
                                                    {c.subscriptions_count} subscription(s)
                                                </p>
                                            </td>
                                            <td className="px-4 py-3.5">
                                                <StatusBadge status={c.primary_status ?? 'pending_installation'} />
                                            </td>
                                            <td className="px-4 py-3.5 font-mono text-xs text-slate-600 whitespace-nowrap">
                                                {c.primary_next_billing ?? '—'}
                                            </td>
                                            <td className="px-4 py-3.5 text-right whitespace-nowrap">
                                                <div className="inline-flex items-center gap-1.5">
                                                    <Link
                                                        href={`/admin/customers/${c.id}`}
                                                        className="rounded-lg bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 transition"
                                                    >
                                                        Details
                                                    </Link>
                                                    <button
                                                        type="button"
                                                        onClick={() => handleDelete(c)}
                                                        className="rounded-lg bg-rose-50 px-2.5 py-1 text-xs font-semibold text-rose-700 hover:bg-rose-100 transition cursor-pointer"
                                                    >
                                                        Delete
                                                    </button>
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
                                baseUrl="/admin/customers"
                                params={{
                                    search: initialSearch,
                                    status: initialStatus,
                                    package_id: initialPackageId,
                                    sort: activeSort,
                                    dir: activeDir,
                                }}
                            />
                        </div>
                    </div>
                )}
            </div>

            {/* Add New Customer Modal — 5 Numbered Sections matching iqbill-php */}
            <Modal
                open={showCreate}
                onClose={() => setShowCreate(false)}
                title="Add New Customer"
                subtitle="Register customer identity, installation location, PPPoE service, initial payment, and portal login."
                maxWidth="4xl"
                headerTone="shaded"
            >
                <form onSubmit={handleCreate} className="space-y-6">
                    {createErrors.length > 0 && (
                        <div className="rounded-xl border border-rose-200 bg-rose-50 p-4 text-xs text-rose-700 space-y-1">
                            <p className="font-semibold">Please fix the following errors:</p>
                            <ul className="list-disc pl-4 space-y-0.5">
                                {createErrors.map((err, i) => (
                                    <li key={i}>{err}</li>
                                ))}
                            </ul>
                        </div>
                    )}

                    {/* 1. Customer Identity */}
                    <section className="space-y-4">
                        <h4 className="text-xs font-bold uppercase tracking-wider text-indigo-600">
                            1. Customer Identity
                        </h4>
                        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                            <div>
                                <label className={LABEL_CLS}>Customer ID (Optional)</label>
                                <input
                                    type="text"
                                    placeholder="Blank = auto IQ-YYMMDDxxx"
                                    value={createForm.data.customer_code}
                                    onChange={(e) => createForm.setData('customer_code', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Full Name *</label>
                                <input
                                    type="text"
                                    required
                                    placeholder="Budi Santoso"
                                    value={createForm.data.full_name}
                                    onChange={(e) => createForm.setData('full_name', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>WhatsApp No. * (628xxx)</label>
                                <input
                                    type="text"
                                    required
                                    placeholder="6281234567890"
                                    value={createForm.data.phone_whatsapp}
                                    onChange={(e) => createForm.setData('phone_whatsapp', e.target.value)}
                                    onBlur={() =>
                                        createForm.setData(
                                            'phone_whatsapp',
                                            normalizeWhatsappInput(createForm.data.phone_whatsapp),
                                        )
                                    }
                                    className={`${INPUT_CLS} font-mono`}
                                />
                                <p className="mt-1 text-[11px] text-slate-400">
                                    Auto-normalized to 628xxxxxxxxxx for WhatsApp notifications.
                                </p>
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Email (Optional)</label>
                                <input
                                    type="email"
                                    placeholder="customer@example.com"
                                    value={createForm.data.email}
                                    onChange={(e) => createForm.setData('email', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>National ID / Tax ID (Optional)</label>
                                <input
                                    type="text"
                                    placeholder="NIK / NPWP"
                                    value={createForm.data.nik_npwp}
                                    onChange={(e) => createForm.setData('nik_npwp', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                        </div>
                    </section>

                    {/* 2. Address & Map Pin */}
                    <section className="border-t border-slate-100 pt-5 space-y-4">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <h4 className="text-xs font-bold uppercase tracking-wider text-indigo-600">
                                2. Address &amp; Map Pin
                            </h4>
                            <button
                                type="button"
                                onClick={useCurrentLocation}
                                className="rounded-lg border border-indigo-200 bg-indigo-50 px-2.5 py-1 text-xs font-semibold text-indigo-700 hover:bg-indigo-100 transition cursor-pointer"
                            >
                                Use Current Location
                            </button>
                        </div>
                        {geoNote && <p className="text-xs text-indigo-700">{geoNote}</p>}
                        <div className="grid grid-cols-1 sm:grid-cols-3 gap-4">
                            <div className="sm:col-span-3">
                                <label className={LABEL_CLS}>Installation Address *</label>
                                <textarea
                                    required
                                    rows={2}
                                    placeholder="Jl. Merdeka No. 12, RT 02 / RW 05, Kelurahan..."
                                    value={createForm.data.installation_address}
                                    onChange={(e) => createForm.setData('installation_address', e.target.value)}
                                    className={INPUT_CLS}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Latitude</label>
                                <input
                                    type="text"
                                    placeholder="-6.2000000"
                                    value={createForm.data.latitude}
                                    onChange={(e) => createForm.setData('latitude', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>Longitude</label>
                                <input
                                    type="text"
                                    placeholder="106.8166667"
                                    value={createForm.data.longitude}
                                    onChange={(e) => createForm.setData('longitude', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            {showCreate && (
                                <div className="sm:col-span-3">
                                    <LeafletMapPicker
                                        latitude={createForm.data.latitude}
                                        longitude={createForm.data.longitude}
                                        precision={7}
                                        heightClass="h-60"
                                        onChange={(lat, lng) => {
                                            createForm.setData((prev) => ({
                                                ...prev,
                                                latitude: lat,
                                                longitude: lng,
                                            }));
                                            if (lat && lng) {
                                                setGeoNote('Map pin updated.');
                                            }
                                        }}
                                    />
                                </div>
                            )}
                        </div>
                    </section>

                    {/* 3. Service Package, MikroTik & PPPoE IP */}
                    <section className="border-t border-slate-100 pt-5 space-y-4">
                        <h4 className="text-xs font-bold uppercase tracking-wider text-indigo-600">
                            3. Service Package, MikroTik &amp; PPPoE IP
                        </h4>
                        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
                            <div>
                                <label className={LABEL_CLS}>Select Package</label>
                                <select
                                    value={createForm.data.package_id}
                                    onChange={(e) => createForm.setData('package_id', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="">-- Optional Initial Package --</option>
                                    {packages.map((p) => (
                                        <option key={p.id} value={p.id}>
                                            {p.label} {p.extra ? `— ${p.extra}` : ''}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <div>
                                <label className={LABEL_CLS}>MikroTik Router</label>
                                <select
                                    value={createForm.data.mikrotik_router_id}
                                    onChange={(e) => createForm.setData('mikrotik_router_id', e.target.value)}
                                    className={INPUT_CLS}
                                >
                                    <option value="">-- Select MikroTik Router --</option>
                                    {routers.map((r) => (
                                        <option key={r.id} value={r.id}>
                                            {r.label} {r.extra ? `(${r.extra})` : ''}
                                        </option>
                                    ))}
                                </select>
                            </div>
                            <PppoeIpInput
                                label="PPPoE IP (Remote Address)"
                                placeholder="10.10.10.25"
                                value={createForm.data.static_ip_address}
                                onChange={(val) => createForm.setData('static_ip_address', val)}
                                error={createForm.errors.static_ip_address}
                                onStatusChange={setIpStatus}
                                labelClassName={LABEL_CLS}
                                inputClassName={INPUT_CLS}
                            />
                            <div>
                                <label className={LABEL_CLS}>PPPoE Username (Blank = follow Portal)</label>
                                <input
                                    type="text"
                                    placeholder="Auto if left blank"
                                    value={createForm.data.service_username}
                                    onChange={(e) => createForm.setData('service_username', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div>
                                <label className={LABEL_CLS}>PPPoE Password (Blank = 12345678)</label>
                                <input
                                    type="text"
                                    placeholder="12345678"
                                    value={createForm.data.service_password}
                                    onChange={(e) => createForm.setData('service_password', e.target.value)}
                                    className={`${INPUT_CLS} font-mono`}
                                />
                            </div>
                            <div className="grid grid-cols-2 gap-2">
                                <div>
                                    <label className={LABEL_CLS}>Isolation Day (1-31)</label>
                                    <input
                                        type="number"
                                        min={1}
                                        max={31}
                                        placeholder="Grace"
                                        value={createForm.data.isolir_day}
                                        onChange={(e) => createForm.setData('isolir_day', e.target.value)}
                                        className={INPUT_CLS}
                                    />
                                </div>
                                <div>
                                    <label className={LABEL_CLS}>Isolation Profile</label>
                                    <input
                                        type="text"
                                        placeholder="Router default"
                                        value={createForm.data.isolir_profile_name}
                                        onChange={(e) => createForm.setData('isolir_profile_name', e.target.value)}
                                        className={`${INPUT_CLS} font-mono`}
                                    />
                                </div>
                            </div>
                        </div>
                    </section>

                    {/* 4. Initial Installation Payment & 5. Customer Portal Account */}
                    <section className="grid grid-cols-1 lg:grid-cols-2 gap-6 border-t border-slate-100 pt-5">
                        <div className="space-y-3">
                            <h4 className="text-xs font-bold uppercase tracking-wider text-indigo-600">
                                4. Initial Installation Payment *
                            </h4>
                            <div className="grid grid-cols-2 gap-3">
                                <label
                                    className={`cursor-pointer rounded-xl border p-3.5 transition ${
                                        createForm.data.payment_method === 'online'
                                            ? 'border-indigo-600 bg-indigo-50/50 ring-1 ring-indigo-600'
                                            : 'border-slate-200 hover:bg-slate-50'
                                    }`}
                                >
                                    <input
                                        type="radio"
                                        name="payment_method"
                                        value="online"
                                        checked={createForm.data.payment_method === 'online'}
                                        onChange={() => createForm.setData('payment_method', 'online')}
                                        className="sr-only"
                                    />
                                    <span className="block text-xs font-bold text-slate-900">Online (QRIS)</span>
                                    <span className="mt-1 block text-[11px] text-slate-500">
                                        Issues unpaid invoice &amp; activates automatically upon QRIS payment.
                                    </span>
                                </label>
                                <label
                                    className={`cursor-pointer rounded-xl border p-3.5 transition ${
                                        createForm.data.payment_method === 'cash'
                                            ? 'border-emerald-600 bg-emerald-50/50 ring-1 ring-emerald-600'
                                            : 'border-slate-200 hover:bg-slate-50'
                                    }`}
                                >
                                    <input
                                        type="radio"
                                        name="payment_method"
                                        value="cash"
                                        checked={createForm.data.payment_method === 'cash'}
                                        onChange={() => createForm.setData('payment_method', 'cash')}
                                        className="sr-only"
                                    />
                                    <span className="block text-xs font-bold text-slate-900">
                                        Cash (Instant Active)
                                    </span>
                                    <span className="mt-1 block text-[11px] text-slate-500">
                                        Marks invoice paid immediately &amp; provisions active PPPoE access.
                                    </span>
                                </label>
                            </div>
                        </div>

                        <div className="space-y-3">
                            <h4 className="text-xs font-bold uppercase tracking-wider text-indigo-600">
                                5. Customer Portal Account
                            </h4>
                            <div className="grid grid-cols-2 gap-3">
                                <div>
                                    <label className={LABEL_CLS}>Portal Username</label>
                                    <input
                                        type="text"
                                        placeholder="Default: ID without 'IQ'"
                                        value={createForm.data.portal_username}
                                        onChange={(e) => createForm.setData('portal_username', e.target.value)}
                                        className={`${INPUT_CLS} font-mono`}
                                    />
                                </div>
                                <div>
                                    <label className={LABEL_CLS}>Portal Password</label>
                                    <input
                                        type="text"
                                        placeholder="Default: 12345678"
                                        value={createForm.data.portal_password}
                                        onChange={(e) => createForm.setData('portal_password', e.target.value)}
                                        className={`${INPUT_CLS} font-mono`}
                                    />
                                </div>
                            </div>
                        </div>
                    </section>

                    <div className="flex justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setShowCreate(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2.5 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={
                                createForm.processing ||
                                ipStatus === 'taken' ||
                                ipStatus === 'invalid' ||
                                ipStatus === 'checking'
                            }
                            className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 disabled:cursor-not-allowed px-6 py-2.5 text-sm font-semibold text-white shadow-sm cursor-pointer"
                        >
                            {createForm.processing ? 'Saving...' : 'Save Customer'}
                        </button>
                    </div>
                </form>
            </Modal>

            {/* Bulk Active Period Modal — matching iqbill-php */}
            <Modal
                open={showBulk}
                onClose={() => setShowBulk(false)}
                title="Bulk Active Period Adjustment"
                subtitle="Shift next billing / active-until dates for active subscriptions with full audit logging."
                maxWidth="lg"
            >
                <form onSubmit={handleBulk} className="space-y-4">
                    <div>
                        <label className="block text-xs font-semibold text-slate-700 mb-2">
                            Target Customers (Active Status Only)
                        </label>
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                            <label
                                className={`cursor-pointer rounded-xl border p-3 transition ${
                                    bulkForm.data.target_scope === 'all_active'
                                        ? 'border-indigo-500 bg-indigo-50/70 ring-1 ring-indigo-500'
                                        : 'border-slate-200 hover:bg-slate-50'
                                }`}
                            >
                                <input
                                    type="radio"
                                    name="target_scope"
                                    value="all_active"
                                    checked={bulkForm.data.target_scope === 'all_active'}
                                    onChange={() => bulkForm.setData('target_scope', 'all_active')}
                                    className="sr-only"
                                />
                                <span className="block text-xs font-bold text-slate-900">All Active Customers</span>
                                <span className="mt-0.5 block text-[11px] text-slate-500">
                                    Every active subscription in the system
                                </span>
                            </label>
                            <label
                                className={`cursor-pointer rounded-xl border p-3 transition ${
                                    bulkForm.data.target_scope === 'selected'
                                        ? 'border-indigo-500 bg-indigo-50/70 ring-1 ring-indigo-500'
                                        : 'border-slate-200 hover:bg-slate-50'
                                }`}
                            >
                                <input
                                    type="radio"
                                    name="target_scope"
                                    value="selected"
                                    checked={bulkForm.data.target_scope === 'selected'}
                                    onChange={() => bulkForm.setData('target_scope', 'selected')}
                                    className="sr-only"
                                />
                                <span className="block text-xs font-bold text-slate-900">
                                    Selected Customers ({selectedStats.active} Active)
                                </span>
                                <span className="mt-0.5 block text-[11px] text-slate-500">
                                    {selectedStats.total} checked on current page
                                </span>
                            </label>
                        </div>

                        {bulkForm.data.target_scope === 'selected' && selectedStats.total === 0 && (
                            <div className="mt-2.5 rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-800">
                                No customers are currently checked. Check at least one active customer in the table
                                first, or switch to &ldquo;All Active Customers&rdquo;.
                            </div>
                        )}
                        {bulkForm.data.target_scope === 'selected' && selectedStats.nonActive > 0 && (
                            <div className="mt-2.5 rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-800">
                                {selectedStats.nonActive} non-active selected customer(s) will be skipped automatically.
                            </div>
                        )}
                    </div>

                    <div>
                        <label className="block text-xs font-semibold text-slate-700 mb-2">Adjustment Direction</label>
                        <div className="grid grid-cols-2 gap-2.5">
                            <button
                                type="button"
                                onClick={() => setBulkDirection('extend')}
                                className={`rounded-xl border px-3 py-2.5 text-xs font-bold transition cursor-pointer ${
                                    bulkDirection === 'extend'
                                        ? 'border-emerald-500 bg-emerald-50 text-emerald-800 ring-1 ring-emerald-500'
                                        : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
                                }`}
                            >
                                + Extend (Add Days)
                            </button>
                            <button
                                type="button"
                                onClick={() => setBulkDirection('reduce')}
                                className={`rounded-xl border px-3 py-2.5 text-xs font-bold transition cursor-pointer ${
                                    bulkDirection === 'reduce'
                                        ? 'border-rose-500 bg-rose-50 text-rose-800 ring-1 ring-rose-500'
                                        : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
                                }`}
                            >
                                &minus; Reduce (Subtract Days)
                            </button>
                        </div>
                    </div>

                    <div>
                        <label className="block text-xs font-semibold text-slate-700">Number of Days</label>
                        <div className="mt-1.5 flex flex-wrap items-center gap-2">
                            <input
                                type="number"
                                min={1}
                                max={365}
                                required
                                value={bulkDays}
                                onChange={(e) => setBulkDays(Math.max(1, Math.min(365, Number(e.target.value) || 1)))}
                                className="w-28 rounded-xl border border-slate-300 bg-white px-3 py-2 text-sm font-mono font-bold text-slate-900"
                            />
                            <span className="text-xs text-slate-500">day(s)</span>
                            <span className="text-[11px] text-slate-400 ml-1">Quick preset:</span>
                            {[1, 3, 7, 14, 30].map((d) => (
                                <button
                                    key={d}
                                    type="button"
                                    onClick={() => setBulkDays(d)}
                                    className={`rounded-lg border px-2.5 py-1 text-xs font-mono font-semibold cursor-pointer transition ${
                                        bulkDays === d
                                            ? 'border-indigo-500 bg-indigo-50 text-indigo-700'
                                            : 'border-slate-200 bg-slate-50 text-slate-600 hover:bg-slate-100'
                                    }`}
                                >
                                    {d}d
                                </button>
                            ))}
                        </div>
                    </div>

                    <div
                        className={`rounded-xl border p-3.5 text-xs ${
                            bulkDirection === 'extend'
                                ? 'border-emerald-200 bg-emerald-50 text-emerald-900'
                                : 'border-rose-200 bg-rose-50 text-rose-900'
                        }`}
                    >
                        <p className="font-semibold">
                            Preview: {bulkDirection === 'extend' ? `+${bulkDays}` : `−${bulkDays}`} day(s) relative
                            shift
                        </p>
                        <p className="mt-0.5 opacity-90">
                            Active-until dates will be {bulkDirection === 'extend' ? 'extended' : 'reduced'} by{' '}
                            <strong>{bulkDays} day(s)</strong> for{' '}
                            {bulkForm.data.target_scope === 'selected'
                                ? `${selectedStats.active} active selected customer(s)`
                                : 'all active customers'}
                            , and recorded in the Audit Log.
                        </p>
                    </div>

                    <div>
                        <label className="block text-xs font-semibold text-slate-700">
                            Reason / Note (optional, recorded in audit log)
                        </label>
                        <input
                            type="text"
                            placeholder="e.g. Network outage compensation (+7 days)"
                            value={bulkForm.data.reason}
                            onChange={(e) => bulkForm.setData('reason', e.target.value)}
                            className={INPUT_CLS}
                        />
                    </div>

                    <div className="flex items-center justify-end gap-2 border-t border-slate-100 pt-4">
                        <button
                            type="button"
                            onClick={() => setShowBulk(false)}
                            className="rounded-xl border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-700 hover:bg-slate-50 cursor-pointer"
                        >
                            Cancel
                        </button>
                        <button
                            type="submit"
                            disabled={bulkSubmitDisabled}
                            className={`rounded-xl px-5 py-2 text-sm font-semibold text-white shadow-sm disabled:opacity-50 cursor-pointer ${
                                bulkDirection === 'extend'
                                    ? 'bg-emerald-600 hover:bg-emerald-700'
                                    : 'bg-rose-600 hover:bg-rose-700'
                            }`}
                        >
                            {bulkForm.processing
                                ? 'Applying...'
                                : `Apply ${bulkDirection === 'extend' ? '+' : '−'}${bulkDays} Day(s)`}
                        </button>
                    </div>
                </form>
            </Modal>
        </AppLayout>
    );
}
