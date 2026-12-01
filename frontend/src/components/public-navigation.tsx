import type { ReactNode } from "react";

// Document navigation is intentional so the narrowly scoped fallback worker
// handles offline public pages; client-side RSC requests are never intercepted.
export function PublicNavigation({ href, children }: { href: string; children: ReactNode }) {
  return <a className="button secondary" href={href}>{children}</a>;
}
