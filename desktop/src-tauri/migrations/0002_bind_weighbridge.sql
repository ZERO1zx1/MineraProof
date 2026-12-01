alter table weighbridge_outbox add column api_origin text;
alter table weighbridge_outbox add column lot_id text;
alter table weighbridge_outbox add column mv_license text;
alter table weighbridge_outbox add column owner_user_id text;
alter table weighbridge_outbox add column last_error text;

-- A v1 entry has neither a trusted origin nor exact lot identity.
-- Preserve bytes for local recovery, and never guess or re-send.
update weighbridge_outbox
set state='ERROR_NEEDS_ACTION', last_error='LOT_BINDING_REQUIRED'
where state <> 'SYNCED_SERVER';

create table if not exists weighbridge_lot_cache (
  api_origin text not null,
  lot_id text not null,
  owner_user_id text not null,
  lot_code text not null,
  mv_license text not null,
  verified_at_utc text not null,
  primary key (api_origin, lot_id, owner_user_id)
);

create index weighbridge_outbox_scope_idx
on weighbridge_outbox(api_origin, owner_user_id, state, created_at_utc);

create trigger weighbridge_bound_insert
before insert on weighbridge_outbox
when new.state <> 'QUEUED_LOCAL' or not exists (
  select 1 from weighbridge_lot_cache
  where api_origin=new.api_origin and lot_id=new.lot_id and owner_user_id=new.owner_user_id
    and mv_license=new.mv_license
)
begin
  select raise(abort, 'weighbridge outbox requires a verified origin, user and lot');
end;

create trigger weighbridge_bound_immutable
before update on weighbridge_outbox
when new.id is not old.id or new.payload_json is not old.payload_json
  or new.api_origin is not old.api_origin or new.lot_id is not old.lot_id
  or new.owner_user_id is not old.owner_user_id or new.mv_license is not old.mv_license
  or new.created_at_utc is not old.created_at_utc
  or (old.state = 'SYNCED_SERVER' and new.state <> 'SYNCED_SERVER')
  or (old.state = 'ERROR_NEEDS_ACTION' and new.state <> 'ERROR_NEEDS_ACTION')
begin
  select raise(abort, 'weighbridge outbox identity and terminal state are immutable');
end;
