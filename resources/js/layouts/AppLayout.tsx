import { Head, Link, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import QuickSearchFab from '../components/QuickSearchFab';
import type { SharedProps, UserRole } from '../types';

type NavItem = {
    label: string;
    href: string;
    icon: string;
    roles?: UserRole[];
};

type NavSection = {
    title: string;
    roles?: UserRole[];
    excludeRoles?: UserRole[];
    items: NavItem[];
};

const ADMIN_SECTIONS: NavSection[] = [
    {
        title: 'Main',
        items: [
            { label: 'Dashboard', href: '/admin/dashboard', icon: 'home' },
            { label: 'System Health', href: '/admin/monitoring', icon: 'pulse' },
        ],
    },
    {
        title: 'Billing',
        items: [
            { label: 'Invoices', href: '/admin/invoices', icon: 'document' },
            { label: 'Finance', href: '/admin/finance', icon: 'currency', roles: ['super_admin', 'finance'] },
        ],
    },
    {
        title: 'Operations',
        roles: ['super_admin', 'noc'],
        items: [
            { label: 'Customers', href: '/admin/customers', icon: 'users' },
            { label: 'Subscriptions', href: '/admin/subscriptions', icon: 'wifi' },
            { label: 'Packages', href: '/admin/packages', icon: 'cube' },
            { label: 'Tickets', href: '/admin/tickets', icon: 'ticket' },
        ],
    },
    {
        title: 'Support',
        roles: ['finance'],
        items: [{ label: 'Tickets', href: '/admin/tickets', icon: 'ticket' }],
    },
    {
        title: 'Network',
        roles: ['super_admin', 'noc'],
        items: [
            { label: 'Routers', href: '/admin/routers', icon: 'server' },
            { label: 'PPPoE', href: '/admin/mikrotik/pppoe', icon: 'bolt' },
            { label: 'Data Usage', href: '/admin/mikrotik/usage', icon: 'chart' },
            { label: 'Backups', href: '/admin/mikrotik/backups', icon: 'archive' },
        ],
    },
    {
        title: 'System',
        items: [
            { label: 'Webhooks', href: '/admin/webhooks', icon: 'webhook' },
            { label: 'WA Broadcast', href: '/admin/whatsapp/broadcast', icon: 'megaphone' },
            { label: 'Go-WhatsApp', href: '/admin/whatsapp/device', icon: 'chat', roles: ['super_admin'] },
            { label: 'WA Templates', href: '/admin/whatsapp/templates', icon: 'template', roles: ['super_admin'] },
            { label: 'Settings', href: '/admin/settings/payment', icon: 'cog', roles: ['super_admin'] },
            { label: 'Users', href: '/admin/users', icon: 'shield', roles: ['super_admin'] },
            { label: 'Backup & Restore', href: '/admin/system-backups', icon: 'database', roles: ['super_admin'] },
            { label: 'Database (phpMyAdmin)', href: '/admin/database', icon: 'server', roles: ['super_admin'] },
        ],
    },
];

const PORTAL_SECTIONS: NavSection[] = [
    {
        title: 'Client Portal',
        items: [
            { label: 'Dashboard', href: '/portal/dashboard', icon: 'home' },
            { label: 'Invoices', href: '/portal/invoices', icon: 'document' },
            { label: 'Support Tickets', href: '/portal/tickets', icon: 'ticket' },
            { label: 'My Account', href: '/portal/account', icon: 'user' },
        ],
    },
];

function NavIcon({ name }: { name: string }) {
    const props = {
        className: 'h-4 w-4 shrink-0',
        fill: 'none',
        viewBox: '0 0 24 24',
        strokeWidth: 1.75,
        stroke: 'currentColor',
    };
    switch (name) {
        case 'home':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="m2.25 12 8.954-8.955c.44-.439 1.152-.439 1.591 0L21.75 12M4.5 9.75v10.125c0 .621.504 1.125 1.125 1.125H9.75v-4.875c0-.621.504-1.125 1.125-1.125h2.25c.621 0 1.125.504 1.125 1.125V21h4.125c.621 0 1.125-.504 1.125-1.125V9.75"
                    />
                </svg>
            );
        case 'pulse':
            return (
                <svg {...props}>
                    <path strokeLinecap="round" strokeLinejoin="round" d="M3 12h4l2.5-7 4 14 2.5-7H21" />
                </svg>
            );
        case 'document':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M19.5 14.25v-2.625a3.375 3.375 0 0 0-3.375-3.375h-1.5A1.125 1.125 0 0 1 13.5 7.125v-1.5a3.375 3.375 0 0 0-3.375-3.375H8.25m0 12.75h7.5m-7.5 3H12M10.5 2.25H5.625c-.621 0-1.125.504-1.125 1.125v17.25c0 .621.504 1.125 1.125 1.125h12.75c.621 0 1.125-.504 1.125-1.125V11.25a9 9 0 0 0-9-9Z"
                    />
                </svg>
            );
        case 'currency':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M2.25 18.75a60.07 60.07 0 0 1 15.797 2.101c.727.198 1.453-.342 1.453-1.096V18.75M3.75 4.5v.75A.75.75 0 0 1 3 6h-.75m0 0v-.375c0-.621.504-1.125 1.125-1.125H20.25M2.25 6v9m18-10.5v.75c0 .414.336.75.75.75h.75m-1.5-1.5h.375c.621 0 1.125.504 1.125 1.125v9.75c0 .621-.504 1.125-1.125 1.125h-.375m1.5-1.5H21a.75.75 0 0 0-.75.75v.75m0 0H3.75m0 0h-.375a1.125 1.125 0 0 1-1.125-1.125V15m1.5 1.5v-.75A.75.75 0 0 0 3 15h-.75M15 10.5a3 3 0 1 1-6 0 3 3 0 0 1 6 0Zm3 0h.008v.008H18V10.5Zm-12 0h.008v.008H6V10.5Z"
                    />
                </svg>
            );
        case 'users':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M15 19.128a9.38 9.38 0 0 0 2.625.372 9.337 9.337 0 0 0 4.121-.952 4.125 4.125 0 0 0-7.533-2.493M15 19.128v-.003c0-1.113-.285-2.16-.786-3.07M15 19.128v.106A12.318 12.318 0 0 1 8.624 21c-2.331 0-4.512-.645-6.374-1.766l-.001-.109a6.375 6.375 0 0 1 11.964-3.07M12 6.375a3.375 3.375 0 1 1-6.75 0 3.375 3.375 0 0 1 6.75 0Zm8.25 2.25a2.625 2.625 0 1 1-5.25 0 2.625 2.625 0 0 1 5.25 0Z"
                    />
                </svg>
            );
        case 'wifi':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M8.288 15.038a5.25 5.25 0 0 1 7.424 0M5.106 11.856c3.807-3.808 9.98-3.808 13.788 0M1.924 8.674c5.565-5.565 14.587-5.565 20.152 0M12.53 18.22l-.53.53-.53-.53a.75.75 0 0 1 1.06 0Z"
                    />
                </svg>
            );
        case 'cube':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="m21 7.5-9-5.25L3 7.5m18 0-9 5.25m9-5.25v9l-9 5.25M3 7.5l9 5.25M3 7.5v9l9 5.25m0-9v9"
                    />
                </svg>
            );
        case 'ticket':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M16.5 6v.75m0 3v.75m0 3v.75m0 3V18m-9-5.25h5.25M7.5 15h3M3.375 5.25c-.621 0-1.125.504-1.125 1.125v3.026a2.999 2.999 0 0 1 0 5.198v3.026c0 .621.504 1.125 1.125 1.125h17.25c.621 0 1.125-.504 1.125-1.125v-3.026a2.999 2.999 0 0 1 0-5.198V6.375c0-.621-.504-1.125-1.125-1.125H3.375Z"
                    />
                </svg>
            );
        case 'server':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M5.25 14.25h13.5m-13.5 0a3 3 0 0 1-3-3m3 3a3 3 0 1 0 0 6h13.5a3 3 0 1 0 0-6m-16.5-3a3 3 0 0 1 3-3h13.5a3 3 0 0 1 3 3m-19.5 0a4.5 4.5 0 0 1 .9-2.7L5.737 5.1a3.375 3.375 0 0 1 2.7-1.35h7.126c1.062 0 2.062.5 2.7 1.35l2.587 3.45a4.5 4.5 0 0 1 .9 2.7"
                    />
                </svg>
            );
        case 'bolt':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="m3.75 13.5 10.5-11.25L12 10.5h8.25L9.75 21.75 12 13.5H3.75Z"
                    />
                </svg>
            );
        case 'chart':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M3 13.125C3 12.504 3.504 12 4.125 12h2.25c.621 0 1.125.504 1.125 1.125v6.75C7.5 20.496 6.996 21 6.375 21h-2.25A1.125 1.125 0 0 1 3 19.875v-6.75ZM9.75 8.625c0-.621.504-1.125 1.125-1.125h2.25c.621 0 1.125.504 1.125 1.125v11.25c0 .621-.504 1.125-1.125 1.125h-2.25a1.125 1.125 0 0 1-1.125-1.125V8.625ZM16.5 4.125c0-.621.504-1.125 1.125-1.125h2.25C20.496 3 21 3.504 21 4.125v15.75c0 .621-.504 1.125-1.125 1.125h-2.25a1.125 1.125 0 0 1-1.125-1.125V4.125Z"
                    />
                </svg>
            );
        case 'archive':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="m20.25 7.5-.625 10.632a2.25 2.25 0 0 1-2.247 2.118H6.622a2.25 2.25 0 0 1-2.247-2.118L3.75 7.5M10 11.25h4M3.375 7.5h17.25c.621 0 1.125-.504 1.125-1.125v-1.5c0-.621-.504-1.125-1.125-1.125H3.375c-.621 0-1.125.504-1.125 1.125v1.5c0 .621.504 1.125 1.125 1.125Z"
                    />
                </svg>
            );
        case 'webhook':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M7.5 21 3 16.5m0 0L7.5 12M3 16.5h13.5m0-13.5L21 7.5m0 0L16.5 12M21 7.5H7.5"
                    />
                </svg>
            );
        case 'megaphone':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M10.34 15.84c-.688-.06-1.386-.09-2.09-.09H7.5a4.5 4.5 0 1 1 0-9h.75c.704 0 1.402-.03 2.09-.09m0 9.18c.253.962.584 1.892.985 2.783.247.55.06 1.21-.463 1.511l-.657.38c-.551.318-1.26.117-1.527-.461a20.845 20.845 0 0 1-1.44-4.282m3.102.069a18.03 18.03 0 0 1-.59-4.59c0-1.586.205-3.124.59-4.59m0 9.18a23.848 23.848 0 0 1 8.835 2.535M10.34 6.66a23.847 23.847 0 0 0 8.835-2.535m0 0A23.74 23.74 0 0 0 18.795 3m.38 1.125a23.91 23.91 0 0 1 1.014 5.395m-1.014 8.855c-.118.38-.245.754-.38 1.125m.38-1.125a23.91 23.91 0 0 0 1.014-5.395"
                    />
                </svg>
            );
        case 'chat':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M8.625 12a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Zm0 0H8.25m4.125 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Zm0 0H12m4.125 0a.375.375 0 1 1-.75 0 .375.375 0 0 1 .75 0Zm0 0h-.375M21 12c0 4.556-4.03 8.25-9 8.25a9.764 9.764 0 0 1-2.555-.337A5.972 5.972 0 0 1 5.41 20.97a5.969 5.969 0 0 1-.474-.065 4.48 4.48 0 0 0 .978-2.025c.09-.457-.133-.901-.467-1.226C3.93 16.178 3 14.189 3 12c0-4.556 4.03-8.25 9-8.25s9 3.694 9 8.25Z"
                    />
                </svg>
            );
        case 'template':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M16.862 4.487 18.55 2.8a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Z"
                    />
                </svg>
            );
        case 'cog':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M9.594 3.94c.09-.542.56-.94 1.11-.94h2.593c.55 0 1.02.398 1.11.94l.213 1.281c.063.374.313.686.645.87.074.04.147.083.22.127.325.196.72.257 1.075.124l1.217-.456a1.125 1.125 0 0 1 1.37.49l1.296 2.247a1.125 1.125 0 0 1-.26 1.431l-1.003.827c-.293.241-.438.613-.43.992a7.723 7.723 0 0 1 0 .255c-.008.378.137.75.43.991l1.004.827c.424.35.534.955.26 1.43l-1.298 2.247a1.125 1.125 0 0 1-1.369.491l-1.217-.456c-.355-.133-.75-.072-1.076.124a6.47 6.47 0 0 1-.22.128c-.331.183-.581.495-.644.869l-.213 1.281c-.09.543-.56.94-1.11.94h-2.594c-.55 0-1.019-.398-1.11-.94l-.213-1.281c-.062-.374-.312-.686-.644-.87a6.52 6.52 0 0 1-.22-.127c-.325-.196-.72-.257-1.076-.124l-1.217.456a1.125 1.125 0 0 1-1.369-.49l-1.297-2.247a1.125 1.125 0 0 1 .26-1.431l1.004-.827c.292-.24.437-.613.43-.991a6.932 6.932 0 0 1 0-.255c.007-.38-.138-.751-.43-.992l-1.004-.827a1.125 1.125 0 0 1-.26-1.43l1.297-2.247a1.125 1.125 0 0 1 1.37-.491l1.216.456c.356.133.751.072 1.076-.124.072-.044.146-.086.22-.128.332-.183.582-.495.644-.869l.214-1.28Z"
                    />
                    <path strokeLinecap="round" strokeLinejoin="round" d="M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z" />
                </svg>
            );
        case 'shield':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M9 12.75 11.25 15 15 9.75m-3-7.036A11.959 11.959 0 0 1 3.598 6 11.99 11.99 0 0 0 3 9.749c0 5.592 3.824 10.29 9 11.623 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.571-.598-3.751h-.152c-3.196 0-6.1-1.248-8.25-3.285Z"
                    />
                </svg>
            );
        case 'database':
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M20.25 6.375c0 2.278-3.694 4.125-8.25 4.125S3.75 8.653 3.75 6.375m16.5 0c0-2.278-3.694-4.125-8.25-4.125S3.75 4.097 3.75 6.375m16.5 0v11.25c0 2.278-3.694 4.125-8.25 4.125s-8.25-1.847-8.25-4.125V6.375m16.5 5.625c0 2.278-3.694 4.125-8.25 4.125s-8.25-1.847-8.25-4.125"
                    />
                </svg>
            );
        default:
            return (
                <svg {...props}>
                    <path
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        d="M15.75 6a3.75 3.75 0 1 1-7.5 0 3.75 3.75 0 0 1 7.5 0ZM4.501 20.118a7.5 7.5 0 0 1 14.998 0A17.933 17.933 0 0 1 12 21.75c-2.676 0-5.216-.584-7.499-1.632Z"
                    />
                </svg>
            );
    }
}

