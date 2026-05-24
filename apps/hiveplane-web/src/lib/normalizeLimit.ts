export function normalizeLimit(limit: number, max: number): number {
  if (!Number.isFinite(limit) || limit <= 0) {
    return 1;
  }

  return Math.min(Math.floor(limit), max);
}
