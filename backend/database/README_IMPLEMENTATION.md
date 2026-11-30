# Database implementation

The API applies every file in `migrations/` exactly once through `sqlx` when it connects to an empty PostgreSQL 15+ / Supabase project. Do not also mount this directory into PostgreSQL's `/docker-entrypoint-initdb.d`; having two migration owners causes duplicate DDL. The migrations create the domain tables, append-only guards, transaction-scoped advisory-lock audit append function, first-admin bootstrap RPC, security-invoker views, and role-scoped RLS policies.

Production must set `app.bootstrap_token` only on the direct server connection before the one-time bootstrap call. Do not expose it through client PostgREST settings.
