export function parseRouteCoordinates(value: string): [number, number][] | null {
  const rows = value.trim().split(/\r?\n/);
  if (rows.length < 2 || rows.length > 128) return null;
  const points: [number, number][] = [];
  const numeric = /^-?\d{1,3}(?:\.\d{1,12})?$/;
  for (const row of rows) {
    const parts = row.split(",").map((part) => part.trim());
    if (parts.length !== 2 || !parts.every((part) => numeric.test(part))) return null;
    const [lon, lat] = parts.map(Number);
    if (Math.abs(lon) > 180 || Math.abs(lat) > 90) return null;
    points.push([lon, lat]);
  }
  return points;
}

export function gpsRouteWindow(start: string, end: string, now = Date.now()) {
  // datetime-local is labeled as Ulaanbaatar, regardless of the browser time zone.
  const pattern = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/;
  if (!pattern.test(start) || !pattern.test(end)) return null;
  const starts = Date.parse(start + ":00+08:00");
  const ends = Date.parse(end + ":00+08:00");
  if (!Number.isFinite(starts) || !Number.isFinite(ends) ||
    starts <= now || ends <= starts || ends - starts > 72 * 3600_000) return null;
  return { starts_at_utc: new Date(starts).toISOString(), ends_at_utc: new Date(ends).toISOString() };
}
