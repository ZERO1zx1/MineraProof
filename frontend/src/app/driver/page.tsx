import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("DRIVER");
  return <RolePortal role="DRIVER" />;
}
