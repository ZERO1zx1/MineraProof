begin;

create table public.weighbridge_events (
  id uuid primary key default gen_random_uuid(),
  batch_id uuid not null,
  lot_id uuid not null references public.lots(id) on delete restrict,
  org_id uuid not null references public.organizations(id) on delete restrict,
  submitted_by uuid not null references public.users(id) on delete restrict,
  ticket_no text not null check (length(ticket_no) between 1 and 64),
  truck_plate text not null check (length(truck_plate) between 4 and 16),
  gross_kg text not null,
  tare_kg text not null,
  net_kg text not null,
  weighed_at_utc timestamptz not null,
  mv_license text not null check (mv_license ~ '^MV-[0-9]{4,}$'),
  source_jcs_sha256 char(64) not null check (source_jcs_sha256 ~ '^[0-9a-f]{64}$'),
  created_at timestamptz not null default now(),
  unique (org_id, ticket_no, weighed_at_utc)
);

create index weighbridge_events_lot_time_idx on public.weighbridge_events(lot_id, weighed_at_utc desc);
create index weighbridge_events_submitted_by_idx on public.weighbridge_events(submitted_by, created_at desc);
create index weighbridge_events_batch_idx on public.weighbridge_events(batch_id);

alter table public.weighbridge_events enable row level security;
revoke all on public.weighbridge_events from anon, authenticated;

commit;
