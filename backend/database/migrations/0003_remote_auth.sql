begin;

alter table public.remote_auth_sessions add column handshake_hash char(64);
alter table public.remote_auth_sessions add column approved_user_id uuid references public.users(id);
alter table public.remote_auth_sessions add column ticket_hash char(64);
alter table public.remote_auth_sessions add column ticket_ciphertext bytea;
alter table public.remote_auth_sessions add column mobile_sig text;

create index remote_auth_expiry_idx on public.remote_auth_sessions(expires_at) where consumed_at is null;
create index otp_target_rate_idx on public.otp_challenges(target_hash, expires_at);

commit;
