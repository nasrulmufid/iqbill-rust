import L from 'leaflet';
import 'leaflet/dist/leaflet.css';
import { useEffect, useRef, useState } from 'react';

type MapStyle = 'roadmap' | 'hybrid' | 'satellite' | 'osm';

type LeafletMapPickerProps = {
    latitude: string;
    longitude: string;
    onChange: (latitude: string, longitude: string) => void;
    heightClass?: string;
    precision?: number;
};

const DEFAULT_CENTER: [number, number] = [-6.2, 106.816667];
const DEFAULT_ZOOM = 12;
const PINNED_ZOOM = 16;

const TILE_LAYERS: Record<
    MapStyle,
    {
        label: string;
        url: string;
        subdomains?: string[];
        maxZoom: number;
        attribution: string;
    }
> = {
    roadmap: {
        label: 'Google Map',
        url: 'https://{s}.google.com/vt/lyrs=m&x={x}&y={y}&z={z}',
        subdomains: ['mt0', 'mt1', 'mt2', 'mt3'],
        maxZoom: 21,
        attribution: '&copy; Google Maps',
    },
    hybrid: {
        label: 'Hybrid',
        url: 'https://{s}.google.com/vt/lyrs=s,h&x={x}&y={y}&z={z}',
        subdomains: ['mt0', 'mt1', 'mt2', 'mt3'],
        maxZoom: 21,
        attribution: '&copy; Google Maps',
    },
    satellite: {
        label: 'Satellite',
        url: 'https://{s}.google.com/vt/lyrs=s&x={x}&y={y}&z={z}',
        subdomains: ['mt0', 'mt1', 'mt2', 'mt3'],
        maxZoom: 21,
        attribution: '&copy; Google Maps',
    },
    osm: {
        label: 'OSM',
        url: 'https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png',
        maxZoom: 19,
        attribution: '&copy; OpenStreetMap contributors',
    },
};

function parseCoords(latitude: string, longitude: string): [number, number] | null {
    const latStr = latitude.trim();
    const lngStr = longitude.trim();
    if (!latStr || !lngStr) {
        return null;
    }

    const lat = Number(latStr);
    const lng = Number(lngStr);
    if (!Number.isFinite(lat) || !Number.isFinite(lng) || lat < -90 || lat > 90 || lng < -180 || lng > 180) {
        return null;
    }

    return [lat, lng];
}

