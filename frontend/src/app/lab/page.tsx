import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("LAB_AUDITOR");
  return <RolePortal role="LAB_AUDITOR" />;
}
