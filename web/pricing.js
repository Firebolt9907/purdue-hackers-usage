// USD per million tokens, keyed by model-name prefix (longest prefix wins).
// List prices change; this table feeds an estimate only, never a bill.
// Providers that do not bill cache writes separately use 0.
const P = (input, output, cacheRead, cacheWrite) => ({ input, output, cacheRead, cacheWrite });

const TABLE = {
  'claude-opus-4-5': P(5, 25, 0.5, 6.25),
  'claude-opus-4': P(15, 75, 1.5, 18.75),
  'claude-sonnet': P(3, 15, 0.3, 3.75),
  'claude-3-7-sonnet': P(3, 15, 0.3, 3.75),
  'claude-3-5-sonnet': P(3, 15, 0.3, 3.75),
  'claude-haiku-4': P(1, 5, 0.1, 1.25),
  'claude-3-5-haiku': P(0.8, 4, 0.08, 1),
  'claude-3-haiku': P(0.25, 1.25, 0.03, 0.3),
  'gpt-5-nano': P(0.05, 0.4, 0.005, 0),
  'gpt-5-mini': P(0.25, 2, 0.025, 0),
  'gpt-5': P(1.25, 10, 0.125, 0),
  'gpt-4.1-mini': P(0.4, 1.6, 0.1, 0),
  'gpt-4.1': P(2, 8, 0.5, 0),
  'gpt-4o-mini': P(0.15, 0.6, 0.075, 0),
  'gpt-4o': P(2.5, 10, 1.25, 0),
  'codex-mini': P(1.5, 6, 0.375, 0),
  'o4-mini': P(1.1, 4.4, 0.275, 0),
  'o3-mini': P(1.1, 4.4, 0.55, 0),
  o3: P(2, 8, 0.5, 0),
  'gemini-2.5-pro': P(1.25, 10, 0.31, 0),
  'gemini-2.5-flash': P(0.3, 2.5, 0.075, 0),
};

const BY_LENGTH = Object.entries(TABLE).sort((a, b) => b[0].length - a[0].length);

export function priceFor(model) {
  if (!model) return null;
  const name = model.toLowerCase().replace(/^[a-z0-9._-]+\//, '');
  const hit = BY_LENGTH.find(([prefix]) => name.startsWith(prefix));
  return hit ? hit[1] : null;
}

/** Estimated API-equivalent cost in USD, or null when the model is not in the table. */
export function estimateCost(row) {
  const p = priceFor(row.model);
  if (!p) return null;
  return (
    ((row.input || 0) * p.input +
      (row.output || 0) * p.output +
      (row.cache_read || 0) * p.cacheRead +
      (row.cache_write || 0) * p.cacheWrite) /
    1e6
  );
}
