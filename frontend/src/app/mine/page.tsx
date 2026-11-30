import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("MINE_OPERATOR");
  return <RolePortal role="MINE_OPERATOR" />;
}
