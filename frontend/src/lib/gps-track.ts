export type GpsPoint = {
  id: string;
  lat: number;
  lon: number;
  accuracy_m: number;
  recorded_at_utc: string;
};

const MAX_GAP_MS = 5 * 60_000;

export function gpsSegments(points: readonly GpsPoint[]): [number, number][][] {
  const segments: [number, number][][] = [];
  let merged: [number, number][] = [];
  let previous = Number.NEGATIVE_INFINITY;
  for (const point of points) {
    const ms = Date.parse(point.recorded_at_utc);
    if (!Number.isFinite(ms) || !Number.isFinite(point.lon) ||
        !Number.isFinite(point.lat) || Math.abs(point.lon) > 180 ||
        Math.abs(point.lat) > 90) continue;
    if (ms - previous > MAX_GAP_MS || ms < previous) {
      if (merged.length > 1) segments.push(merged);
      merged = [];
    }
    merged.push([point.lon, point.lat]);
    previous = ms;
  }
  if (merged.length > 1) segments.push(merged);
  return segments;
}
