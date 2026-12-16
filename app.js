import { estimateCost, estimateSpend } from './pricing.mjs?v=3';
const money = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
const endpoint = 'https://rjkskjjkkqymkhzjcnbq.supabase.co/rest/v1/rpc/public_stats';
const publicKey = 'sb_publishable_xZ7kv1UBbr_6AiAd9prO9g_rP2N1Guo';
const el = id => document.getElementById(id);
const compact = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 1 });
const exact = new Intl.NumberFormat('en-US');
const date = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
const shortDate = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', timeZone: 'UTC' });
const tokenCount = value => Number(value) || 0;
const parsedDay = value => new Date(`${value}T00:00:00Z`);

function setCount(id, value) {
  const node = el(id);
  node.textContent = compact.format(tokenCount(value));
  node.title = `${exact.format(tokenCount(value))} tokens`;
}

function renderModels(models, total) {
  const container = el('model-list');
  const wasExpanded = container.querySelector('details')?.open || false;
  container.replaceChildren();
  if (!models.length) {
    container.textContent = 'No model usage has been reported yet.';
    container.className = 'empty';
    return;
  }
  container.className = '';
  const more = document.createElement('details');
  more.className = 'more-models';
  more.open = wasExpanded;
  const summary = document.createElement('summary');
  const updateSummary = () => {
    summary.textContent = more.open ? 'Show fewer models' : `Show ${models.length - 8} more models`;
  };
  updateSummary();
  more.addEventListener('toggle', updateSummary);
  more.append(summary);
  for (const [index, model] of models.entries()) {
    const count = tokenCount(model.total);
    const row = document.createElement('div');
    row.className = 'model-row';
    row.tabIndex = 0;
    row.title = `${model.label}: ${exact.format(count)} tokens; input ${exact.format(tokenCount(model.input))}, cache reads ${exact.format(tokenCount(model.cache_read))}, output ${exact.format(tokenCount(model.output))}`;
    const name = document.createElement('span');
    name.className = 'model-name';
    name.textContent = model.label || 'Unknown';
    const track = document.createElement('div');
    track.className = 'bar-track';
    track.setAttribute('aria-hidden', 'true');
    const fill = document.createElement('div');
    fill.className = 'bar-fill';
    fill.style.width = `${total > 0 ? Math.min(100, count / total * 100) : 0}%`;
    track.append(fill);
    const number = document.createElement('span');
    number.className = 'count';
    number.textContent = compact.format(count);
    const cost = estimateCost(model);
    const price = document.createElement('span');
    price.className = 'count model-cost';
    price.textContent = cost ? `${money.format(cost.value)}${cost.assumption ? '*' : ''}` : 'Unpriced';
    price.title = cost ? `${cost.model}: $${cost.rates.input} input + $${cost.rates.cache} cache reads + $${cost.rates.output} output per million tokens. ${cost.assumption}` : 'No verified rate mapping; excluded from estimated spend.';
    row.append(name, track, number, price);
    (index < 8 ? container : more).append(row);
  }
  if (models.length > 8) container.append(more);
}

function renderActivity(days) {
  const chart = el('chart');
  chart.replaceChildren();
  const recent = days.slice().sort((a, b) => a.label.localeCompare(b.label)).slice(-30);
  if (!recent.length) {
    const empty = document.createElement('p');
    empty.className = 'empty';
    empty.textContent = 'No daily usage has been reported yet.';
    chart.append(empty);
    el('first-day').textContent = '—';
    el('last-day').textContent = '—';
    return;
  }
  const max = Math.max(...recent.map(day => tokenCount(day.total)), 1);
  for (const day of recent) {
    const column = document.createElement('div');
    const bar = document.createElement('div');
    column.className = 'chart-column';
    column.tabIndex = 0;
    column.setAttribute('aria-label', `${date.format(parsedDay(day.label))}: ${exact.format(tokenCount(day.total))} tokens`);
    column.title = `${date.format(parsedDay(day.label))}: ${exact.format(tokenCount(day.total))} tokens`;
    bar.className = 'chart-bar';
    bar.style.height = `${tokenCount(day.total) / max * 100}%`;
    column.append(bar);
    chart.append(column);
  }
  el('first-day').textContent = shortDate.format(parsedDay(recent[0].label));
  el('last-day').textContent = shortDate.format(parsedDay(recent.at(-1).label));
}

