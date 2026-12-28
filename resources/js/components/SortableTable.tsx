import { useMemo, useState } from 'react';

export type SortDirection = 'asc' | 'desc';

export type SortState<K extends string = string> = {
    key: K | null;
    dir: SortDirection;
};

export type SortableValue = string | number | boolean | null | undefined;

export function nextSortDirection(
    currentKey: string | null | undefined,
    currentDir: string | null | undefined,
    clickedKey: string,
    defaultDir: SortDirection = 'asc',
): SortDirection {
    if (currentKey === clickedKey) {
        return currentDir === 'asc' ? 'desc' : 'asc';
    }
    return defaultDir;
}

export function ipv4ToNumber(ip: string | null | undefined): number {
    if (!ip) return -1;
    const clean = ip.trim().split('/')[0];
    const parts = clean.split('.');
    if (parts.length !== 4) return -1;
    let num = 0;
    for (const part of parts) {
        const octet = Number.parseInt(part, 10);
        if (!Number.isFinite(octet) || octet < 0 || octet > 255) return -1;
        num = num * 256 + octet;
    }
    return num;
}

export function parseMikrotikUptime(uptime: string | null | undefined): number {
    if (!uptime) return -1;
    const text = uptime.trim();
    if (!text || text === '-') return -1;

    let seconds = 0;
    const regex = /(\d+)\s*([wdhms])/gi;
    let matched = false;
    for (const match of text.matchAll(regex)) {
        matched = true;
        const val = Number.parseInt(match[1], 10);
        const unit = match[2].toLowerCase();
        if (unit === 'w') seconds += val * 604800;
        else if (unit === 'd') seconds += val * 86400;
        else if (unit === 'h') seconds += val * 3600;
        else if (unit === 'm') seconds += val * 60;
        else if (unit === 's') seconds += val;
    }
    return matched ? seconds : -1;
}

export function compareSortableValues(a: SortableValue, b: SortableValue, dir: SortDirection): number {
    const aEmpty = a === null || a === undefined || a === '';
    const bEmpty = b === null || b === undefined || b === '';
    if (aEmpty && bEmpty) return 0;
    if (aEmpty) return 1;
    if (bEmpty) return -1;

    let cmp = 0;
    if (typeof a === 'number' && typeof b === 'number') {
        cmp = a - b;
    } else if (typeof a === 'boolean' && typeof b === 'boolean') {
        cmp = Number(a) - Number(b);
    } else {
        cmp = String(a).localeCompare(String(b), 'id', { numeric: true, sensitivity: 'base' });
    }

    return dir === 'desc' ? -cmp : cmp;
}

export function useClientSort<T, K extends string>(
    items: T[],
    accessors: Record<K, (item: T) => SortableValue>,
    initial: SortState<K> = { key: null, dir: 'asc' },
) {
    const [sortKey, setSortKey] = useState<K | null>(initial.key);
    const [sortDir, setSortDir] = useState<SortDirection>(initial.dir);

    const toggleSort = (key: K, defaultDir: SortDirection = 'asc') => {
        const nextDir = nextSortDirection(sortKey, sortDir, key, defaultDir);
        setSortKey(key);
        setSortDir(nextDir);
    };

    const sortedItems = useMemo(() => {
        if (!sortKey) return items;
        const accessor = accessors[sortKey];
        if (!accessor) return items;
        return [...items].sort((a, b) => compareSortableValues(accessor(a), accessor(b), sortDir));
    }, [items, accessors, sortKey, sortDir]);

    return { sortedItems, sortKey, sortDir, toggleSort };
}

type SortableThProps<K extends string = string> = {
    label: string;
    sortKey: K;
    activeKey: string | null | undefined;
    direction: string | null | undefined;
    onSort: (key: K) => void;
    className?: string;
    align?: 'left' | 'right';
};

export function SortableTh<K extends string = string>({
    label,
    sortKey,
    activeKey,
    direction,
    onSort,
    className = 'px-5 py-3.5',
    align = 'left',
}: SortableThProps<K>) {
    const isActive = activeKey === sortKey;
    const isAsc = isActive && direction === 'asc';
    const isDesc = isActive && direction === 'desc';

    return (
        <th scope="col" aria-sort={isAsc ? 'ascending' : isDesc ? 'descending' : 'none'} className={className}>
            <button
                type="button"
                onClick={() => onSort(sortKey)}
                className={`group inline-flex items-center gap-1 font-semibold uppercase tracking-wider transition cursor-pointer select-none ${
                    align === 'right' ? 'ml-auto flex-row-reverse' : ''
                } ${isActive ? 'text-indigo-700' : 'text-slate-500 hover:text-slate-800'}`}
            >
                <span>{label}</span>
                <span className="inline-flex flex-col leading-none" aria-hidden="true">
                    <svg
                        className={`h-2.5 w-2.5 -mb-0.5 ${
                            isAsc ? 'text-indigo-600' : 'text-slate-300 group-hover:text-slate-400'
                        }`}
                        viewBox="0 0 12 8"
                        fill="currentColor"
                    >
                        <path d="M6 1L11 7H1L6 1Z" />
                    </svg>
                    <svg
                        className={`h-2.5 w-2.5 -mt-0.5 ${
                            isDesc ? 'text-indigo-600' : 'text-slate-300 group-hover:text-slate-400'
                        }`}
                        viewBox="0 0 12 8"
                        fill="currentColor"
                    >
                        <path d="M6 7L1 1H11L6 7Z" />
                    </svg>
                </span>
            </button>
        </th>
    );
}
