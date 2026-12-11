import { useForm } from '@inertiajs/react';
import { type FormEvent, useRef } from 'react';
import AppLayout, { notifyCopy } from '../../../layouts/AppLayout';

type TemplateRow = {
    id: number;
    key: string;
    label: string;
    body_template: string;
    is_active: boolean;
};

type Props = {
    templates: TemplateRow[];
    company_name?: string;
};

const VARIABLES = [
    { token: '{company_name}', desc: 'ISP Name' },
    { token: '{customer_name}', desc: 'Customer Name' },
    { token: '{package}', desc: 'Service Package' },
    { token: '{no_invoice}', desc: 'Invoice Number' },
    { token: '{amount}', desc: 'Invoice Total' },
    { token: '{due_date}', desc: 'Due Date' },
    { token: '{payment_link}', desc: 'Smart Pay URL' },
    { token: '{pppoe_username}', desc: 'PPPoE Username' },
    { token: '{isolir_date}', desc: 'Isolation Date' },
];

function renderWaPreview(raw: string, companyName: string): string {
    let text = raw
        .replace(/\{company_name\}/gi, companyName)
        .replace(/\{customer_name\}/gi, 'Budi Santoso')
        .replace(/\{package\}/gi, 'Home Fiber 20M')
        .replace(/\{no_invoice\}/gi, 'INV-202612-0001')
        .replace(/\{amount\}/gi, 'Rp 150.000')
        .replace(/\{due_date\}/gi, '2026-12-20')
        .replace(/\{payment_link\}/gi, 'https://billing.example.com/bayar/demo')
        .replace(/\{pppoe_username\}/gi, 'budi.fiber')
        .replace(/\{isolir_date\}/gi, '2026-12-21');

    text = text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
    text = text
        .replace(/^&gt;\s?(.*)$/gm, '<span class="block border-l-2 border-emerald-600 pl-2 text-slate-600">$1</span>')
        .replace(/```([^`]+)```/g, '<code class="block rounded bg-black/10 p-1.5 font-mono text-[11px]">$1</code>')
        .replace(/\*([^*]+)\*/g, '<strong>$1</strong>')
        .replace(/_([^_]+)_/g, '<em>$1</em>')
        .replace(/~([^~]+)~/g, '<del>$1</del>')
        .replace(/`([^`]+)`/g, '<code class="rounded bg-black/10 px-1 font-mono text-[11px]">$1</code>')
        .replace(/(https?:\/\/[^\s<]+)/g, '<span class="underline text-sky-700">$1</span>')
        .replaceAll('\n', '<br />');
    return text;
}

function TemplateCard({ template, companyName }: { template: TemplateRow; companyName: string }) {
    const textareaRef = useRef<HTMLTextAreaElement>(null);
    const form = useForm({
        label: template.label,
        body_template: template.body_template,
        is_active: template.is_active,
    });

    const wrapSelection = (marker: string) => {
        const el = textareaRef.current;
        if (!el) return;
        const start = el.selectionStart;
        const end = el.selectionEnd;
        const val = form.data.body_template;
        const selected = val.slice(start, end) || 'text';
        form.setData('body_template', `${val.slice(0, start)}${marker}${selected}${marker}${val.slice(end)}`);
    };

    const handleSubmit = (e: FormEvent) => {
        e.preventDefault();
        form.put(`/admin/whatsapp/templates/${template.id}`);
    };

    return (
        <form
            onSubmit={handleSubmit}
            className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-sm space-y-4 flex flex-col justify-between"
        >
            <div className="space-y-4">
                <div className="flex items-start justify-between gap-3">
                    <div className="flex-1 space-y-1">
                        <p className="font-mono text-xs font-bold text-indigo-600">{template.key}</p>
                        <input
                            type="text"
                            required
                            value={form.data.label}
                            onChange={(e) => form.setData('label', e.target.value)}
                            className="w-full rounded-xl border border-slate-300 bg-white px-3 py-1.5 text-sm font-semibold text-slate-900"
                        />
                    </div>
                    <label className="inline-flex items-center gap-1.5 text-xs font-medium text-slate-700 pt-5 cursor-pointer">
                        <input
                            type="checkbox"
                            checked={form.data.is_active}
                            onChange={(e) => form.setData('is_active', e.target.checked)}
                            className="rounded border-slate-300"
                        />
                        Active
                    </label>
                </div>

                <div>
                    <div className="flex items-center justify-between gap-2 mb-1.5">
                        <label className="text-xs font-medium text-slate-600">Template Body</label>
                        <div className="flex items-center gap-1">
                            <button
                                type="button"
                                title="Bold (*text*)"
                                onClick={() => wrapSelection('*')}
                                className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs font-bold text-slate-700 cursor-pointer"
                            >
                                B
                            </button>
                            <button
                                type="button"
                                title="Italic (_text_)"
                                onClick={() => wrapSelection('_')}
                                className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs italic text-slate-700 cursor-pointer"
                            >
                                I
                            </button>
                            <button
                                type="button"
                                title="Strikethrough (~text~)"
                                onClick={() => wrapSelection('~')}
                                className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs line-through text-slate-700 cursor-pointer"
                            >
                                S
                            </button>
                            <button
                                type="button"
                                title="Monospace (`text`)"
                                onClick={() => wrapSelection('`')}
                                className="rounded-lg border border-slate-200 bg-slate-50 hover:bg-slate-100 px-2 py-0.5 text-xs font-mono text-slate-700 cursor-pointer"
                            >
                                &lt;/&gt;
                            </button>
                        </div>
                    </div>
                    <textarea
                        ref={textareaRef}
                        required
                        rows={4}
                        value={form.data.body_template}
                        onChange={(e) => form.setData('body_template', e.target.value)}
                        className="w-full rounded-xl border border-slate-300 bg-white px-3.5 py-2.5 text-sm font-mono text-slate-900"
                    />
                </div>

                {/* Live Left-Aligned WhatsApp Bubble Preview */}
                <div className="space-y-1.5">
                    <p className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
                        WhatsApp Bubble Preview:
                    </p>
                    <div className="rounded-2xl bg-[#e5ddd5] border border-slate-200 p-3.5">
                        <div className="max-w-[92%] rounded-xl rounded-tl-sm bg-[#dcf8c6] px-3.5 py-2.5 text-xs text-slate-900 shadow-sm leading-relaxed break-words">
                            <div
                                dangerouslySetInnerHTML={{
                                    __html: renderWaPreview(form.data.body_template, companyName),
                                }}
                            />
                        </div>
                    </div>
                </div>
            </div>

            <div className="pt-2">
                <button
                    type="submit"
                    disabled={form.processing}
                    className="rounded-xl bg-indigo-600 hover:bg-indigo-700 disabled:opacity-60 px-4 py-2 text-xs font-semibold text-white shadow-sm cursor-pointer"
                >
                    {form.processing ? 'Saving...' : 'Save Template'}
                </button>
            </div>
        </form>
    );
}

