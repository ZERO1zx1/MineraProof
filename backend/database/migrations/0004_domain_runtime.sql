begin;

create table public.assay_drafts (
  id uuid primary key default gen_random_uuid(),
  lot_id uuid not null references public.lots(id),
  created_by uuid not null references public.users(id),
  pdf_sha256 char(64) not null check (pdf_sha256 ~ '^[0-9a-f]{64}$'),
  approved_json_sha256 char(64) not null check (approved_json_sha256 ~ '^[0-9a-f]{64}$'),
  extracted_fields jsonb not null default '[]'::jsonb,
  box_2d jsonb not null default '[]'::jsonb,
  consumed_at timestamptz,
  created_at timestamptz not null default now()
);

alter table public.lot_messages
  add column attachment_sha256 char(64)
    check (attachment_sha256 is null or attachment_sha256 ~ '^[0-9a-f]{64}$'),
  add column client_idempotency_key uuid unique;

create index assay_drafts_lot_created_idx on public.assay_drafts(lot_id, created_at desc);
create index audit_logs_lot_seq_idx on public.audit_logs(lot_id, seq);
create index lot_revisions_created_idx on public.lot_revisions(created_at, lot_id, rev_num);

create trigger lot_messages_no_update_delete
before update or delete on public.lot_messages
for each row execute function public.reject_immutable_mutation();
create trigger lot_messages_no_truncate
before truncate on public.lot_messages
for each statement execute function public.reject_immutable_mutation();

alter table public.assay_drafts enable row level security;
create policy assay_drafts_creator_or_admin_read on public.assay_drafts
for select to authenticated using (
  created_by = (select auth.uid())
  or (select auth.jwt()->>'role') = 'SECURITY_ADMIN'
);

revoke update, delete, truncate on public.assay_drafts, public.lot_messages from anon, authenticated;

commit;
