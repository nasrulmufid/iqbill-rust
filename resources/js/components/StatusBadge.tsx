const STYLES: Record<string, string> = {
    // Emerald — success / healthy / active
    active: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    paid: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    connected: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    logged_in: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    ok: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    healthy: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    synced: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    processed: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    resolved: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    completed: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    sent: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    generated: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    success: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    live: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',

    // Amber — pending / warning / unpaid
    unpaid: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    pending: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    pending_installation: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    queued: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    processing: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    waiting_customer: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    in_progress: 'bg-indigo-50 text-indigo-700 ring-indigo-600/20',
    completed_with_errors: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    stale: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    sandbox: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    late_settled: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    medium: 'bg-amber-50 text-amber-700 ring-amber-600/20',

    // Rose — danger / overdue / isolated / failed / suspended
    isolated: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    overdue: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    failed: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    rejected_invalid_auth: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    suspended: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    terminated: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    disconnected: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    logged_out: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    degraded: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    high: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    urgent: 'bg-rose-100 text-rose-800 ring-rose-600/30',

    // Sky — info / open
    open: 'bg-sky-50 text-sky-700 ring-sky-600/20',

    // Slate — neutral / closed / expired / cancelled
    expired: 'bg-slate-100 text-slate-600 ring-slate-500/20',
    cancelled: 'bg-slate-100 text-slate-600 ring-slate-500/20',
    closed: 'bg-slate-100 text-slate-600 ring-slate-500/20',
    duplicate_ignored: 'bg-slate-100 text-slate-600 ring-slate-500/20',
    low: 'bg-slate-100 text-slate-600 ring-slate-500/20',
    never: 'bg-slate-100 text-slate-600 ring-slate-500/20',
};

export default function StatusBadge({ status, label }: { status: string; label?: string }) {
    const key = status.toLowerCase();
    const cls = STYLES[key] ?? 'bg-slate-100 text-slate-700 ring-slate-500/20';
    return (
        <span
            className={`inline-flex items-center rounded-full px-2.5 py-0.5 text-[11px] font-semibold uppercase tracking-wide ring-1 ring-inset ${cls}`}
        >
            {label ?? key.replaceAll('_', ' ')}
        </span>
    );
}
