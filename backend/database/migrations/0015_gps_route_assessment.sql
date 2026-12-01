-- Private, append-only route plans and positive assessments. Historical GPS
-- points and legacy milestones remain; only a current assessment clears export.
comment on column public.gps_checkpoints.inside_corridor is
  'Legacy name: indicates point-in-concession only, not a route assessment.';
create table public.gps_route_plans (
  id uuid primary key,
  lot_id uuid not null references public.lots(id),
  driver_user_id uuid not null references public.users(id),
  operator_user_id uuid not null references public.users(id),
  coordinates jsonb not null
    check (jsonb_typeof(coordinates) = 'array' and jsonb_array_length(coordinates) between 2 and 128),
  starts_at_utc timestamptz not null,
  ends_at_utc timestamptz not null,
  corridor_m integer not null check (corridor_m between 150 and 2000),
  max_gap_seconds integer not null check (max_gap_seconds between 30 and 300),
  plan_sha256 char(64) not null check (plan_sha256 ~ '^[0-9a-f]{64}$'),
  signed_payload jsonb not null,
  route_sig text not null,
  created_at timestamptz not null default now(),
  check (ends_at_utc > starts_at_utc and ends_at_utc <= starts_at_utc + interval '72 hours'),
  check (created_at <= starts_at_utc),
  unique (lot_id, id)
);
alter table public.lots add column gps_route_plan_id uuid,
  add constraint lots_gps_route_plan_fk
    foreign key (id, gps_route_plan_id) references public.gps_route_plans(lot_id, id);

create table public.gps_route_assessments (
  route_plan_id uuid not null references public.gps_route_plans(id),
  assessed_by uuid not null references public.users(id),
  assessed_at timestamptz not null default now(),
  checkpoint_count integer not null check (checkpoint_count between 3 and 30000),
  assessment_sha256 char(64) primary key check (assessment_sha256 ~ '^[0-9a-f]{64}$')
);

alter table public.gps_route_plans enable row level security;
alter table public.gps_route_assessments enable row level security;
revoke all on public.gps_route_plans, public.gps_route_assessments from public, anon, authenticated;

create trigger gps_route_plans_immutable before update or delete on public.gps_route_plans
for each row execute function public.reject_immutable_mutation();
create trigger gps_route_plans_no_truncate before truncate on public.gps_route_plans
for each statement execute function public.reject_immutable_mutation();
create trigger gps_route_assessments_immutable before update or delete on public.gps_route_assessments
for each row execute function public.reject_immutable_mutation();
create trigger gps_route_assessments_no_truncate before truncate on public.gps_route_assessments
for each statement execute function public.reject_immutable_mutation();

create index gps_route_assessments_plan_idx on public.gps_route_assessments(route_plan_id);
create index gps_checkpoints_route_window_idx
  on public.gps_checkpoints(lot_id, driver_user_id, recorded_at_utc, id)
  where payload_sha256 is not null;
