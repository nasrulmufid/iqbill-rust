import QRCode from 'qrcode';
import { useEffect, useState } from 'react';

type Props = {
    value: string;
    size?: number;
    className?: string;
    alt?: string;
};

export default function QrCodeSvg({ value, size = 224, className = '', alt = 'QR Code' }: Props) {
    const [dataUrl, setDataUrl] = useState<string | null>(null);

    useEffect(() => {
        let active = true;
        if (!value) {
            setDataUrl(null);
            return;
        }
        // If already an image URL or data URI, render directly
        if (value.startsWith('data:image/') || /^https?:\/\/.*\.(png|jpg|jpeg|svg|webp)(\?.*)?$/i.test(value)) {
            setDataUrl(value);
            return;
        }
        void QRCode.toDataURL(value, { width: size, margin: 2, errorCorrectionLevel: 'M' })
            .then((url) => {
                if (active) setDataUrl(url);
            })
            .catch(() => {
                if (active) setDataUrl(null);
            });
        return () => {
            active = false;
        };
    }, [value, size]);

    if (!dataUrl) {
        return (
            <div
                style={{ width: size, height: size }}
                className={`flex items-center justify-center rounded-xl border border-slate-200 bg-slate-50 text-xs text-slate-400 ${className}`}
            >
                Generating QR...
            </div>
        );
    }

    return (
        <img
            src={dataUrl}
            alt={alt}
            width={size}
            height={size}
            className={`rounded-xl border border-slate-200 bg-white p-2 shadow-xs ${className}`}
        />
    );
}
