begin;

create or replace function public.notify_anchor_queue()
returns trigger language plpgsql set search_path = '' as $$
begin
  if new.state = 'QUEUED_FOR_ANCHOR'
     and (tg_op = 'INSERT' or old.state is distinct from new.state) then
    perform pg_catalog.pg_notify('anchor_queue', new.lot_id::text || ':' || new.rev_num::text);
  end if;
  return new;
end;
$$;

create trigger lot_revisions_anchor_notify
after insert or update of state on public.lot_revisions
for each row execute function public.notify_anchor_queue();

commit;
