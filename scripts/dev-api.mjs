import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { parseEnv } from "node:util";

const root = new URL("../", import.meta.url);
let localSettings = {};
try {
  localSettings = parseEnv(readFileSync(new URL(".env", root), "utf8"));
} catch (error) {
  if (error.code !== "ENOENT") throw error;
}

const defaultMode = Object.keys(localSettings).length || process.env.DATABASE_URL ? "production" : "demo";
const env = {
  APP_MODE: defaultMode,
  ...localSettings,
  API_BIND: "127.0.0.1:8080",
  DOC_PARSER_URL: "http://127.0.0.1:8090",
  AI_ASSISTANT_URL: "http://127.0.0.1:8091",
  ...process.env,
};

if (!env.DATABASE_URL && env.APP_MODE !== "demo") {
  if (!env.POSTGRES_PASSWORD) {
    console.error("Run ./mineraproof env and start local PostgreSQL, or export DATABASE_URL and the API secrets.");
    process.exit(1);
  }
  const database = new URL("postgresql://mineraproof@127.0.0.1:54322/mineraproof");
  database.password = env.POSTGRES_PASSWORD;
  env.DATABASE_URL = database.href;
}

const api = spawn("cargo", ["run", "-p", "mineraproof-api-gateway"], {
  cwd: root,
  env,
  stdio: "inherit",
});
api.on("error", () => {
  console.error("Could not start Cargo.");
  process.exitCode = 1;
});
api.on("exit", (code, signal) => {
  process.exitCode = code ?? (signal === "SIGINT" ? 130 : 1);
});
