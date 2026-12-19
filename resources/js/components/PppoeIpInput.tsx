import { useEffect, useRef, useState } from 'react';

export type IpCheckStatus = 'empty' | 'checking' | 'available' | 'taken' | 'invalid';

type StaticIpConflict = {
    subscription_id: number;
    customer_id: number;
    customer_name: string;
    customer_code: string;
    service_username: string;
    router_name: string;
    status: string;
};

type CheckStaticIpResponse = {
    status: 'empty' | 'invalid' | 'taken' | 'available';
    valid: boolean;
    available: boolean;
    ip: string;
    message: string;
    conflict: StaticIpConflict | null;
};

type Props = {
    value: string;
    onChange: (value: string) => void;
    label: string;
    placeholder?: string;
    excludeSubscriptionId?: number | null;
    error?: string;
    onStatusChange?: (status: IpCheckStatus) => void;
    labelClassName?: string;
    inputClassName?: string;
};

const DEFAULT_LABEL_CLS = 'block text-xs font-medium text-slate-600';
const DEFAULT_INPUT_CLS = 'mt-1 w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2 text-sm text-slate-900';

export default function PppoeIpInput({
    value,
    onChange,
    label,
    placeholder = '10.10.10.25',
    excludeSubscriptionId = null,
    error,
    onStatusChange,
    labelClassName = DEFAULT_LABEL_CLS,
    inputClassName = DEFAULT_INPUT_CLS,
}: Props) {
    const [status, setStatus] = useState<IpCheckStatus>('empty');
    const [message, setMessage] = useState('');
    const [conflict, setConflict] = useState<StaticIpConflict | null>(null);
    const onStatusChangeRef = useRef(onStatusChange);

    useEffect(() => {
        onStatusChangeRef.current = onStatusChange;
    }, [onStatusChange]);

    useEffect(() => {
        const trimmed = value.trim();
        if (!trimmed) {
            setStatus('empty');
            setMessage('');
            setConflict(null);
            onStatusChangeRef.current?.('empty');
            return;
        }

        const controller = new AbortController();
        setStatus('checking');
        setMessage('Memeriksa ketersediaan IP...');
        setConflict(null);
        onStatusChangeRef.current?.('checking');

        const timer = window.setTimeout(async () => {
            try {
                const params = new URLSearchParams({ ip: trimmed });
                if (excludeSubscriptionId != null) {
                    params.set('exclude_subscription_id', String(excludeSubscriptionId));
                }

                const response = await fetch(`/admin/subscriptions/check-ip?${params.toString()}`, {
                    headers: {
                        Accept: 'application/json',
                        'X-Requested-With': 'XMLHttpRequest',
                    },
                    signal: controller.signal,
                });

                if (!response.ok) {
                    setStatus('empty');
                    setMessage('');
                    setConflict(null);
                    onStatusChangeRef.current?.('empty');
                    return;
                }

                const payload = (await response.json()) as CheckStaticIpResponse;
                setStatus(payload.status);
                setMessage(payload.message);
                setConflict(payload.conflict);
                onStatusChangeRef.current?.(payload.status);
            } catch (err) {
                if (err instanceof DOMException && err.name === 'AbortError') {
                    return;
                }
                setStatus('empty');
                setMessage('');
                setConflict(null);
                onStatusChangeRef.current?.('empty');
            }
        }, 300);

        return () => {
            window.clearTimeout(timer);
            controller.abort();
        };
    }, [value, excludeSubscriptionId]);

    const hasError = status === 'taken' || status === 'invalid' || Boolean(error && status !== 'available');
    const borderOverride = hasError
        ? 'border-rose-400 focus:border-rose-500 focus:outline-none focus:ring-2 focus:ring-rose-100'
        : status === 'available'
          ? 'border-emerald-400 focus:border-emerald-500 focus:outline-none focus:ring-2 focus:ring-emerald-100'
          : '';

    return (
        <div>
            <label className={labelClassName}>{label}</label>
            <div className="relative">
                <input
                    type="text"
                    placeholder={placeholder}
                    value={value}
                    onChange={(e) => onChange(e.target.value)}
                    aria-invalid={hasError}
                    className={`${inputClassName} font-mono pr-9 ${borderOverride}`}
                />
                {status === 'checking' && (
                    <span
                        title="Checking IP..."
                        className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 mt-0.5 inline-block h-4 w-4 animate-spin rounded-full border-2 border-slate-300 border-t-indigo-600"
                    />
                )}
                {status === 'available' && (
                    <span
                        title="IP tersedia"
                        className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 mt-0.5 text-emerald-600"
                    >
                        <svg className="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                            <path
                                fillRule="evenodd"
                                d="M16.704 5.29a1 1 0 010 1.414l-7.25 7.25a1 1 0 01-1.414 0l-3.25-3.25a1 1 0 111.414-1.414L8.747 11.83l6.543-6.54a1 1 0 011.414 0z"
                                clipRule="evenodd"
                            />
                        </svg>
                    </span>
                )}
                {(status === 'taken' || status === 'invalid') && (
                    <span
                        title={status === 'taken' ? 'IP sudah dipakai' : 'Format IP tidak valid'}
                        className="pointer-events-none absolute right-3 top-1/2 -translate-y-1/2 mt-0.5 text-rose-600"
                    >
                        <svg className="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                            <path
                                fillRule="evenodd"
                                d="M10 18a8 8 0 100-16 8 8 0 000 16zm3.536-10.121a.75.75 0 00-1.06-1.06L10 9.293 7.525 6.818a.75.75 0 10-1.06 1.06L8.94 10.354l-2.475 2.475a.75.75 0 101.06 1.06L10 11.414l2.475 2.475a.75.75 0 001.06-1.06l-2.475-2.475 2.475-2.475z"
                                clipRule="evenodd"
                            />
                        </svg>
                    </span>
                )}
            </div>

            {status === 'checking' && <p className="mt-1 text-[11px] text-slate-500">{message}</p>}
            {status === 'available' && <p className="mt-1 text-[11px] font-medium text-emerald-600">{message}</p>}
            {(status === 'taken' || status === 'invalid') && (
                <p className="mt-1 text-[11px] font-medium text-rose-600">
                    {message}
                    {conflict && (
                        <>
                            {' '}
                            <a
                                href={`/admin/customers/${conflict.customer_id}`}
                                target="_blank"
                                rel="noreferrer"
                                className="underline hover:text-rose-800"
                            >
                                Lihat customer
                            </a>
                        </>
                    )}
                </p>
            )}
            {error && status !== 'taken' && status !== 'invalid' && (
                <p className="mt-1 text-[11px] font-medium text-rose-600">{error}</p>
            )}
        </div>
    );
}
