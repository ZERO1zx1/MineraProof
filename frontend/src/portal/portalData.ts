import { useEffect, useReducer, useState } from 'react';
import { z } from 'zod';
import { api, ApiError } from '../api';
import { canApproveExport } from '../verify/verdict';

const sha256Schema = z.string().regex(/^[\da-f]{64}$/i);
const timestamp = z.string().refine((value) => Number.isFinite(Date.parse(value)));

export const lotStatuses = ['DRAFT', 'ACTIVE', 'HOLD', 'APPROVED', 'BLOCKED', 'VOIDED'] as const;
export const lotSchema = z.object({
  lotCode: z.string().min(1),
  effectiveRevision: z.number().int().min(-1),
  status: z.enum(lotStatuses),
  currHash: sha256Schema.nullable(),
  netWmt: z.string().nullable(),
  truckPlate: z.string().nullable(),
  updatedAt: timestamp,
});
export type Lot = z.infer<typeof lotSchema>;
const lotsSchema = z.object({
  items: z.array(lotSchema),
}).transform(({ items }) => ({ lots: items }));

export const revisionSchema = z.object({
  revNo: z.number().int().nonnegative(),
  pdfSha256: sha256Schema,
  createdAt: timestamp.optional(),
});
export const revisionsSchema = z.object({ revisions: z.array(revisionSchema) });
export const savedRevisionSchema = revisionSchema.extend({
  ok: z.literal(true),
  lotCode: z.string().min(1),
});

export const decisions = ['APPROVE', 'HOLD', 'BLOCK'] as const;
export type Decision = typeof decisions[number];
export const savedDecisionSchema = z.object({
  lotCode: z.string().min(1),
  status: z.enum(lotStatuses),
});

export function decisionAllowed(lot: Lot | undefined, decision: Decision): boolean {
  if (!lot || lot.status === 'VOIDED') return false;

  switch (decision) {
    case 'APPROVE':
      return canApproveExport(lot.status) &&
        (lot.status === 'ACTIVE' || lot.status === 'HOLD');
    case 'HOLD':
      return lot.status !== 'HOLD';
    case 'BLOCK':
      return lot.status !== 'BLOCKED';
  }
}

const auditRowSchema = z.object({
  seq: z.number().int().positive(),
  created_at: timestamp,
  actor_passport_id: z.string().nullable(),
  actor_role: z.string().nullable(),
  event_type: z.string(),
  entity_ref: z.string().nullable(),
  prev_hash: z.union([sha256Schema, z.literal('GENESIS')]),
  curr_hash: sha256Schema,
});
export type AuditRow = z.infer<typeof auditRowSchema>;
export const auditLogSchema = z.object({ logs: z.array(auditRowSchema) });
export const auditVerificationSchema = z.discriminatedUnion('valid', [
  z.object({
    valid: z.literal(true),
    checked: z.number().int().nonnegative(),
    broken_at_seq: z.null(),
    message: z.string(),
  }),
  z.object({
    valid: z.literal(false),
    broken_at_seq: z.number().int().positive(),
    message: z.string(),
  }),
]);
export type AuditVerification = z.infer<typeof auditVerificationSchema>;

const sessionSchema = z.object({
  id: z.string().min(1),
  clientType: z.string().min(1),
  deviceLabel: z.string(),
  expiresAt: timestamp,
  revokedAt: timestamp.nullable(),
});
export const sessionsSchema = z.object({ sessions: z.array(sessionSchema) });
export const revokedSessionSchema = z.object({
  ok: z.literal(true),
  sessionId: z.string().min(1),
  revoked: z.literal(true),
});

export function lotPath(lotCode: string): string {
  return `/api/v1/lots/${encodeURIComponent(lotCode)}`;
}

type Resource<T> =
  | { state: 'idle' | 'loading' | 'unavailable' }
  | { state: 'error'; error: unknown }
  | { state: 'ready'; data: T };

export function usePortalQuery<T>(path: string | null, schema: z.ZodType<T>, optional = false) {
  const [version, reload] = useReducer((current: number) => current + 1, 0);
  const [response, setResponse] = useState<{
    path: string;
    version: number;
    result: Resource<T>;
  }>();

  useEffect(() => {
    if (!path) return;
    const controller = new AbortController();

    async function load(requestPath: string) {
      let result: Resource<T>;
      try {
        const data = await api(requestPath, { signal: controller.signal, schema });
        result = { state: 'ready', data };
      } catch (error) {
        const missing = error instanceof ApiError && (error.status === 404 || error.status === 405);
        result = optional && missing ? { state: 'unavailable' } : { state: 'error', error };
      }
      if (!controller.signal.aborted) setResponse({ path: requestPath, version, result });
    }

    void load(path);
    return () => controller.abort();
  }, [path, schema, version, optional]);

  const resource: Resource<T> = response && response.path === path && response.version === version
    ? response.result
    : { state: path ? 'loading' : 'idle' };
  return { resource, reload };
}

export function useLots() {
  return usePortalQuery('/api/v1/lots', lotsSchema);
}
