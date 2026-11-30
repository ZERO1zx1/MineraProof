import { RolePortal } from "@/components/role-portal";
import { requireRole } from "@/lib/session";
export default async function Page() {
  await requireRole("ENERGY_PROVIDER");
  return <RolePortal role="ENERGY_PROVIDER" />;
}
