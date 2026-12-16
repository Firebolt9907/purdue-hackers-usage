// USD per million tokens, standard paid API rates checked December 15, 2026.
// Sources: https://platform.claude.com/docs/en/about-claude/pricing
// https://aistudio.google.com/docs/pricing
const rates = [
  ['claude-opus-5-5', 4, .2, 20],
  ['claude-opus-5', 5, .5, 25],
  ['claude-opus-4-8', 5, .5, 25],
  ['claude-opus-4-7', 5, .5, 25],
  ['claude-opus-4-6', 5, .5, 25],
  ['claude-opus-4-5', 5, .5, 25],
  ['claude-fable-5-2', 8, .2, 40],
  ['claude-sonnet-5-5', 2, .1, 10],
  ['claude-sonnet-5', 2, .2, 10],
  ['claude-sonnet-4-6', 3, .3, 15],
  ['claude-haiku-5-5', .5, .05, 2.5],
  ['claude-haiku-4-5', 1, .1, 5],
  ['gemini-4-carbon', 4, .2, 20],
  ['gemini-4-neon', 3, .15, 15],
  ['gemini-4-hydrogen', 1.5, .075, 7.5],
  ['gemini-4-argon', 4, .2, 20],
  ['gemini-3.8-flash', .75, .075, 3.75],
  ['gemini-3.5-flash-lite', .3, .03, 2.5],
];
const aliases = {
  unknown: ['claude-opus-5-5', 'Assumed Opus 5.5, per community estimate'],
  'gemini-flash-worker-agy': ['gemini-4-hydrogen', 'Assumed Gemini 4 Hydrogen'],
  'gemini-pro-orchestrator': ['gemini-4-carbon', 'Assumed Gemini 4 Carbon; routing may vary'],
};
export function estimateCost(model) {
  const label = model.label || 'unknown';
  const alias = aliases[label];
  const name = alias ? alias[0] : label;
  const rate = rates.find(([id]) => name === id || /^(?:-(?:max|xhigh|high|medium|low|thinking|\d{8}))*$/.test(name.slice(id.length)) && name.startsWith(id));
  if (!rate) return null;
  const [, input, cache, output] = rate;
  const value = ((Number(model.input) || 0) * input + (Number(model.cache_read) || 0) * cache + (Number(model.output) || 0) * output) / 1e6;
  const assumption = alias?.[1] || (rate[0] === 'claude-haiku-5-5' ? 'Assumed prompts over 100k tokens' : rate[0] === 'gemini-4-argon' ? 'Current Carbon redirect rates' : '');
  return { value, rates: { input, cache, output }, model: rate[0], assumption };
}
export function estimateSpend(models, totalTokens) {
  let value = 0;
  let coveredTokens = 0;
  let assumedValue = 0;
  for (const model of models) {
    const cost = estimateCost(model);
    if (!cost) continue;
    value += cost.value;
    coveredTokens += Number(model.total) || 0;
    if (cost.assumption) assumedValue += cost.value;
  }
  return { value, assumedValue, unpricedTokens: Math.max(0, totalTokens - coveredTokens) };
}
