"use client";

import { useEffect, useRef, useState } from "react";
import { GeoJSONSource, LngLatBounds, Map as MapLibreMap, type StyleSpecification } from "maplibre-gl";
import type { FeatureCollection } from "geojson";
import { gpsSegments, type GpsPoint } from "@/lib/gps-track";

const empty: FeatureCollection = { type: "FeatureCollection", features: [] };
const plainStyle: StyleSpecification = {
  version: 8, sources: {}, layers: [
    { id: "base", type: "background", paint: { "background-color": "#09111d" } },
  ],
};

type Track = { items: GpsPoint[]; truncated: boolean };

export function DriverTrack({ lotId }: { lotId: string }) {
  const [track, setTrack] = useState<Track | null>(null);
  const [error, setError] = useState("");
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);
  const [styleVersion, setStyleVersion] = useState(0);
  const [mapError, setMapError] = useState(false);
  const [streetMap, setStreetMap] = useState(false);
  const fitted = useRef(false);
  const key = process.env.NEXT_PUBLIC_MAPTILER_KEY;
  const style = streetMap && key
    ? "https://api.maptiler.com/maps/streets-v4/style.json?key=" + encodeURIComponent(key)
    : plainStyle;

  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    let stopped = false;
    async function poll() {
      try {
        const response = await fetch("/api/backend/lots/" + encodeURIComponent(lotId) + "/gps", {
          cache: "no-store",
          signal: AbortSignal.any([controller.signal, AbortSignal.timeout(12_000)]),
        });
        if (controller.signal.aborted) return;
        if ([401, 403, 404].includes(response.status)) {
          setTrack(null);
          setError("Энэ ачилтын байршлыг харах эрх байхгүй эсвэл нэвтрэлт дууссан.");
          stopped = true;
          return;
        }
        if (!response.ok) throw new Error("TRACK_NETWORK");
        const data = await response.json() as Track;
        if (controller.signal.aborted) return;
        if (!Array.isArray(data.items)) throw new Error("TRACK_RESPONSE");
        setTrack(data);
        setError("");
      } catch {
        if (!controller.signal.aborted) setError("Холболт тасарсан. Дахин шалгана.");
      } finally {
        if (!stopped && !controller.signal.aborted) timer = setTimeout(poll, 15_000);
      }
    }
    void poll();
    return () => { controller.abort(); clearTimeout(timer); };
  }, [lotId]);

  useEffect(() => {
    if (!container.current) return;
    let instance: MapLibreMap | undefined;
    let styleTimeout: ReturnType<typeof setTimeout> | undefined;
    fitted.current = false;
    try {
      instance = new MapLibreMap({
        container: container.current, style,
        center: [104.25, 43], zoom: 5, attributionControl: streetMap ? { compact: true } : false,
      });
      map.current = instance;
      if (streetMap) styleTimeout = setTimeout(() => {
        if (!instance?.getSource("driver-track")) setMapError(true);
      }, 12_000);
      instance.on("load", () => {
        clearTimeout(styleTimeout);
        instance?.addSource("driver-track", { type: "geojson", data: empty });
        instance?.addLayer({
          id: "gps-line", source: "driver-track", type: "line",
          filter: ["==", ["geometry-type"], "LineString"],
          layout: { "line-cap": "round", "line-join": "round" },
          paint: { "line-color": "#16bde6", "line-width": 4 },
        });
        instance?.addLayer({
          id: "gps-points", source: "driver-track", type: "circle",
          filter: ["==", ["geometry-type"], "Point"],
          paint: {
            "circle-radius": ["case", ["==", ["get", "latest"], true], 8, 4],
            "circle-color": ["case", ["==", ["get", "latest"], true], "#f59e0b", "#16bde6"],
            "circle-stroke-color": "#09111d", "circle-stroke-width": 2,
          },
        });
        setStyleVersion((version) => version + 1);
      });
    } catch {
      styleTimeout = setTimeout(() => setMapError(true), 0);
    }
    return () => {
      clearTimeout(styleTimeout);
      instance?.remove();
      map.current = null;
    };
  }, [style, streetMap]);

  useEffect(() => {
    const instance = map.current;
    const source = instance?.getSource<GeoJSONSource>("driver-track");
    if (!instance || !source) return;
    const points = track?.items ?? [];
    const route = gpsSegments(points);
    const data: FeatureCollection = {
      type: "FeatureCollection",
      features: [
        ...route.map((coordinates) => ({
          type: "Feature" as const, properties: {},
          geometry: { type: "LineString" as const, coordinates },
        })),
        ...points.map((point, index) => ({
          type: "Feature" as const, properties: { latest: index === points.length - 1 },
          geometry: { type: "Point" as const, coordinates: [point.lon, point.lat] },
        })),
      ],
    };
    source.setData(data);
    if (points.length && !fitted.current) {
      const bounds = new LngLatBounds();
      for (const point of points) bounds.extend([point.lon, point.lat]);
      instance.fitBounds(bounds, { padding: 36, maxZoom: 14, duration: 0 });
      fitted.current = true;
    }
  }, [track, styleVersion]);

  const latest = track?.items.at(-1);
  return (
    <section className="panel form-stack" aria-label="Жолоочийн замын бүртгэл" style={{ marginTop: 20 }}>
      <h2>Жолоочийн зам</h2>
      <p className="muted">Зөвхөн эрхтэй хэрэглэгч харна. Шугам нь бүртгэгдсэн цэгүүдийг холбосон мөр, навигацийн зам биш.</p>
      {key && !!track?.items.length && (
        <label>
          <input type="checkbox" checked={streetMap} onChange={(event) => { setMapError(false); setStreetMap(event.target.checked); }} />
          {" "}Замын дэвсгэр зураг (MapTiler)
        </label>
      )}
      <div ref={container} className="concession-map" aria-label="GPS газрын зураг" />
      {mapError && <p role="status">Зураг ачаалагдсангүй. Замын дэвсгэрийг унтраах эсвэл доорх мэдээллийг харна уу.</p>}
      <p role="status">
        {error || (!track ? "Байршил ачаалж байна…" :
          latest ? `Сүүлийн цэг: ${new Date(latest.recorded_at_utc).toLocaleString("mn-MN", { timeZone: "Asia/Ulaanbaatar" })} (УБ) · ±${Math.round(latest.accuracy_m)} м`
            : "Одоогоор хэрэгсэл серверт GPS цэг илгээгээгүй байна.")}
      </p>
      {latest && <p>Өргөрөг {latest.lat.toFixed(5)} · Уртраг {latest.lon.toFixed(5)}</p>}
      {track?.truncated && <p className="muted">Хамгийн сүүлийн 500 цэгийг харуулж байна.</p>}
    </section>
  );
}
