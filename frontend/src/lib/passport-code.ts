const PASSPORT_CODE = /^(?:MN-[A-Z]{2}-\d{4}-\d{4}|MV-\d{4,18})$/;

export function passportCode(input: unknown): string | null {
  if (typeof input !== "string") return null;
  const code = input.trim().toUpperCase();
  return PASSPORT_CODE.test(code) ? code : null;
}
