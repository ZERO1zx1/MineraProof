import { cpSync, mkdirSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const manifest = require.resolve("pdfjs-dist/package.json");
const { version } = JSON.parse(readFileSync(manifest, "utf8"));
const source = dirname(manifest);
const target = fileURLToPath(new URL(`../public/pdfjs/${version}/`, import.meta.url));

mkdirSync(join(target, "wasm"), { recursive: true });
for (const folder of ["cmaps", "standard_fonts", "iccs"]) {
  cpSync(join(source, folder), join(target, folder), { recursive: true });
}
cpSync(join(source, "build", "pdf.worker.min.mjs"), join(target, "pdf.worker.min.mjs"));
cpSync(join(source, "LICENSE"), join(target, "LICENSE"));
for (const codec of ["jbig2", "openjpeg"]) {
  const name = `${codec}_nowasm_fallback.js`;
  cpSync(join(source, "wasm", name), join(target, "wasm", name));
  for (const prefix of ["LICENSE_", "LICENSE_PDFJS_"]) {
    const license = prefix + codec.toUpperCase();
    cpSync(join(source, "wasm", license), join(target, "wasm", license));
  }
}