function createPinIcon(): L.DivIcon {
    return L.divIcon({
        className: 'iqbill-map-pin',
        html: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 38" width="28" height="38" style="display:block;filter:drop-shadow(0 3px 4px rgba(15,23,42,0.35));">
            <path d="M14 1C6.82 1 1 6.82 1 14c0 9.75 13 23 13 23s13-13.25 13-23C27 6.82 21.18 1 14 1z" fill="#4f46e5" stroke="#ffffff" stroke-width="2"/>
            <circle cx="14" cy="14" r="5" fill="#ffffff"/>
        </svg>`,
        iconSize: [28, 38],
        iconAnchor: [14, 38],
    });
}

function buildTileLayer(style: MapStyle): L.TileLayer {
    const cfg = TILE_LAYERS[style];
    return L.tileLayer(cfg.url, {
        ...(cfg.subdomains ? { subdomains: cfg.subdomains } : {}),
        maxZoom: cfg.maxZoom,
        attribution: cfg.attribution,
    });
}

export default function LeafletMapPicker({
    latitude,
    longitude,
    onChange,
    heightClass = 'h-64',
    precision = 6,
}: LeafletMapPickerProps) {
    const [mapStyle, setMapStyle] = useState<MapStyle>('hybrid');
    const containerRef = useRef<HTMLDivElement | null>(null);
    const mapRef = useRef<L.Map | null>(null);
    const tileLayerRef = useRef<L.TileLayer | null>(null);
    const markerRef = useRef<L.Marker | null>(null);
    const onChangeRef = useRef(onChange);
    const precisionRef = useRef(precision);
    const initialCoordsRef = useRef(parseCoords(latitude, longitude));

    onChangeRef.current = onChange;
    precisionRef.current = precision;

    useEffect(() => {
        const container = containerRef.current;
        if (!container || typeof window === 'undefined') {
            return;
        }

        const initialCoords = initialCoordsRef.current;
        const map = L.map(container, {
            center: initialCoords ?? DEFAULT_CENTER,
            zoom: initialCoords ? PINNED_ZOOM : DEFAULT_ZOOM,
            zoomControl: true,
        });

        const tileLayer = buildTileLayer('hybrid').addTo(map);
        tileLayerRef.current = tileLayer;
        mapRef.current = map;

        const pinIcon = createPinIcon();

        const attachOrMoveMarker = (lat: number, lng: number) => {
            if (markerRef.current) {
                markerRef.current.setLatLng([lat, lng]);
            } else {
                const marker = L.marker([lat, lng], {
                    draggable: true,
                    icon: pinIcon,
                }).addTo(map);

                marker.on('dragend', () => {
                    const pos = marker.getLatLng();
                    onChangeRef.current(pos.lat.toFixed(precisionRef.current), pos.lng.toFixed(precisionRef.current));
                });

                markerRef.current = marker;
            }
        };

        if (initialCoords) {
            attachOrMoveMarker(initialCoords[0], initialCoords[1]);
        }

        map.on('click', (event: L.LeafletMouseEvent) => {
            const { lat, lng } = event.latlng;
            attachOrMoveMarker(lat, lng);
            onChangeRef.current(lat.toFixed(precisionRef.current), lng.toFixed(precisionRef.current));
        });

        // Ensure tiles render cleanly inside animated modals or flexible grid containers...
        const resizeObserver =
            typeof ResizeObserver !== 'undefined'
                ? new ResizeObserver(() => {
                      map.invalidateSize({ animate: false });
                  })
                : null;
        resizeObserver?.observe(container);
        const timer = window.setTimeout(() => map.invalidateSize({ animate: false }), 150);

        return () => {
            window.clearTimeout(timer);
            resizeObserver?.disconnect();
            map.remove();
            mapRef.current = null;
            tileLayerRef.current = null;
            markerRef.current = null;
        };
    }, []);

    useEffect(() => {
        const map = mapRef.current;
        if (!map) {
            return;
        }

        if (tileLayerRef.current) {
            tileLayerRef.current.remove();
        }
        tileLayerRef.current = buildTileLayer(mapStyle).addTo(map);
    }, [mapStyle]);

    useEffect(() => {
        const map = mapRef.current;
        if (!map) {
            return;
        }

        const coords = parseCoords(latitude, longitude);
        if (!coords) {
            if (markerRef.current) {
                markerRef.current.remove();
                markerRef.current = null;
            }
            return;
        }

        const [lat, lng] = coords;
        if (markerRef.current) {
            const current = markerRef.current.getLatLng();
            if (Math.abs(current.lat - lat) < 1e-7 && Math.abs(current.lng - lng) < 1e-7) {
                return;
            }
            markerRef.current.setLatLng([lat, lng]);
        } else {
            const marker = L.marker([lat, lng], {
                draggable: true,
                icon: createPinIcon(),
            }).addTo(map);

            marker.on('dragend', () => {
                const pos = marker.getLatLng();
                onChangeRef.current(pos.lat.toFixed(precisionRef.current), pos.lng.toFixed(precisionRef.current));
            });

            markerRef.current = marker;
        }

        map.setView([lat, lng], Math.max(map.getZoom(), PINNED_ZOOM), { animate: true });
    }, [latitude, longitude]);

    const hasPin = parseCoords(latitude, longitude) !== null;

    return (
        <div className="space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-slate-500">
                    Click on the map or drag the pin to set installation coordinates (Leaflet + free Google Maps tiles).
                </p>
                <div className="flex flex-wrap items-center gap-1">
                    {(Object.keys(TILE_LAYERS) as MapStyle[]).map((styleKey) => {
                        const active = mapStyle === styleKey;
                        return (
                            <button
                                key={styleKey}
                                type="button"
                                onClick={() => setMapStyle(styleKey)}
                                className={`rounded-lg px-2.5 py-1 text-[11px] font-semibold transition cursor-pointer ${
                                    active
                                        ? 'bg-indigo-600 text-white shadow-sm'
                                        : 'border border-slate-200 bg-white text-slate-600 hover:bg-slate-50'
                                }`}
                            >
                                {TILE_LAYERS[styleKey].label}
                            </button>
                        );
                    })}
                    {hasPin && (
                        <button
                            type="button"
                            onClick={() => onChange('', '')}
                            className="rounded-lg border border-rose-200 bg-rose-50 px-2.5 py-1 text-[11px] font-semibold text-rose-700 hover:bg-rose-100 transition cursor-pointer"
                        >
                            Clear Pin
                        </button>
                    )}
                </div>
            </div>
            <div className="relative z-0 isolate overflow-hidden rounded-xl border border-slate-200 bg-slate-100">
                <div ref={containerRef} className={`w-full ${heightClass}`} />
            </div>
        </div>
    );
}
