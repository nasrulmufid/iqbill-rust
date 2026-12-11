import { Link } from '@inertiajs/react';

export type PaginationMeta = {
    total: number;
    per_page: number;
    current_page: number;
    last_page: number;
};

type Props = {
    meta: PaginationMeta;
    baseUrl: string;
    params?: Record<string, string | number | undefined | null>;
};

export default function Pagination({ meta, baseUrl, params = {} }: Props) {
    if (meta.last_page <= 1) {
        return null;
    }

    const buildHref = (page: number) => {
        const qs = new URLSearchParams();
        for (const [k, v] of Object.entries(params)) {
            if (v !== undefined && v !== null && String(v).trim() !== '') {
                qs.set(k, String(v));
            }
        }
        qs.set('page', String(page));
        return `${baseUrl}?${qs.toString()}`;
    };

    const start = (meta.current_page - 1) * meta.per_page + 1;
    const end = Math.min(meta.total, meta.current_page * meta.per_page);

    return (
        <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3 pt-2">
            <p className="text-xs text-slate-500">
                Showing <span className="font-semibold text-slate-700">{start}</span> to{' '}
                <span className="font-semibold text-slate-700">{end}</span> of{' '}
                <span className="font-semibold text-slate-700">{meta.total}</span> results
            </p>
            <div className="flex items-center gap-1.5">
                {meta.current_page > 1 ? (
                    <Link
                        href={buildHref(meta.current_page - 1)}
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-1.5 text-xs font-semibold text-slate-700 shadow-sm"
                    >
                        ← Prev
                    </Link>
                ) : (
                    <span className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-400">
                        ← Prev
                    </span>
                )}
                <span className="rounded-xl bg-indigo-50 border border-indigo-200 px-3 py-1.5 text-xs font-semibold text-indigo-700">
                    {meta.current_page} / {meta.last_page}
                </span>
                {meta.current_page < meta.last_page ? (
                    <Link
                        href={buildHref(meta.current_page + 1)}
                        className="rounded-xl border border-slate-200 bg-white hover:bg-slate-50 px-3 py-1.5 text-xs font-semibold text-slate-700 shadow-sm"
                    >
                        Next →
                    </Link>
                ) : (
                    <span className="rounded-xl border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs font-medium text-slate-400">
                        Next →
                    </span>
                )}
            </div>
        </div>
    );
}
