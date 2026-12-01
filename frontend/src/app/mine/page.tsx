import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  const { user_id: userId } = await requireRole("MINE_OPERATOR");
  return <RolePortal userId={userId} role="MINE_OPERATOR" />;
}
