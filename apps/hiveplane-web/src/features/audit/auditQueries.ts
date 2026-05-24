import { useQuery } from "@tanstack/react-query";

import { apiRequest } from "../../lib/api";
import { normalizeLimit } from "../../lib/normalizeLimit";

export interface AuditTargetIdentity {
  kind: string;
  namespace: string | null;
  name: string | null;
}

export interface AuditEvent {
  actorType: string;
  actorId: string | null;
  eventType: string;
  outcome: string;
  target: AuditTargetIdentity;
  payload: Record<string, unknown>;
  occurredAt: string;
}

export interface AuditEventCollection {
  items: AuditEvent[];
}

export interface AuditFilters {
  limit: number;
  eventType: string;
  actorType: string;
  targetKind: string;
}

function normalizeFilterToken(value: string): string {
  return value.trim();
}

export function auditQueryKey(
  companyId: string,
  filters: AuditFilters,
): readonly ["audit", string, number, string, string, string] {
  return [
    "audit",
    companyId,
    normalizeLimit(filters.limit, 500),
    normalizeFilterToken(filters.eventType),
    normalizeFilterToken(filters.actorType),
    normalizeFilterToken(filters.targetKind),
  ];
}

export function auditQueryOptions(companyId: string, filters: AuditFilters) {
  const limit = normalizeLimit(filters.limit, 500);
  const eventType = normalizeFilterToken(filters.eventType);
  const actorType = normalizeFilterToken(filters.actorType);
  const targetKind = normalizeFilterToken(filters.targetKind);
  const params = new URLSearchParams({ limit: String(limit) });

  if (eventType.length > 0) {
    params.set("eventType", eventType);
  }
  if (actorType.length > 0) {
    params.set("actorType", actorType);
  }
  if (targetKind.length > 0) {
    params.set("targetKind", targetKind);
  }

  return {
    queryKey: auditQueryKey(companyId, {
      limit,
      eventType,
      actorType,
      targetKind,
    }),
    queryFn: () =>
      apiRequest<AuditEventCollection>(`/audit/events?${params.toString()}`),
  } as const;
}

export function useAuditEvents(companyId: string, filters: AuditFilters) {
  return useQuery(auditQueryOptions(companyId, filters));
}
