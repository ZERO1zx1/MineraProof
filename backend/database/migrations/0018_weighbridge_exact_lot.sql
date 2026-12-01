-- Each new import is pinned to one immutable lot UUID and records an
-- operator-scoped receipt. Existing evidence and source hashes are left intact.
create unique index lots_weighbridge_identity_idx on public.lots(id,org_id,mv_license);

alter table public.weighbridge_events add constraint weighbridge_events_exact_lot_fk
  foreign key (lot_id,org_id,mv_license)
  references public.lots(id,org_id,mv_license) on delete restrict not valid;

create table public.weighbridge_import_batches (
  submitted_by uuid not null references public.users(id) on delete restrict,
  batch_id uuid not null,
  lot_id uuid not null,
  org_id uuid not null,
  mv_license text not null,
  batch_jcs_sha256 char(64) not null check (batch_jcs_sha256 ~ '^[0-9a-f]{64}$'),
  imported integer not null check (imported between 0 and 5000),
  duplicates integer not null check (duplicates between 0 and 5000),
  created_at timestamptz not null default now(),
  primary key (submitted_by,batch_id),
  foreign key (lot_id,org_id,mv_license)
    references public.lots(id,org_id,mv_license) on delete restrict,
  check (imported + duplicates between 1 and 5000)
);

alter table public.weighbridge_import_batches enable row level security;
revoke all on public.weighbridge_import_batches from public, anon, authenticated;
create trigger weighbridge_import_batches_immutable
before update or delete on public.weighbridge_import_batches
for each row execute function public.reject_immutable_mutation();
create trigger weighbridge_import_batches_no_truncate
before truncate on public.weighbridge_import_batches
for each statement execute function public.reject_immutable_mutation();