export default function WhatsappTemplates({ templates, company_name = 'IQ Bill Net' }: Props) {
    const copyVar = (token: string) => {
        void navigator.clipboard.writeText(token).then(() => notifyCopy(`Copied ${token}`));
    };

    return (
        <AppLayout
            title="WhatsApp Reminder & Isolation Templates"
            subtitle="Customize message content using placeholder variables ({customer_name}, {package}, {payment_link}) and WhatsApp formatting (*Bold*, _Italic_, ~Strike~, `Mono`)."
        >
            <div className="space-y-6">
                {/* 2-Section Formatting & Variables Guide Card */}
                <div className="bg-white rounded-2xl border border-slate-200/80 p-5 shadow-sm space-y-4">
                    <div className="space-y-2">
                        <p className="text-xs font-bold uppercase tracking-wider text-slate-500">
                            WhatsApp Text Formatting (Markdown)
                        </p>
                        <div className="flex flex-wrap gap-2 text-xs">
                            <span className="rounded-lg bg-slate-100 px-2.5 py-1 text-slate-700">
                                <code className="font-mono">*BOLD*</code> &rarr; <strong>BOLD</strong>
                            </span>
                            <span className="rounded-lg bg-slate-100 px-2.5 py-1 text-slate-700">
                                <code className="font-mono">_Italic_</code> &rarr; <em>Italic</em>
                            </span>
                            <span className="rounded-lg bg-slate-100 px-2.5 py-1 text-slate-700">
                                <code className="font-mono">~Strike~</code> &rarr; <del>Strike</del>
                            </span>
                            <span className="rounded-lg bg-slate-100 px-2.5 py-1 text-slate-700">
                                <code className="font-mono">`Code`</code> &rarr;{' '}
                                <code className="font-mono bg-slate-200 px-1 rounded">Code</code>
                            </span>
                            <span className="rounded-lg bg-slate-100 px-2.5 py-1 text-slate-700">
                                <code className="font-mono">&gt; Quote</code>
                            </span>
                        </div>
                    </div>

                    <div className="border-t border-slate-100 pt-3 space-y-2">
                        <p className="text-xs font-bold uppercase tracking-wider text-slate-500">
                            Available Variables (Click to Copy)
                        </p>
                        <div className="flex flex-wrap gap-2">
                            {VARIABLES.map((v) => (
                                <button
                                    key={v.token}
                                    type="button"
                                    onClick={() => copyVar(v.token)}
                                    className="rounded-lg bg-indigo-50 hover:bg-indigo-100 px-2.5 py-1 text-xs font-mono font-semibold text-indigo-700 transition cursor-pointer"
                                >
                                    {v.token} <span className="font-sans font-normal text-indigo-500">({v.desc})</span>
                                </button>
                            ))}
                        </div>
                    </div>
                </div>

                {/* 2-Column Grid of Template Cards */}
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                    {templates.map((t) => (
                        <TemplateCard key={t.id} template={t} companyName={company_name} />
                    ))}
                </div>
            </div>
        </AppLayout>
    );
}
