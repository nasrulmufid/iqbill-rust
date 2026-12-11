import { type ReactNode, useEffect } from 'react';

type ModalProps = {
    open: boolean;
    onClose: () => void;
    title: string;
    subtitle?: string;
    maxWidth?: 'md' | 'lg' | 'xl' | '2xl' | '3xl' | '4xl';
    headerTone?: 'white' | 'shaded';
    children: ReactNode;
};

const WIDTHS: Record<NonNullable<ModalProps['maxWidth']>, string> = {
    md: 'max-w-md',
    lg: 'max-w-lg',
    xl: 'max-w-xl',
    '2xl': 'max-w-2xl',
    '3xl': 'max-w-3xl',
    '4xl': 'max-w-4xl',
};

export default function Modal({
    open,
    onClose,
    title,
    subtitle,
    maxWidth = '2xl',
    headerTone = 'white',
    children,
}: ModalProps) {
    useEffect(() => {
        if (!open) return;
        const onKey = (e: KeyboardEvent) => {
            if (e.key === 'Escape') onClose();
        };
        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, [open, onClose]);

    if (!open) return null;

    return (
        <div className="fixed inset-0 z-50 overflow-y-auto">
            <div className="flex min-h-full items-center justify-center p-4">
                <div className="fixed inset-0 bg-slate-900/60 backdrop-blur-sm transition-opacity" onClick={onClose} />
                <div
                    className={`relative w-full ${WIDTHS[maxWidth]} rounded-2xl bg-white border border-slate-200/80 shadow-2xl overflow-hidden z-10`}
                >
                    <div
                        className={`flex items-start justify-between gap-4 px-6 py-4 ${
                            headerTone === 'shaded'
                                ? 'bg-slate-50 border-b border-slate-200'
                                : 'bg-white border-b border-slate-100'
                        }`}
                    >
                        <div>
                            <h3 className="text-lg font-bold text-slate-900">{title}</h3>
                            {subtitle && <p className="mt-0.5 text-xs text-slate-500">{subtitle}</p>}
                        </div>
                        <button
                            type="button"
                            onClick={onClose}
                            aria-label="Close modal"
                            className="rounded-lg p-1.5 text-slate-400 hover:bg-slate-200/70 hover:text-slate-600 cursor-pointer"
                        >
                            <svg
                                className="h-5 w-5"
                                fill="none"
                                viewBox="0 0 24 24"
                                strokeWidth={2}
                                stroke="currentColor"
                            >
                                <path strokeLinecap="round" strokeLinejoin="round" d="M6 18 18 6M6 6l12 12" />
                            </svg>
                        </button>
                    </div>
                    <div className="max-h-[85vh] overflow-y-auto px-6 py-5">{children}</div>
                </div>
            </div>
        </div>
    );
}
