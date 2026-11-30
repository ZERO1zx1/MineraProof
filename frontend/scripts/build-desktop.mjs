import { cpSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const maplibre = dirname(fileURLToPath(import.meta.resolve("maplibre-gl")));
const source = fileURLToPath(new URL("../desktop/", import.meta.url));
const target = fileURLToPath(new URL("../../desktop/dist/", import.meta.url));
const vendor = join(target, "maplibre");

cpSync(source, target, { recursive: true });
mkdirSync(vendor, { recursive: true });
for (const asset of ["maplibre-gl.mjs", "maplibre-gl.css", "maplibre-gl-worker.mjs", "maplibre-gl-shared.mjs"]) {
  cpSync(join(maplibre, asset), join(vendor, asset));
}
cpSync(join(maplibre, "..", "LICENSE.txt"), join(vendor, "LICENSE.txt"));
