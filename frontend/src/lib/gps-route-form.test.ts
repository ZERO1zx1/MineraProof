import { describe, expect, it } from "vitest";
import { gpsRouteWindow, parseRouteCoordinates } from "./gps-route-form";

describe("planned GPS route form", () => {
  it("parses finite bounded longitude,latitude pairs", () => {
    expect(parseRouteCoordinates("106.9, 47.9\r\n107, 47.95")).toEqual([[106.9, 47.9], [107, 47.95]]);
    expect(parseRouteCoordinates("106,47\n181,90")).toBeNull();
    expect(parseRouteCoordinates("106,47\n,49")).toBeNull();
    expect(parseRouteCoordinates("106,47\n107,48,12")).toBeNull();
    expect(parseRouteCoordinates("106,47")).toBeNull();
  });

  it("converts explicit Ulaanbaatar local time to UTC and rejects invalid windows", () => {
    const now = Date.parse("2026-12-01T00:00:00Z");
    expect(gpsRouteWindow("2026-12-01T09:00", "2026-12-01T10:10", now))
      .toEqual({ starts_at_utc: "2026-12-01T01:00:00.000Z", ends_at_utc: "2026-12-01T02:10:00.000Z" });
    expect(gpsRouteWindow("2026-12-01T07:00", "2026-12-01T10:00", now)).toBeNull();
    expect(gpsRouteWindow("2026-12-01T09:00", "2026-12-04T09:01", now)).toBeNull();
    expect(gpsRouteWindow("2026-12-01T09:00", "2026-12-01T09:00", now)).toBeNull();
  });
});
