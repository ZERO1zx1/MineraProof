import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("CUSTOMS_BUYER");
  return <RolePortal role="CUSTOMS_BUYER" />;
}
