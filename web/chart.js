import { compact, dayLabel, exact } from './format.js';

const NS = 'http://www.w3.org/2000/svg';
const HEIGHT = 208;
const MARGIN = { top: 10, right: 8, bottom: 24, left: 46 };

export const SERIES = [
  ['input', 'Input'],
  ['output', 'Output'],
  ['cache_read', 'Cache read'],
  ['cache_write', 'Cache write'],
];

function s(tag, attrs = {}, ...kids) {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  el.append(...kids);
  return el;
}

function niceMax(v) {
  if (v <= 0) return 4;
  const p = 10 ** Math.floor(Math.log10(v));
  const f = v / p;
  return (f <= 1 ? 1 : f <= 2 ? 2 : f <= 5 ? 5 : 10) * p;
}

export const dayTotal = (d, keys) => keys.reduce((sum, k) => sum + (d[k] || 0), 0);

export function chartSummary(days, keys) {
  if (!days.length) return 'Daily token usage: no data.';
  const total = days.reduce((sum, d) => sum + dayTotal(d, keys), 0);
  const peak = days.reduce((a, b) => (dayTotal(b, keys) > dayTotal(a, keys) ? b : a));
  return `Daily token usage over ${days.length} UTC days, ${exact(total)} tokens in total. Peak ${exact(dayTotal(peak, keys))} on ${dayLabel(peak.day)}.`;
}

/** Draws a stacked bar chart into `host`. Safe to call repeatedly; it replaces the old drawing. */
export function renderChart(host, days, { showCache, flashDay, onHover }) {
  const keys = SERIES.map(([k]) => k).filter((k) => showCache || !k.startsWith('cache'));
  const width = Math.max(260, Math.floor(host.clientWidth));
  const innerW = width - MARGIN.left - MARGIN.right;
  const innerH = HEIGHT - MARGIN.top - MARGIN.bottom;
  const max = niceMax(Math.max(0, ...days.map((d) => dayTotal(d, keys))));
  const y = (v) => MARGIN.top + innerH - (v / max) * innerH;

  const svg = s('svg', {
    viewBox: `0 0 ${width} ${HEIGHT}`,
    width,
    height: HEIGHT,
    role: 'img',
    'aria-label': chartSummary(days, keys),
    class: 'chart-svg',
  });

  svg.append(
    s(
      'defs',
      {},
      ...['cache_read', 'cache_write'].map((k) =>
        s(
          'pattern',
          { id: `dither-${k}`, width: 4, height: 4, patternUnits: 'userSpaceOnUse' },
          s('rect', { width: 4, height: 4, class: `pat-bg pat-${k}` }),
          s('rect', { width: 2, height: 2, class: `pat-fg pat-${k}` }),
          s('rect', { x: 2, y: 2, width: 2, height: 2, class: `pat-fg pat-${k}` }),
        ),
      ),
    ),
  );

  for (const frac of [0, 0.5, 1]) {
    const yy = y(max * frac);
    svg.append(
      s('line', { x1: MARGIN.left, x2: width - MARGIN.right, y1: yy, y2: yy, class: frac === 0 ? 'axis' : 'grid' }),
      s('text', { x: MARGIN.left - 6, y: yy + 4, class: 'tick', 'text-anchor': 'end' }, compact(Math.round(max * frac))),
    );
  }

  const n = days.length;
  const band = n ? innerW / n : innerW;
  const barW = Math.max(1, Math.min(44, band * 0.72));
  const labelEvery = Math.max(1, Math.ceil(n / Math.max(1, Math.floor(innerW / 56))));

  days.forEach((d, i) => {
    const x = MARGIN.left + i * band + (band - barW) / 2;
    const g = s('g', { class: d.day === flashDay ? 'bar flash' : 'bar' });
    let acc = 0;
    for (const k of keys) {
      const v = d[k] || 0;
      if (v <= 0) continue;
      const top = y(acc + v);
      g.append(s('rect', { x, y: top, width: barW, height: Math.max(0.5, y(acc) - top), class: `seg s-${k}` }));
      acc += v;
    }
    if (acc === 0) g.append(s('rect', { x, y: y(0) - 1, width: barW, height: 1, class: 'seg s-zero' }));
    const hit = s('rect', { x: MARGIN.left + i * band, y: MARGIN.top, width: band, height: innerH, class: 'hit' });
    hit.append(s('title', {}, `${dayLabel(d.day)}: ${exact(dayTotal(d, keys))} tokens, ${exact(d.requests || 0)} requests`));
    hit.addEventListener('pointerenter', () => onHover?.(d));
    hit.addEventListener('pointerleave', () => onHover?.(null));
    g.append(hit);
    svg.append(g);
    if (i % labelEvery === 0) {
      svg.append(s('text', { x: x + barW / 2, y: HEIGHT - 6, class: 'tick', 'text-anchor': 'middle' }, dayLabel(d.day)));
    }
  });

  host.replaceChildren(svg);
}
