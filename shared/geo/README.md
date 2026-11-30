# `shared/geo/` — GeoJSON RFC 7946 Validation, MRPAMA Reprojection & Corridor Rules (v9.0)

## 1. Strict RFC 7946 Geometry Rules
- **CRS & Coordinate Order ([RFC 7946 §3.1.1, §4](https://datatracker.ietf.org/doc/html/rfc7946)):** Strictly WGS 84 (`EPSG:4326`) decimal degrees in **`[longitude, latitude, optional_elevation_m]`** order — NEVER `[lat, lon]`.
- **Forbidden Legacy Fields:** Reject any GeoJSON object containing the deprecated GeoJSON-2008 `"crs"` member.
- **Precision (§11.2):** Truncate/round coordinates to **6 decimal places** (`~10 cm` accuracy) before JCS canonicalization to prevent floating-point noise across platforms.
- **Linear Rings & Winding Order (§3.1.6):**
  - Minimum 4 positions per ring (`ring[0] == ring[-1]`).
  - **Exterior rings MUST be counterclockwise (CCW)** (positive signed shoelace area).
  - **Interior holes MUST be clockwise (CW)** (negative signed shoelace area).

## 2. MRPAMA (`cmcs.mrpam.gov.mn`) ArcGIS Ingestion Pipeline
- Mongolia's MRPAM cadastre ArcGIS layer uses ESRI shapefile conventions (**clockwise exterior rings**) and may return UTM Zones 46N–50N or Pulkovo 1942 coordinates.
- **Ingestion Steps:**
  1. Inspect `spatialReference.wkid`; reproject to `EPSG:4326` (WGS 84) using `proj` / `pyproj`.
  2. Compute signed ring area; if exterior ring is CW, reverse coordinate order to CCW.
  3. Validate non-self-intersection (`shapely.is_valid` / `geo::Validation` in Rust) before storing in `lots.concession_geojson`.

## 3. Point-in-Polygon & Corridor Enforcement
- **Omnogovi Reference Bounds:** Center `[104.25, 43.0]`, spanning `100.0°E–108.0°E`, `41.5°N–44.5°N`.
- **Dispatch Check:** `MINE_OPERATOR` Flutter GPS fix `(lon, lat)` is tested against `concession_geojson` (with configurable GPS `accuracy_m` buffer, e.g., `<= 100 m`). Outside-polygon dispatch flags an amber warning in `audit_logs` and Screen 18.
- **Haul Corridor Check:** `DRIVER` GPS checkpoints are evaluated against the route `LineString` corridor (Mine Gate → Weighbridge → Gashuunsukhait / Shiveekhuren / Zamyn-Uud) for MapLibre GL JS v6 visualization.
