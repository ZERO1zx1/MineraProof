import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("SECURITY_ADMIN");
  return <RolePortal role="SECURITY_ADMIN" />;
}