function render(stats) {
  const totals = stats.totals;
  const total = tokenCount(totals.input) + tokenCount(totals.cache_read) + tokenCount(totals.output);
  setCount('total', total);
  setCount('input', totals.input);
  setCount('cache', totals.cache_read);
  setCount('output', totals.output);
  el('messages').textContent = compact.format(tokenCount(totals.messages));
  el('messages').title = `${exact.format(tokenCount(totals.messages))} messages`;
  el('date-range').textContent = totals.since ? `Recorded since ${date.format(parsedDay(totals.since))}` : 'No usage has been recorded yet';
  el('updated').textContent = totals.updated ? `Last contribution ${new Date(totals.updated).toLocaleString()}` : 'No contributions yet';
  el('participants').textContent = `${exact.format(tokenCount(totals.users))} contributors · ${exact.format(tokenCount(totals.installs))} installs`;
  const spend = estimateSpend(stats.by_model || [], total);
  el('spend').textContent = money.format(spend.value);
  el('spend-coverage').textContent = `${compact.format(spend.unpricedTokens)} tokens excluded without a rate mapping or outside the top-30 feed.`;
  renderModels(stats.by_model || [], total);
  renderActivity(stats.by_day || []);
}

async function refresh() {
  const button = el('refresh');
  button.disabled = true;
  el('dashboard').setAttribute('aria-busy', 'true');
  el('connection').textContent = 'Connecting';
  try {
    const response = await fetch(endpoint, { method: 'POST', headers: { apikey: publicKey, 'Content-Type': 'application/json' }, body: '{}' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const stats = await response.json();
    if (!stats || !stats.totals || !Array.isArray(stats.by_model) || !Array.isArray(stats.by_day)) throw new Error('Unexpected response');
    render(stats);
    el('connection').textContent = 'Live data';
  } catch (error) {
    el('connection').textContent = 'Connection failed';
    el('date-range').textContent = 'Could not load usage. Try refresh.';
    if (el('model-list').children.length === 1 && el('model-list').firstElementChild?.classList.contains('empty')) {
      el('model-list').firstElementChild.textContent = 'Usage is unavailable. Try refresh.';
      el('chart').firstElementChild.textContent = 'Activity is unavailable. Try refresh.';
    }
    console.error('Unable to load public usage:', error);
  } finally {
    button.disabled = false;
    el('dashboard').setAttribute('aria-busy', 'false');
  }
}

async function refreshLeaderboard() {
  const list = el('leaderboard-list');
  try {
    const response = await fetch(endpoint.replace('public_stats', 'public_leaderboard'), {
      method: 'POST', headers: { apikey: publicKey, 'Content-Type': 'application/json' }, body: '{}',
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const leaders = await response.json();
    if (!Array.isArray(leaders)) throw new Error('Unexpected leaderboard response');
    list.replaceChildren();
    if (!leaders.length) {
      list.textContent = 'No tokenmaxxers have opted in yet. Be the first to join below.';
      return;
    }
    const top = Math.max(...leaders.map((leader) => tokenCount(leader.total)), 1);
    leaders.forEach((leader, index) => {
      const total = tokenCount(leader.total);
      const row = document.createElement('div');
      row.className = `leader-row${index < 3 ? ` podium podium-${index + 1}` : ''}`;
      const rank = document.createElement('span');
      rank.className = 'rank';
      rank.textContent = String(index + 1).padStart(2, '0');
      const name = document.createElement('span');
      name.className = 'leader-name';
      name.textContent = leader.username;
      const bar = document.createElement('span');
      bar.className = 'leader-bar';
      bar.setAttribute('aria-hidden', 'true');
      const fill = document.createElement('i');
      fill.style.setProperty('--share', Math.max(total / top, 0.01));
      fill.style.setProperty('--i', index);
      bar.append(fill);
      const count = document.createElement('span');
      count.className = 'count';
      count.textContent = compact.format(total);
      count.title = `${exact.format(total)} tokens`;
      row.append(rank, name, bar, count);
      list.append(row);
    });
    list.classList.toggle('is-first', !list.dataset.loaded);
    list.dataset.loaded = 'true';
  } catch (error) {
    list.textContent = 'Leaderboard unavailable. Press Refresh to try again.';
    console.error('Unable to load leaderboard:', error);
  }
}

el('refresh').addEventListener('click', refreshLeaderboard);
refreshLeaderboard();
setInterval(() => { if (!document.hidden) refreshLeaderboard(); }, 60000);
el('refresh').addEventListener('click', refresh);
refresh();
