import { nativeApiFetch, normalizeApiOrigin } from "./api-client.mjs";
import { LngLatBounds, Map as MapLibreMap, NavigationControl, setWorkerUrl } from "./maplibre/maplibre-gl.mjs";

setWorkerUrl(new URL("./maplibre/maplibre-gl-worker.mjs", import.meta.url).href);
const form = document.querySelector("#concession-lookup");
const container = document.querySelector("#concession-map");
const status = document.querySelector("#concession-status");
let map;

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  const button = form.querySelector("button");
  button.disabled = true;
  status.textContent = "";
  map?.remove();
  map = undefined;
  container.hidden = true;
  try {
    const lot = form.querySelector("input").value.trim();
    const base = normalizeApiOrigin(document.querySelector("#api").value);
    const response = await nativeApiFetch(
      (url, options) => window.__TAURI__.http.fetch(url, options),
      base, `/api/v1/public/passport/${encodeURIComponent(lot)}`,
    );
    if (!response.ok) throw new Error("Багц олдсонгүй. Код болон серверийн хаягийг шалгана уу.");
    const passport = await response.json();
    const polygon = passport.concessionGeoJson;
    const points = polygon?.type === "Polygon" ? polygon.coordinates.flat()
      : polygon?.type === "MultiPolygon" ? polygon.coordinates.flat(2) : [];
    if (!points.length) throw new Error("Энэ багцад талбайн зураг алга.");
    const bounds = points.reduce((acc, point) => acc.extend(point), new LngLatBounds());
    container.hidden = false;
    map = new MapLibreMap({
      container, bounds, fitBoundsOptions: { padding: 32, maxZoom: 14 },
      style: {
        version: 8,
        sources: { concession: { type: "geojson", data: { type: "Feature", geometry: polygon, properties: {} } } },
        layers: [
          { id: "ground", type: "background", paint: { "background-color": "#151e2d" } },
          { id: "area", type: "fill", source: "concession", paint: { "fill-color": "#f59e0b", "fill-opacity": 0.26 } },
          { id: "edge", type: "line", source: "concession", paint: { "line-color": "#fbbf24", "line-width": 2 } },
        ],
      },
      attributionControl: false,
    });
    map.addControl(new NavigationControl(), "top-right");
    map.on("error", () => { status.textContent = "Газрын зургийг зурахад алдаа гарлаа."; });
    status.textContent = `${passport.lotCode}${passport.isSynthetic ? " · Синтетик өгөгдөл" : ""}`;
  } catch (error) {
    container.hidden = true;
    status.textContent = error instanceof Error ? error.message : "Сервертэй холбогдож чадсангүй.";
  } finally {
    button.disabled = false;
  }
});
