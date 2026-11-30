# `fixtures/geojson-gobi/` — Deterministic Omnogovi GeoJSON Test Fixtures (`is_synthetic: true` · v9.0)

## 1. Strict Isolation Rule
Every file in `fixtures/` carries `"is_synthetic": true` and is **NEVER** seeded into production databases. Used strictly by automated unit/integration tests (`tests/`) and isolated QA runs.

## 2. Fixture Files Specification
1. **`concession_mv_synthetic.geojson`** (Valid RFC 7946 CCW Polygon):
   - `"type": "Feature"`, `"properties": { "mv_license": "MV-000000-SYN", "province": "Omnogovi", "is_synthetic": true }`
   - `"geometry"`: `Polygon` centered at `[106.756300, 43.011200]` (`[lon, lat]`, 6 decimals, 5-point closed CCW ring where `ring[0] == ring[4]`).
2. **`concession_cw_invalid.geojson`** (Negative Winding-Order Test):
   - Identical vertices in **clockwise (CW)** order (simulating raw MRPAMA ESRI ArcGIS export). Verifies that `shared/geo/` validator rejects raw CW input and auto-rewinder converts to valid CCW.
3. **`corridor_gashuunsukhait_synthetic.geojson`** (Haul Route & Checkpoints):
   - `FeatureCollection` containing 1 `LineString` (Mine Gate `[106.756300, 43.011200]` → Weighbridge `[106.782000, 42.850000]` → Gashuunsukhait Border `[105.786000, 42.548000]`) + 3 `Point` checkpoint features for `DRIVER` GPS & MapLibre GL JS v6 tests.
4. **`outside_polygon_gps.json`** (Negative Geofence Test):
   - Coordinate `[104.000000, 44.100000]` outside `MV-000000-SYN` to verify dispatch geofence amber/red alert trigger.
