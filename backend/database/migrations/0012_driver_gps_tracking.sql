-- Coordinates are private and must only pass through the placement checks
-- and device signature verification in the API gateway.
drop policy if exists gps_assigned_read on public.gps_checkpoints;
drop policy if exists gps_assigned_insert on public.gps_checkpoints;
revoke all on public.gps_checkpoints from public, anon, authenticated;

-- Leave historical rows intact. New rows have a deterministic signed-payload
-- digest so acknowledged-but-lost responses can be retried safely.
alter table public.gps_checkpoints add column payload_sha256 text
  check (payload_sha256 is null or payload_sha256 ~ '^[0-9a-f]{64}$');
create unique index gps_checkpoints_signed_payload_idx
  on public.gps_checkpoints(lot_id, driver_user_id, payload_sha256)
  where payload_sha256 is not null;

-- Keep the original precision so the issued signature matches the stored
-- normalized JSON and the map can display the measured accuracy.
alter table public.gps_checkpoints alter column accuracy_m type double precision;
