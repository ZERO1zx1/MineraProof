import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  const { user_id: userId } = await requireRole("LAB_AUDITOR");
  return <RolePortal userId={userId} role="LAB_AUDITOR" />;
}
