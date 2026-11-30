begin;

-- SECURITY DEFINER routines are internal API primitives, not Data API RPCs.
-- PostgreSQL grants function execution to PUBLIC by default, so revoke it
-- explicitly even though table RLS is also enabled.
revoke execute on function public.append_audit_log(text,uuid,text,text,uuid,integer,text,char(64),boolean)
  from public, anon, authenticated;
revoke execute on function public.bootstrap_first_admin(text,text,text,text,text)
  from public, anon, authenticated;
revoke execute on function public.reject_immutable_mutation()
  from public, anon, authenticated;
revoke execute on function public.notify_anchor_queue()
  from public, anon, authenticated;

-- Backend-only tables remain unreachable if a project's Data API exposure
-- settings include newly-created public tables.
alter table public.org_key_history enable row level security;
alter table public.audit_logs enable row level security;
alter table public.sync_idempotency enable row level security;
alter table public.sync_conflicts enable row level security;
alter table public.otp_challenges enable row level security;
alter table public.remote_auth_sessions enable row level security;

revoke all on public.audit_logs, public.org_key_history, public.sync_idempotency,
  public.sync_conflicts, public.otp_challenges, public.remote_auth_sessions,
  public.user_device_keys
from anon, authenticated;

-- Foreign-key and hot-path indexes. PostgreSQL does not create indexes for the
-- referencing side of a foreign key.
create index if not exists org_key_history_org_id_idx on public.org_key_history(org_id);
create index if not exists users_org_id_idx on public.users(org_id);
create index if not exists user_roles_assigned_by_idx on public.user_roles(assigned_by)
  where assigned_by is not null;
create index if not exists lots_org_id_idx on public.lots(org_id);
create index if not exists lots_driver_user_id_idx on public.lots(driver_user_id)
  where driver_user_id is not null;
create index if not exists lot_revisions_lot_id_idx on public.lot_revisions(lot_id, rev_num desc);
create index if not exists gps_checkpoints_lot_recorded_idx on public.gps_checkpoints(lot_id, recorded_at_utc desc);
create index if not exists gps_checkpoints_driver_idx on public.gps_checkpoints(driver_user_id, recorded_at_utc desc);
create index if not exists sync_conflicts_unresolved_idx on public.sync_conflicts(lot_id, id)
  where resolved_at is null;
create index if not exists sync_conflicts_resolved_by_idx on public.sync_conflicts(resolved_by)
  where resolved_by is not null;
create index if not exists otp_challenges_user_id_idx on public.otp_challenges(user_id)
  where user_id is not null;
create index if not exists remote_auth_approved_user_idx on public.remote_auth_sessions(approved_user_id)
  where approved_user_id is not null;
create index if not exists lot_contracts_seller_org_idx on public.lot_contracts(seller_org_id);
create index if not exists lot_contracts_buyer_org_idx on public.lot_contracts(buyer_org_id);
create index if not exists contract_milestones_contract_idx on public.contract_milestones(contract_id);
create index if not exists contract_milestones_lot_idx on public.contract_milestones(lot_id);
create index if not exists contract_milestones_assigned_user_idx on public.contract_milestones(assigned_user_id)
  where assigned_user_id is not null;
create index if not exists export_decisions_lot_idx on public.export_decisions(lot_id, created_at desc);
create index if not exists export_decisions_buyer_idx on public.export_decisions(buyer_user_id, created_at desc);
create index if not exists refresh_tokens_active_user_idx on public.refresh_tokens(user_id, expires_at)
  where consumed_at is null and revoked_at is null;
create index if not exists assay_drafts_created_by_idx on public.assay_drafts(created_by, created_at desc);
create index if not exists lot_messages_sender_user_idx on public.lot_messages(sender_user_id, created_at desc);

commit;
