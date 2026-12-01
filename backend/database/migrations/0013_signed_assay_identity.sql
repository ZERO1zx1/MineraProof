-- Derived from already signed assay fields; historic revisions are not backfilled.
create table public.lot_assay_reports (
  lot_id uuid not null,
  rev_num integer not null,
  sample_code text not null check (sample_code ~ '^[A-Z0-9][A-Z0-9._/-]{0,79}$'),
  report_no text not null check (report_no ~ '^[A-Z0-9][A-Z0-9._/-]{0,79}$'),
  supersedes_report_no text,
  primary key (lot_id, report_no),
  unique (lot_id, rev_num),
  unique (lot_id, sample_code, report_no),
  foreign key (lot_id, rev_num) references public.lot_revisions(lot_id, rev_num) on delete restrict,
  foreign key (lot_id, sample_code, supersedes_report_no)
    references public.lot_assay_reports(lot_id, sample_code, report_no) on delete restrict,
  check (supersedes_report_no is null or supersedes_report_no <> report_no)
);
alter table public.lot_assay_reports enable row level security;
revoke all on public.lot_assay_reports from public, anon, authenticated;

create trigger lot_assay_reports_no_update_delete
before update or delete on public.lot_assay_reports
for each row execute function public.reject_immutable_mutation();

create trigger lot_assay_reports_no_truncate
before truncate on public.lot_assay_reports
for each statement execute function public.reject_immutable_mutation();

-- New decisions retain exactly the approved revision and PDF commitments.
-- NULL version marks a legacy decision whose signature did not bind them.
alter table public.export_decisions
  add column signature_version smallint,
  add column decision_revision_sha256 char(64),
  add column decision_assay_sha256 char(64),
  add constraint export_decision_commitments_match_version check (
    (signature_version is null and decision_revision_sha256 is null and decision_assay_sha256 is null)
    or (signature_version is not null and signature_version = 2 and decision_revision_sha256 is not null
        and decision_revision_sha256 ~ '^[0-9a-f]{64}$'
        and decision_assay_sha256 is not null and decision_assay_sha256 ~ '^[0-9a-f]{64}$')
  );
