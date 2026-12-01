"use client";

import { useEffect, useState, type ReactNode } from "react";

/** A live registry response is no longer a current status after disconnect. */
export function PublicFreshness({ children }: { children: ReactNode }) {
  const [stale, setStale] = useState(false);
  useEffect(() => {
    const invalidate = () => setStale(true);
    if (!navigator.onLine) invalidate();
    window.addEventListener("offline", invalidate);
    return () => window.removeEventListener("offline", invalidate);
  }, []);
  return stale ? (
    <p className="banner warning" role="status">Холболт тасарсан. Хүчинтэй эсэхийг одоо батлахгүй. Холбогдсоныхоо дараа хуудсыг шинэчилнэ үү.</p>
  ) : children;
}
