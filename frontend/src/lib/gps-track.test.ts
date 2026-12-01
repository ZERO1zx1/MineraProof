import { describe, expect, it } from "vitest";
import { gpsSegments, type GpsPoint } from "./gps-track";

const point = (minute: number, lon: number): GpsPoint => ({
  id: String(minute), lon, lat: 43, accuracy_m: 10,
  recorded_at_utc: `2026-12-01T00:${String(minute).padStart(2, "0")}:00Z`,
});

describe("driver track rendering", () => {
  it("orders coordinates as longitude, latitude and does not bridge gaps", () => {
    expect(gpsSegments([point(0, 104), point(1, 105), point(8, 106), point(9, 107)]))
      .toEqual([[[104, 43], [105, 43]], [[106, 43], [107, 43]]]);
  });
  it("does not invent a track when only one point has been synced", () => {
    expect(gpsSegments([point(0, 104)])).toEqual([]);
  });
});
