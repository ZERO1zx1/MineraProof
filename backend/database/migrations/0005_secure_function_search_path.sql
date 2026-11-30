begin;

create or replace function public.append_audit_log(
  p_chain_id text,
  p_actor_id uuid,
  p_role text,
  p_event_type text,
  p_lot_id uuid,
  p_rev_num integer,
  p_source_client text,
  p_payload_jcs_sha256 char(64),
  p_sig_valid boolean
) returns public.audit_logs
language plpgsql security definer set search_path = '' as $$
declare
  v_prev_hash char(64);
  v_seq bigint;
  v_created_at timestamptz := clock_timestamp();
  v_curr_hash char(64);
  v_row public.audit_logs;
begin
  perform pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('audit_chain:' || p_chain_id));
  select a.curr_hash, a.seq + 1 into v_prev_hash, v_seq
  from public.audit_logs a where a.chain_id = p_chain_id order by a.seq desc limit 1;
  v_prev_hash := coalesce(v_prev_hash, repeat('0', 64));
  v_seq := coalesce(v_seq, 1);
  v_curr_hash := encode(public.digest(v_prev_hash || v_seq::text || v_created_at::text || coalesce(p_actor_id::text, '') || p_event_type || p_payload_jcs_sha256, 'sha256'), 'hex');
  insert into public.audit_logs (
    chain_id, seq, created_at, actor_id, role, event_type, lot_id, rev_num,
    source_client, prev_hash, curr_hash, payload_jcs_sha256, sig_valid
  ) values (
    p_chain_id, v_seq, v_created_at, p_actor_id, p_role, p_event_type, p_lot_id, p_rev_num,
    p_source_client, v_prev_hash, v_curr_hash, p_payload_jcs_sha256, p_sig_valid
  ) returning * into v_row;
  return v_row;
end;
$$;

create or replace function public.bootstrap_first_admin(
  p_token text,
  p_email text,
  p_phone text,
  p_password_phc text,
  p_full_name text
) returns uuid
language plpgsql security definer set search_path = '' as $$
declare
  v_expected text := current_setting('app.bootstrap_token', true);
  v_user_id uuid;
begin
  perform pg_catalog.pg_advisory_xact_lock(pg_catalog.hashtext('bootstrap_first_admin'));
  if exists (select 1 from public.user_roles where role = 'SECURITY_ADMIN') then
    raise exception 'ALREADY_BOOTSTRAPPED' using errcode = '42501';
  end if;
  if v_expected is null or encode(public.digest(p_token, 'sha256'), 'hex') <> encode(public.digest(v_expected, 'sha256'), 'hex') then
    raise exception 'INVALID_BOOTSTRAP_TOKEN' using errcode = '28000';
  end if;
  insert into public.users (email, phone_e164, password_phc, full_name)
  values (p_email, p_phone, p_password_phc, p_full_name) returning id into v_user_id;
  insert into public.user_roles (user_id, role, assigned_by) values (v_user_id, 'SECURITY_ADMIN', v_user_id);
  perform public.append_audit_log('security', v_user_id, 'SECURITY_ADMIN', 'FIRST_ADMIN_BOOTSTRAPPED', null, null, 'SYSTEM', encode(public.digest(v_user_id::text, 'sha256'), 'hex')::char(64), true);
  return v_user_id;
end;
$$;

commit;
