-- Physical custody is attested by signed handoff events, not inferred from a PDF.
-- Existing reports deliberately retain a NULL acceptance link.
create table public.lot_samples (
  lot_id uuid not null references public.lots(id) on delete restrict,
  sample_code text not null check (sample_code ~ '^[A-Z0-9][A-Z0-9._-]{0,79}$'),
  seal_code text not null check (seal_code ~ '^[A-Z0-9][A-Z0-9._-]{0,79}$'),
  primary key (lot_id, sample_code),
  unique (lot_id, seal_code)
);

create table public.sample_custody_events (
  lot_id uuid not null,
  sample_code text not null,
  seq integer not null check (seq > 0),
  event text not null check (event in (
    'SAMPLE_REGISTERED', 'SAMPLE_TRANSFER_OFFERED', 'SAMPLE_TRANSFER_ACCEPTED', 'SAMPLE_TRANSFER_CANCELLED'
  )),
  actor_user_id uuid not null references public.users(id) on delete restrict,
  to_user_id uuid references public.users(id) on delete restrict,
  offer_id uuid,
  actor_pubkey_ed25519 text not null,
  signature text not null,
  payload_sha256 char(64) not null check (payload_sha256 ~ '^[0-9a-f]{64}$'),
  created_at timestamptz not null default now(),
  primary key (lot_id, sample_code, seq),
  unique (lot_id, sample_code, seq, event),
  foreign key (lot_id, sample_code) references public.lot_samples(lot_id, sample_code) on delete restrict,
  check (
    (event = 'SAMPLE_REGISTERED' and seq = 1 and to_user_id is null and offer_id is null)
    or (event <> 'SAMPLE_REGISTERED' and seq > 1 and to_user_id is not null and offer_id is not null)
  ),
  check (event <> 'SAMPLE_TRANSFER_ACCEPTED' or actor_user_id = to_user_id)
);

create unique index sample_custody_offer_once
  on public.sample_custody_events(lot_id,sample_code,offer_id)
  where event = 'SAMPLE_TRANSFER_OFFERED';
create unique index sample_custody_resolve_once
  on public.sample_custody_events(lot_id,sample_code,offer_id)
  where event in ('SAMPLE_TRANSFER_ACCEPTED','SAMPLE_TRANSFER_CANCELLED');

create view public.lot_sample_custody with (security_invoker = true) as
select s.lot_id, s.sample_code, s.seal_code,
       h.actor_user_id as holder_user_id,
       h.seq as holder_seq,
       h.event as holder_event,
       e.seq as last_seq,
       case when e.event='SAMPLE_TRANSFER_OFFERED' then e.offer_id end as pending_offer_id,
       case when e.event='SAMPLE_TRANSFER_OFFERED' then e.to_user_id end as pending_to_user_id
from public.lot_samples s
join lateral (
  select x.actor_user_id,x.seq,x.event
  from public.sample_custody_events x where x.lot_id=s.lot_id and x.sample_code=s.sample_code
    and x.event in ('SAMPLE_REGISTERED','SAMPLE_TRANSFER_ACCEPTED')
  order by x.seq desc limit 1
) h on true
join lateral (
  select x.seq,x.event,x.offer_id,x.to_user_id
  from public.sample_custody_events x where x.lot_id=s.lot_id and x.sample_code=s.sample_code
  order by x.seq desc limit 1
) e on true;

alter table public.lot_samples enable row level security;
alter table public.sample_custody_events enable row level security;
revoke all on public.lot_samples, public.sample_custody_events, public.lot_sample_custody
  from public, anon, authenticated;

create trigger lot_samples_no_update_delete
before update or delete on public.lot_samples
for each row execute function public.reject_immutable_mutation();
create trigger lot_samples_no_truncate
before truncate on public.lot_samples
for each statement execute function public.reject_immutable_mutation();
create trigger sample_custody_events_no_update_delete
before update or delete on public.sample_custody_events
for each row execute function public.reject_immutable_mutation();
create trigger sample_custody_events_no_truncate
before truncate on public.sample_custody_events
for each statement execute function public.reject_immutable_mutation();

alter table public.lot_assay_reports
  add column custody_acceptance_seq integer,
  add column custody_acceptance_event text generated always as ('SAMPLE_TRANSFER_ACCEPTED'::text) stored,
  add constraint assay_report_custody_acceptance_fk
    foreign key (lot_id, sample_code, custody_acceptance_seq, custody_acceptance_event)
    references public.sample_custody_events(lot_id,sample_code,seq,event) on delete restrict;
