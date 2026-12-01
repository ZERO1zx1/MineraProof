"use client";

import { useEffect, useRef, useState } from "react";
import { LngLatBounds, Map as MapLibreMap } from "maplibre-gl";
import type { GeoJsonPolygon } from "@/types/passport";

export function ConcessionMap({ polygon }: { polygon: GeoJsonPolygon }) {
  const container = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"loading" | "ready" | "unavailable">("loading");

  useEffect(() => {
    let instance: MapLibreMap | undefined;
    let active = true;
    const unavailable = () => { if (active) setState("unavailable"); };
    const initialize = window.setTimeout(() => {
      if (!container.current || !active) return;
      try {
        const points = (polygon.type === "Polygon" ? polygon.coordinates.flat() : polygon.coordinates.flat(2))
          .filter(([lon, lat]) => Number.isFinite(lon) && Number.isFinite(lat) && Math.abs(lon) <= 180 && Math.abs(lat) <= 90);
        if (points.length < 4) return unavailable();
        const bounds = new LngLatBounds();
        for (const [lon, lat] of points) bounds.extend([lon, lat]);
        instance = new MapLibreMap({
          container: container.current, attributionControl: false,
          style: { version: 8, sources: {}, layers: [
            { id: "background", type: "background", paint: { "background-color": "#09111d" } },
          ] },
          bounds, fitBoundsOptions: { padding: 42, maxZoom: 12 },
        });
        instance.on("webglcontextlost", unavailable);
        instance.on("error", unavailable);
        instance.on("load", () => {
          if (!active || !instance) return;
          try {
            instance.addSource("concession", {
              type: "geojson", data: { type: "Feature", geometry: polygon, properties: {} },
            });
            instance.addLayer({
              id: "concession-fill", type: "fill", source: "concession",
              paint: { "fill-color": "#f59e0b", "fill-opacity": 0.24 },
            });
            instance.addLayer({
              id: "concession-line", type: "line", source: "concession",
              paint: { "line-color": "#fbbf24", "line-width": 3 },
            });
            setState("ready");
          } catch {
            unavailable();
          }
        });
      } catch {
        unavailable();
      }
    }, 0);
    return () => {
      active = false;
      window.clearTimeout(initialize);
      instance?.remove();
    };
  }, [polygon]);

  return (
    <section className="panel map-panel" aria-label="Тусгай зөвшөөрлийн талбайн зураг">
      <span className="eyebrow">ЛИЦЕНЗИЙН ТАЛБАЙ</span>
      <div ref={container} className="concession-map" hidden={state === "unavailable"} />
      {state === "loading" && <p role="status">Талбайн зураг ачаалж байна…</p>}
      {state === "unavailable" && <p className="banner warning" role="status">Талбайн зургийг харуулах боломжгүй. Паспортын мэдээлэл болон PDF шалгагчийг ашиглаж болно.</p>}
      <p className="muted">Тусгай зөвшөөрлийн талбайг харуулна. Жолоочийн байршлыг харуулахгүй.</p>
    </section>
  );
}