export function notifyCopy(message = 'Copied to clipboard') {
    window.dispatchEvent(new CustomEvent('notify-copy', { detail: message }));
}

type AppLayoutProps = {
    title: string;
    subtitle?: string;
    actions?: ReactNode;
    children: ReactNode;
};

export default function AppLayout({ title, subtitle, actions, children }: AppLayoutProps) {
    const page = usePage<SharedProps>();
    const { appName, auth, flashStatus, sumopodEnvironment, jakartaDate } = page.props;
    const toast = typeof page.flash?.toast === 'string' ? page.flash.toast : null;
    const errorFlash = typeof page.flash?.error === 'string' ? page.flash.error : null;
    const statusBanner = typeof flashStatus === 'string' && flashStatus.length > 0 ? flashStatus : null;

    const [sidebarOpen, setSidebarOpen] = useState(false);
    const [dismissedSuccess, setDismissedSuccess] = useState(false);
    const [dismissedError, setDismissedError] = useState(false);
    const [copiedToast, setCopiedToast] = useState<string | null>(null);
    const navRef = useRef<HTMLElement>(null);

    const user = auth.user;
    const sections = user?.is_staff ? ADMIN_SECTIONS : PORTAL_SECTIONS;

    useEffect(() => {
        setDismissedSuccess(false);
        setDismissedError(false);
    }, [toast, statusBanner, errorFlash]);

    useEffect(() => {
        const nav = navRef.current;
        if (!nav) return;
        const saved = sessionStorage.getItem('iqbill.sidebar.scroll');
        if (saved) nav.scrollTop = Number(saved);
        const onScroll = () => sessionStorage.setItem('iqbill.sidebar.scroll', String(nav.scrollTop));
        nav.addEventListener('scroll', onScroll, { passive: true });
        return () => nav.removeEventListener('scroll', onScroll);
    }, []);

    useEffect(() => {
        let timer: ReturnType<typeof setTimeout> | null = null;
        const onNotify = (e: Event) => {
            const msg = (e as CustomEvent<string>).detail || 'Copied to clipboard';
            setCopiedToast(msg);
            if (timer) clearTimeout(timer);
            timer = setTimeout(() => setCopiedToast(null), 2600);
        };
        window.addEventListener('notify-copy', onNotify);
        return () => {
            window.removeEventListener('notify-copy', onNotify);
            if (timer) clearTimeout(timer);
        };
    }, []);

    const isActive = (href: string) => {
        const current = page.url.split('?')[0];
        return (
            current === href ||
            (href !== '/admin/dashboard' && href !== '/portal/dashboard' && current.startsWith(`${href}/`))
        );
    };

    const canSeeSection = (section: NavSection) => {
        if (!user) return false;
        if (section.roles && !section.roles.includes(user.role)) return false;
        return section.items.some((item) => !item.roles || item.roles.includes(user.role));
    };

    const initials = (user?.name ?? 'IQ')
        .split(' ')
        .map((p) => p[0])
        .join('')
        .slice(0, 2)
        .toUpperCase();

    const isLive = sumopodEnvironment === 'live';

    return (
        <>
            <Head title={`${title} — ${appName}`} />
            <div className="min-h-screen bg-slate-50 text-slate-800 flex">
                {sidebarOpen && (
                    <div
                        className="fixed inset-0 z-40 bg-slate-900/60 backdrop-blur-sm lg:hidden"
                        onClick={() => setSidebarOpen(false)}
                    />
                )}

                <aside
                    className={`no-print fixed inset-y-0 left-0 z-50 w-64 bg-slate-900 text-slate-300 flex flex-col transform transition-transform duration-200 lg:translate-x-0 lg:sticky lg:top-0 lg:h-screen shadow-2xl lg:shadow-none ${
                        sidebarOpen ? 'translate-x-0' : '-translate-x-full'
                    }`}
                >
                    <div className="h-16 px-5 flex items-center justify-between border-b border-slate-800 shrink-0">
                        <Link
                            href={user?.is_staff ? '/admin/dashboard' : '/portal/dashboard'}
                            className="flex items-center gap-3 min-w-0"
                        >
                            <img
                                src="/images/iqbill-logo-192.png"
                                alt={appName}
                                className="h-9 w-9 rounded-full object-cover ring-2 ring-indigo-500/40 shrink-0"
                            />
                            <div className="min-w-0">
                                <p className="text-sm font-bold text-white truncate">{appName}</p>
                                <p className="text-[11px] text-slate-400 truncate">
                                    {user?.is_staff ? 'Billing & MikroTik API' : 'Customer Portal'}
                                </p>
                            </div>
                        </Link>
                        <button
                            type="button"
                            className="lg:hidden rounded-lg p-1 text-slate-400 hover:bg-slate-800 hover:text-white cursor-pointer"
                            onClick={() => setSidebarOpen(false)}
                            aria-label="Close sidebar"
                        >
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={1.8}
                                stroke="currentColor"
                            >
                                <path strokeLinecap="round" strokeLinejoin="round" d="M6 18 18 6M6 6l12 12" />
                            </svg>
                        </button>
                    </div>

                    <nav ref={navRef} className="flex-1 overflow-y-auto px-3 py-4 space-y-5">
                        {sections.filter(canSeeSection).map((section) => (
                            <div key={section.title}>
                                <p className="px-3 mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-500">
                                    {section.title}
                                </p>
                                <ul className="space-y-1">
                                    {section.items
                                        .filter((item) => !item.roles || (user && item.roles.includes(user.role)))
                                        .map((item) => {
                                            const active = isActive(item.href);
                                            return (
                                                <li key={item.href}>
                                                    <Link
                                                        href={item.href}
                                                        onClick={() => setSidebarOpen(false)}
                                                        className={`flex items-center gap-3 px-3 py-2 rounded-xl text-sm font-medium transition-colors ${
                                                            active
                                                                ? 'bg-indigo-600 text-white shadow-sm'
                                                                : 'text-slate-300 hover:bg-slate-800 hover:text-white'
                                                        }`}
                                                    >
                                                        <NavIcon name={item.icon} />
                                                        <span className="truncate">{item.label}</span>
                                                    </Link>
                                                </li>
                                            );
                                        })}
                                </ul>
                            </div>
                        ))}
                    </nav>

                    {user && (
                        <div className="p-3.5 border-t border-slate-800 space-y-3 shrink-0">
                            <div className="flex items-center gap-3">
                                <div className="h-9 w-9 rounded-full bg-indigo-500/20 text-indigo-300 font-semibold text-xs flex items-center justify-center shrink-0 ring-1 ring-indigo-500/30">
                                    {initials}
                                </div>
                                <div className="min-w-0 flex-1">
                                    <p className="text-xs font-semibold text-white truncate">{user.name}</p>
                                    <p className="text-[11px] text-slate-400 truncate">{user.email ?? user.username}</p>
                                </div>
                            </div>
                            <div className="flex items-center justify-between gap-2">
                                <span className="inline-flex rounded-full bg-slate-800 border border-slate-700 px-2.5 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-slate-300">
                                    {user.role.replace('_', ' ')}
                                </span>
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-xs font-medium text-rose-400 hover:bg-rose-500/10 hover:text-rose-300 transition-colors cursor-pointer"
                                >
                                    <svg
                                        className="h-3.5 w-3.5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M15.75 9V5.25A2.25 2.25 0 0 0 13.5 3h-6a2.25 2.25 0 0 0-2.25 2.25v13.5A2.25 2.25 0 0 0 7.5 21h6a2.25 2.25 0 0 0 2.25-2.25V15m3 0 3-3m0 0-3-3m3 3H9"
                                        />
                                    </svg>
                                    Sign Out
                                </Link>
                            </div>
                        </div>
                    )}
                </aside>

                <div className="flex-1 min-w-0 flex flex-col">
                    <header className="no-print sticky top-0 z-30 h-16 bg-white/90 backdrop-blur border-b border-slate-200 px-4 sm:px-6 lg:px-8 flex items-center justify-between gap-4">
                        <div className="flex items-center gap-3 min-w-0">
                            <button
                                type="button"
                                className="lg:hidden inline-flex items-center justify-center h-9 w-9 rounded-xl border border-slate-200 text-slate-600 hover:bg-slate-100 cursor-pointer"
                                onClick={() => setSidebarOpen(true)}
                                aria-label="Open navigation"
                            >
                                <svg
                                    className="h-5 w-5"
                                    fill="none"
                                    viewBox="0 0 24 24"
                                    strokeWidth={1.8}
                                    stroke="currentColor"
                                >
                                    <path
                                        strokeLinecap="round"
                                        strokeLinejoin="round"
                                        d="M3.75 6.75h16.5M3.75 12h16.5m-16.5 5.25h16.5"
                                    />
                                </svg>
                            </button>
                            <h1 className="text-base sm:text-lg font-semibold text-slate-900 truncate">{title}</h1>
                        </div>

                        <div className="flex items-center gap-2.5 shrink-0">
                            {user?.is_staff && (
                                <span
                                    className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wide ring-1 ring-inset ${
                                        isLive
                                            ? 'bg-emerald-50 text-emerald-700 ring-emerald-600/20'
                                            : 'bg-amber-50 text-amber-700 ring-amber-600/20'
                                    }`}
                                >
                                    <span
                                        className={`h-1.5 w-1.5 rounded-full ${
                                            isLive ? 'bg-emerald-500' : 'bg-amber-500'
                                        }`}
                                    />
                                    Sumopod {isLive ? 'LIVE' : 'SANDBOX'}
                                </span>
                            )}
                            {jakartaDate && (
                                <span className="hidden sm:inline-flex items-center rounded-full bg-slate-100 px-3 py-1 text-xs font-medium text-slate-600">
                                    {jakartaDate}
                                </span>
                            )}
                        </div>
                    </header>

                    <main className="flex-1 w-full max-w-7xl mx-auto p-4 sm:p-6 lg:p-8 pb-24 space-y-6">
                        {(subtitle || actions) && (
                            <div className="flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
                                <div>
                                    <h2 className="text-xl font-bold tracking-tight text-slate-900">{title}</h2>
                                    {subtitle && <p className="mt-0.5 text-sm text-slate-500">{subtitle}</p>}
                                </div>
                                {actions && <div className="flex flex-wrap items-center gap-2 shrink-0">{actions}</div>}
                            </div>
                        )}

                        {errorFlash && !dismissedError && (
                            <div className="flex items-start justify-between gap-3 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-800 shadow-xs">
                                <div className="flex items-start gap-2.5">
                                    <svg
                                        className="h-5 w-5 text-rose-500 shrink-0 mt-0.5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M12 9v3.75m9-.75a9 9 0 1 1-18 0 9 9 0 0 1 18 0Zm-9 3.75h.008v.008H12v-.008Z"
                                        />
                                    </svg>
                                    <span>{errorFlash}</span>
                                </div>
                                <button
                                    type="button"
                                    onClick={() => setDismissedError(true)}
                                    className="text-rose-500 hover:text-rose-700 cursor-pointer"
                                >
                                    ✕
                                </button>
                            </div>
                        )}

                        {(toast || statusBanner) && !dismissedSuccess && (
                            <div className="flex items-start justify-between gap-3 rounded-2xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800 shadow-xs">
                                <div className="flex items-start gap-2.5">
                                    <svg
                                        className="h-5 w-5 text-emerald-600 shrink-0 mt-0.5"
                                        fill="none"
                                        viewBox="0 0 24 24"
                                        strokeWidth={1.8}
                                        stroke="currentColor"
                                    >
                                        <path
                                            strokeLinecap="round"
                                            strokeLinejoin="round"
                                            d="M9 12.75 11.25 15 15 9.75M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Z"
                                        />
                                    </svg>
                                    <span>{toast ?? statusBanner}</span>
                                </div>
                                <button
                                    type="button"
                                    onClick={() => setDismissedSuccess(true)}
                                    className="text-emerald-600 hover:text-emerald-800 cursor-pointer"
                                >
                                    ✕
                                </button>
                            </div>
                        )}

                        {children}
                    </main>
                </div>

                {user?.is_staff && <QuickSearchFab />}

                {copiedToast && (
                    <div className="no-print fixed bottom-6 left-1/2 -translate-x-1/2 sm:left-auto sm:translate-x-0 sm:right-24 z-50 rounded-xl bg-slate-900 px-4 py-2.5 text-xs font-medium text-white shadow-xl">
                        {copiedToast}
                    </div>
                )}
            </div>
        </>
    );
}
