import "server-only";

export function stageDemoEnabled() {
  return process.env.MINERAPROOF_WEB_DEMO === "1";
}
