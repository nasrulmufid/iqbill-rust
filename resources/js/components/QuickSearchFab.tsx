import { Link, router } from '@inertiajs/react';
import { type FormEvent, useCallback, useEffect, useRef, useState } from 'react';

type QuickSearchItem = {
    id: number;
    customer_code: string;
    full_name: string;
    phone_whatsapp: string;
    status: string | null;
    package_name: string | null;
    router_name: string | null;
    static_ip: string | null;
    pppoe_usernames: string[];
    url: string;
    invoice_url: string;
};

type QuickSearchResponse = {
    query: string;
    is_recent: boolean;
    can_view_detail: boolean;
    results: QuickSearchItem[];
};

function statusBadgeClass(status: string | null): string {
    switch (status) {
        case 'active':
            return 'bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200';
        case 'isolated':
        case 'suspended':
        case 'terminated':
            return 'bg-rose-50 text-rose-700 ring-1 ring-rose-200';
        case 'pending_installation':
            return 'bg-sky-50 text-sky-700 ring-1 ring-sky-200';
        default:
            return 'bg-slate-100 text-slate-600 ring-1 ring-slate-200';
    }
}

function statusLabel(status: string | null): string {
    if (!status || status === 'no_subscription') return 'NO SUBSCRIPTION';
    return status.replace(/_/g, ' ');
}

