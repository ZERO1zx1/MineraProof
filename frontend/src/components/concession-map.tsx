"use client";

import { useEffect, useRef } from "react";
import {
  LngLatBounds,
  LngLatBoundsLike,
  Map as MapLibreMap,
} from "maplibre-gl";
import type { GeoJsonPolygon } from "@/types/passport";

export function ConcessionMap({ polygon }: { polygon: GeoJsonPolygon }) {
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);

  useEffect(() => {
    if (!container.current || map.current) return;
    const points =
      polygon.type === "Polygon"
        ? polygon.coordinates.flat()
        : polygon.coordinates.flat(2);
    if (points.length < 4) return;
    const bounds = points.reduce(
      (current, point) => current.extend([point[0], point[1]]),
      new LngLatBounds(
        [points[0][0], points[0][1]],
        [points[0][0], points[0][1]],
      ),
    );
    const instance = new MapLibreMap({
      container: container.current,
      attributionControl: false,
      style: {
        version: 8,
        sources: {},
        layers: [
          {
            id: "background",
            type: "background",
            paint: { "background-color": "#09111d" },
          },
        ],
      },
      bounds: bounds as LngLatBoundsLike,
      fitBoundsOptions: { padding: 42, maxZoom: 12 },
    });
    instance.on("load", () => {
      instance.addSource("concession", {
        type: "geojson",
        data: { type: "Feature", geometry: polygon, properties: {} },
      });
      instance.addLayer({
        id: "concession-fill",
        type: "fill",
        source: "concession",
        paint: { "fill-color": "#f59e0b", "fill-opacity": 0.24 },
      });
      instance.addLayer({
        id: "concession-line",
        type: "line",
        source: "concession",
        paint: { "line-color": "#fbbf24", "line-width": 3 },
      });
    });
    map.current = instance;
    return () => {
      instance.remove();
      map.current = null;
    };
  }, [polygon]);

  return (
    <section className="panel map-panel" aria-label="MRPAM concession polygon">
      <span className="eyebrow">MRPAM CONCESSION</span>
      <div ref={container} className="concession-map" />
      <p className="muted">
        Registry-д хадгалсан WGS84 polygon. Нийтийн зураглал нь жолоочийн
        байршил харуулахгүй.
      </p>
    </section>
  );
}