export default function QuickSearchFab() {
    const [open, setOpen] = useState(false);
    const [query, setQuery] = useState('');
    const [loading, setLoading] = useState(false);
    const [errorMsg, setErrorMsg] = useState('');
    const [canViewDetail, setCanViewDetail] = useState(true);
    const [results, setResults] = useState<QuickSearchItem[]>([]);
    const [selectedIdx, setSelectedIdx] = useState(0);
    const inputRef = useRef<HTMLInputElement>(null);
    const abortRef = useRef<AbortController | null>(null);

    const fetchResults = useCallback((term: string) => {
        abortRef.current?.abort();
        const controller = new AbortController();
        abortRef.current = controller;

        setLoading(true);
        setErrorMsg('');
        void fetch(`/admin/customers/quick-search?q=${encodeURIComponent(term.trim())}`, {
            headers: {
                Accept: 'application/json',
                'X-Requested-With': 'XMLHttpRequest',
            },
            signal: controller.signal,
        })
            .then(async (res) => {
                if (!res.ok) throw new Error(`HTTP ${res.status}`);
                return (await res.json()) as QuickSearchResponse;
            })
            .then((data) => {
                setResults(Array.isArray(data.results) ? data.results : []);
                if (typeof data.can_view_detail === 'boolean') {
                    setCanViewDetail(data.can_view_detail);
                }
                setSelectedIdx(0);
            })
            .catch((err: unknown) => {
                if (err instanceof DOMException && err.name === 'AbortError') return;
                setErrorMsg('Failed to load customer search results.');
                setResults([]);
            })
            .finally(() => setLoading(false));
    }, []);

    const closeModal = useCallback(() => {
        setOpen(false);
        abortRef.current?.abort();
        abortRef.current = null;
    }, []);

    useEffect(() => {
        if (open) {
            document.body.classList.add('overflow-hidden');
        } else {
            document.body.classList.remove('overflow-hidden');
        }
        return () => document.body.classList.remove('overflow-hidden');
    }, [open]);

    useEffect(() => {
        const onKeyDown = (e: KeyboardEvent) => {
            if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
                e.preventDefault();
                setOpen((prev) => !prev);
            } else if (e.key === 'Escape' && open) {
                closeModal();
            }
        };
        window.addEventListener('keydown', onKeyDown);
        return () => window.removeEventListener('keydown', onKeyDown);
    }, [open, closeModal]);

    useEffect(() => {
        if (!open) return;
        const focusTimer = setTimeout(() => {
            inputRef.current?.focus();
            inputRef.current?.select();
        }, 40);
        return () => clearTimeout(focusTimer);
    }, [open]);

    useEffect(() => {
        if (!open) return;
        const debounce = setTimeout(() => fetchResults(query), query ? 220 : 0);
        return () => clearTimeout(debounce);
    }, [open, query, fetchResults]);

    const goTo = (url: string) => {
        if (!url) return;
        closeModal();
        router.visit(url);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        const target = results[selectedIdx] ?? results[0];
        if (target?.url) {
            goTo(target.url);
        }
    };

    const handleKeyNav = (e: React.KeyboardEvent) => {
        if (e.key === 'ArrowDown') {
            e.preventDefault();
            if (results.length > 0) {
                setSelectedIdx((i) => (i + 1) % results.length);
            }
        } else if (e.key === 'ArrowUp') {
            e.preventDefault();
            if (results.length > 0) {
                setSelectedIdx((i) => (i - 1 + results.length) % results.length);
            }
        } else if (e.key === 'Escape') {
            e.preventDefault();
            closeModal();
        }
    };

    const clearQuery = () => {
        setQuery('');
        setSelectedIdx(0);
        setTimeout(() => inputRef.current?.focus(), 0);
    };

    const allHref = canViewDetail ? '/admin/customers' : '/admin/invoices';
    const allLabel = canViewDetail ? 'View All Customers' : 'Open Invoices List';

    return (
        <div className="relative no-print">
            {/* Floating Action Button (FAB) */}
            <button
                type="button"
                onClick={() => setOpen(true)}
                aria-label="Search Customer (ID or Name)"
                title="Search Customer (Ctrl+K)"
                style={{
                    bottom: 'max(1.25rem, env(safe-area-inset-bottom))',
                    right: 'max(1.25rem, env(safe-area-inset-right))',
                }}
                className="group fixed z-30 inline-flex h-14 w-14 items-center justify-center rounded-full bg-indigo-600 text-white shadow-xl shadow-indigo-600/30 ring-4 ring-white/90 hover:bg-indigo-700 hover:scale-105 active:scale-95 transition focus:outline-none focus:ring-indigo-300 cursor-pointer"
            >
                <svg className="h-6 w-6" fill="none" viewBox="0 0 24 24" stroke="currentColor" strokeWidth={2.2}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M21 21l-4.35-4.35m1.85-5.15a7 7 0 11-14 0 7 7 0 0114 0z"
                    />
                </svg>
                <span className="hidden sm:block pointer-events-none absolute right-16 whitespace-nowrap rounded-lg bg-slate-900 px-2.5 py-1.5 text-xs font-medium text-white opacity-0 shadow-lg transition group-hover:opacity-100">
                    Search Customer{' '}
                    <span className="ml-1 rounded bg-slate-700 px-1.5 py-0.5 font-mono text-[10px] text-slate-200">
                        Ctrl+K
                    </span>
                </span>
            </button>

            {/* Global Customer Search Modal */}
            {open && (
                <div
                    role="dialog"
                    aria-modal="true"
                    aria-label="Quick Customer Search"
                    onClick={(e) => {
                        if (e.target === e.currentTarget) closeModal();
                    }}
                    className="fixed inset-0 z-50 flex items-start justify-center bg-slate-900/65 backdrop-blur-sm p-2.5 pt-3 sm:p-4 sm:pt-16"
                >
                    <div className="w-full max-w-xl rounded-2xl bg-white shadow-2xl border border-slate-200 overflow-hidden flex flex-col max-h-[85dvh] sm:max-h-[78vh]">
                        {/* Search Input Header */}
                        <form
                            onSubmit={handleSubmit}
                            className="shrink-0 flex items-center gap-2 border-b border-slate-200 px-3 sm:px-4 py-2.5 bg-white"
                        >
                            <div className="flex h-9 w-9 shrink-0 items-center justify-center text-indigo-600">
                                {loading ? (
                                    <svg className="h-5 w-5 animate-spin" fill="none" viewBox="0 0 24 24">
                                        <circle
                                            className="opacity-25"
                                            cx="12"
                                            cy="12"
                                            r="10"
                                            stroke="currentColor"
                                            strokeWidth="4"
                                        />
                                        <path
                                            className="opacity-75"
                                            fill="currentColor"
                                            d="M4 12a8 8 0 018-8v4a4 4 0 00-4 4H4z"
                                        />
                                    </svg>
                                ) : (
                                    <svg
                                        className="h-5 w-5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        stroke="currentColor"
                                        strokeWidth={2.2}
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M21 21l-4.35-4.35m1.85-5.15a7 7 0 11-14 0 7 7 0 0114 0z"
                                        />
                                    </svg>
                                )}
                            </div>

                            <input
                                ref={inputRef}
                                type="search"
                                value={query}
                                onChange={(e) => setQuery(e.target.value)}
                                onKeyDown={handleKeyNav}
                                placeholder="Type Customer ID (IQ-...), name, WhatsApp, or PPPoE..."
                                autoComplete="off"
                                autoCorrect="off"
                                spellCheck={false}
                                enterKeyHint="search"
                                className="min-w-0 flex-1 border-0 bg-transparent px-1 py-2 text-base sm:text-sm text-slate-900 placeholder:text-slate-400 shadow-none focus:border-transparent focus:outline-none focus:ring-0 focus:shadow-none [&::-webkit-search-cancel-button]:hidden"
                            />

                            {query.length > 0 && (
                                <button
                                    type="button"
                                    onClick={clearQuery}
                                    aria-label="Clear search query"
                                    className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-lg text-slate-400 hover:bg-slate-100 hover:text-slate-700 cursor-pointer"
                                >
                                    <svg
                                        className="h-4 w-4"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        stroke="currentColor"
                                        strokeWidth={2.2}
                                    >
                                        <path strokeLinecap="round" strokeLinejoin="round" d="M6 18L18 6M6 6l12 12" />
                                    </svg>
                                </button>
                            )}

                            <button
                                type="button"
                                onClick={closeModal}
                                aria-label="Close search"
                                className="inline-flex h-10 px-3 shrink-0 items-center justify-center rounded-xl bg-slate-100 text-xs font-semibold text-slate-600 hover:bg-slate-200 sm:bg-transparent sm:px-2 sm:hover:bg-slate-100 cursor-pointer"
                            >
                                <span className="sm:hidden">Close</span>
                                <span className="hidden sm:inline font-mono text-[11px] rounded border border-slate-300 bg-slate-50 px-1.5 py-0.5 text-slate-500">
                                    ESC
                                </span>
                            </button>
                        </form>

                        {/* Status / Context Bar */}
                        <div className="shrink-0 flex items-center justify-between bg-slate-50 px-4 py-2 border-b border-slate-100 text-[11px] font-semibold uppercase tracking-wider text-slate-500">
                            <span>
                                {query.trim() === '' ? 'Recent Customers' : `Autocomplete Results (${results.length})`}
                            </span>
                            <span className="hidden sm:inline normal-case font-medium text-slate-400">
                                &uarr;&darr; navigate &middot; Enter open
                            </span>
                        </div>

                        {/* Autocomplete Results List */}
                        <div className="flex-1 overflow-y-auto overscroll-contain divide-y divide-slate-100">
                            {errorMsg && (
                                <div className="p-6 text-center space-y-3">
                                    <div className="text-sm font-medium text-rose-700">{errorMsg}</div>
                                    <button
                                        type="button"
                                        onClick={() => fetchResults(query)}
                                        className="rounded-xl bg-slate-900 px-4 py-2 text-xs font-semibold text-white hover:bg-slate-800 cursor-pointer"
                                    >
                                        Retry
                                    </button>
                                </div>
                            )}

                            {!loading && !errorMsg && results.length === 0 && (
                                <div className="px-6 py-10 text-center space-y-2">
                                    <div className="mx-auto flex h-11 w-11 items-center justify-center rounded-2xl bg-slate-100 text-slate-400">
                                        <svg
                                            className="h-5 w-5"
                                            fill="none"
                                            viewBox="0 0 24 24"
                                            stroke="currentColor"
                                            strokeWidth={2}
                                        >
                                            <path
                                                strokeLinecap="round"
                                                strokeLinejoin="round"
                                                d="M21 21l-4.35-4.35m1.85-5.15a7 7 0 11-14 0 7 7 0 0114 0z"
                                            />
                                        </svg>
                                    </div>
                                    <p className="text-sm font-semibold text-slate-800">No customers found</p>
                                    <p className="text-xs text-slate-500">
                                        No matching results for &ldquo;
                                        <span className="font-semibold text-slate-700">{query}</span>&rdquo;. Try
                                        another Customer ID, name, or WhatsApp number.
                                    </p>
                                </div>
                            )}

                            {results.map((item, idx) => (
                                <div
                                    key={item.id}
                                    onClick={() => goTo(item.url)}
                                    onMouseEnter={() => setSelectedIdx(idx)}
                                    className={`cursor-pointer px-4 py-3.5 sm:py-3 transition flex items-start sm:items-center justify-between gap-3 ${
                                        idx === selectedIdx ? 'bg-indigo-50/80' : 'hover:bg-slate-50'
                                    }`}
                                >
                                    <div className="min-w-0 flex-1 space-y-1">
                                        <div className="flex flex-wrap items-center gap-2">
                                            <span className="inline-flex items-center rounded-md bg-indigo-50 px-2 py-0.5 font-mono text-[11px] font-bold text-indigo-700 ring-1 ring-indigo-200">
                                                {item.customer_code}
                                            </span>
                                            <span className="truncate text-sm font-semibold text-slate-900">
                                                {item.full_name}
                                            </span>
                                            <span
                                                className={`inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide ${statusBadgeClass(item.status)}`}
                                            >
                                                {statusLabel(item.status)}
                                            </span>
                                        </div>

                                        <div className="flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-slate-500">
                                            <span className="font-mono">{item.phone_whatsapp}</span>
                                            {item.package_name && (
                                                <span>
                                                    &bull;{' '}
                                                    <span className="font-medium text-slate-700">
                                                        {item.package_name}
                                                    </span>
                                                </span>
                                            )}
                                            {item.pppoe_usernames.length > 0 && (
                                                <span className="font-mono text-[11px]">
                                                    PPPoE: <span>{item.pppoe_usernames.join(', ')}</span>
                                                </span>
                                            )}
                                            {item.static_ip && (
                                                <span className="font-mono text-[11px] text-indigo-600">
                                                    {item.static_ip}
                                                </span>
                                            )}
                                        </div>
                                    </div>

                                    <div className="flex items-center gap-2 shrink-0 pt-0.5 sm:pt-0">
                                        {item.invoice_url && (
                                            <Link
                                                href={item.invoice_url}
                                                onClick={(e) => {
                                                    e.stopPropagation();
                                                    closeModal();
                                                }}
                                                className="rounded-lg bg-amber-50 px-2.5 py-1.5 text-[11px] font-semibold text-amber-800 ring-1 ring-amber-200 hover:bg-amber-100"
                                            >
                                                Invoice
                                            </Link>
                                        )}
                                        <span className="inline-flex h-8 w-8 items-center justify-center rounded-lg text-slate-400">
                                            <svg
                                                className="h-4 w-4"
                                                fill="none"
                                                viewBox="0 0 24 24"
                                                stroke="currentColor"
                                                strokeWidth={2}
                                            >
                                                <path strokeLinecap="round" strokeLinejoin="round" d="M9 5l7 7-7 7" />
                                            </svg>
                                        </span>
                                    </div>
                                </div>
                            ))}
                        </div>

                        {/* Footer */}
                        <div className="shrink-0 bg-slate-50 px-4 py-2.5 border-t border-slate-100 flex items-center justify-between gap-3 text-xs">
                            <Link
                                href={allHref}
                                onClick={closeModal}
                                className="font-semibold text-indigo-600 hover:text-indigo-700 hover:underline"
                            >
                                {allLabel} &rarr;
                            </Link>
                            <button
                                type="button"
                                onClick={closeModal}
                                className="sm:hidden rounded-lg border border-slate-300 bg-white px-3 py-1.5 font-semibold text-slate-700"
                            >
                                Close
                            </button>
                        </div>
                    </div>
                </div>
            )}
        </div>
    );
}
