import { estimateCost, estimateSpend } from './pricing.mjs?v=4';
const money = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
const wholeMoney = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumFractionDigits: 0 });
const endpoint = 'https://rjkskjjkkqymkhzjcnbq.supabase.co/rest/v1/rpc/public_stats';
const publicKey = 'sb_publishable_xZ7kv1UBbr_6AiAd9prO9g_rP2N1Guo';
const el = id => document.getElementById(id);
const compact = new Intl.NumberFormat('en-US', { notation: 'compact', maximumFractionDigits: 1 });
const exact = new Intl.NumberFormat('en-US');
const date = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', year: 'numeric', timeZone: 'UTC' });
const shortDate = new Intl.DateTimeFormat('en-US', { month: 'short', day: 'numeric', timeZone: 'UTC' });
const tokenCount = value => Number(value) || 0;
const parsedDay = value => new Date(`${value}T00:00:00Z`);
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

// Clean interface sounds synthesized with WebAudio, so the page needs no audio
// files. Muted from the navbar toggle; the setting persists in localStorage.
const sfx = (() => {
  const key = 'ph-sfx';
  let enabled = true;
  try { enabled = localStorage.getItem(key) !== 'off'; } catch {}
  let unlocked = false;
  let ctx = null;
  let master = null;
  const ensureContext = () => {
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return null;
    if (!ctx) {
      ctx = new AC();
      master = ctx.createGain();
      master.gain.value = 0.9;
      master.connect(ctx.destination);
    }
    return ctx;
  };
  const ensure = () => {
    if (!enabled || !unlocked) return null;
    const c = ensureContext();
    if (!c) return null;
    if (c.state === 'suspended') c.resume().catch(() => {});
    return c;
  };
  const tone = (freq, start, dur, { type = 'sine', gain = 0.04, slideTo = 0 } = {}) => {
    const c = ctx;
    const t0 = c.currentTime + start;
    const osc = c.createOscillator();
    const g = c.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, t0);
    if (slideTo) osc.frequency.exponentialRampToValueAtTime(slideTo, t0 + dur);
    g.gain.setValueAtTime(0.0001, t0);
    g.gain.linearRampToValueAtTime(gain, t0 + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
    osc.connect(g);
    g.connect(master);
    osc.start(t0);
    osc.stop(t0 + dur + 0.02);
  };
  const play = (name) => {
    if (!ensure()) return;
    if (name === 'hover') tone(1320, 0, 0.035, { type: 'triangle', gain: 0.045 });
    else if (name === 'micro') tone(1760, 0, 0.025, { type: 'triangle', gain: 0.035 });
    else if (name === 'card') tone(1175, 0, 0.03, { type: 'triangle', gain: 0.045 });
    else if (name === 'bar') tone(880, 0, 0.045, { type: 'triangle', gain: 0.075 });
    else if (name === 'tooltip') tone(1568, 0, 0.03, { gain: 0.05 });
    else if (name === 'section') tone(1046, 0, 0.055, { type: 'triangle', gain: 0.055 });
    else if (name === 'scroll') tone(2093, 0, 0.018, { type: 'sine', gain: 0.022 });
    else if (name === 'success') {
      tone(880, 0, 0.08, { gain: 0.08 });
      tone(1319, 0.06, 0.14, { gain: 0.07 });
    } else if (name === 'error') {
      tone(262, 0, 0.12, { type: 'triangle', gain: 0.075 });
      tone(196, 0.09, 0.16, { type: 'triangle', gain: 0.065 });
    } else if (name === 'click') {
      tone(660, 0, 0.05, { type: 'triangle', gain: 0.1 });
      tone(990, 0.035, 0.07, { type: 'triangle', gain: 0.08 });
    } else if (name === 'toggle') {
      tone(784, 0, 0.07, { gain: 0.09 });
      tone(1175, 0.06, 0.09, { gain: 0.075 });
    } else if (name === 'copy') {
      tone(988, 0, 0.06, { gain: 0.09 });
      tone(1319, 0.07, 0.12, { gain: 0.075 });
    } else if (name === 'refresh') {
      tone(523, 0, 0.16, { gain: 0.075, slideTo: 1046 });
    } else if (name === 'intro') {
      tone(587, 0, 0.12, { gain: 0.07 });
    } else if (name === 'intro-curtain') {
      tone(110, 0, 0.5, { type: 'triangle', gain: 0.14, slideTo: 55 });
      tone(220, 0.02, 0.3, { gain: 0.07 });
      tone(440, 0.02, 0.16, { gain: 0.07 });
      tone(660, 0.1, 0.18, { gain: 0.065 });
      tone(990, 0.18, 0.34, { gain: 0.06 });
    } else if (name === 'intro-hook') {
      tone(330, 0, 0.18, { type: 'triangle', gain: 0.1 });
      tone(494, 0.12, 0.18, { gain: 0.08 });
      tone(660, 0.24, 0.32, { gain: 0.08 });
    } else if (name === 'intro-turn') {
      tone(523, 0, 0.12, { gain: 0.08 });
      tone(440, 0.12, 0.12, { gain: 0.075 });
      tone(392, 0.24, 0.26, { type: 'triangle', gain: 0.085 });
    } else if (name === 'intro-total') {
      for (let i = 0; i < 12; i += 1) tone(660 + i * 44, i * 0.055, 0.04, { type: 'triangle', gain: 0.04 });
      tone(1319, 0.72, 0.26, { gain: 0.09 });
      tone(659, 0.72, 0.26, { gain: 0.05 });
    } else if (name === 'intro-model') {
      tone(392, 0, 0.14, { gain: 0.08 });
      tone(587, 0.1, 0.14, { gain: 0.08 });
      tone(784, 0.2, 0.3, { gain: 0.085 });
      tone(1175, 0.38, 0.32, { gain: 0.055 });
    } else if (name === 'intro-day') {
      for (let i = 0; i < 9; i += 1) tone(440 + i * 55, 0.3 + i * 0.06, 0.045, { type: 'triangle', gain: 0.04 });
      tone(880, 0.9, 0.28, { gain: 0.07 });
    } else if (name === 'intro-podium') {
      tone(523, 0.3, 0.14, { gain: 0.08 });
      tone(659, 0.42, 0.14, { gain: 0.08 });
      tone(784, 0.54, 0.2, { gain: 0.085 });
      tone(1046, 0.68, 0.32, { gain: 0.065 });
    } else if (name === 'intro-close') {
      tone(523, 0, 0.18, { gain: 0.09 });
      tone(659, 0.08, 0.18, { gain: 0.08 });
      tone(784, 0.16, 0.22, { gain: 0.085 });
      tone(1046, 0.26, 0.4, { gain: 0.09 });
      tone(1319, 0.36, 0.46, { gain: 0.055 });
    } else if (name === 'open') {
      tone(392, 0, 0.1, { type: 'triangle', gain: 0.09 });
      tone(587, 0.08, 0.14, { type: 'triangle', gain: 0.07 });
    } else if (name === 'close') {
      tone(587, 0, 0.1, { type: 'triangle', gain: 0.08 });
      tone(392, 0.08, 0.14, { type: 'triangle', gain: 0.065 });
    }
  };
  return {
    play,
    get enabled() { return enabled; },
    setEnabled(value) {
      enabled = value;
      try { localStorage.setItem(key, value ? 'on' : 'off'); } catch {}
      if (value) ensure();
    },
    probe() {
      if (!enabled) return 'muted';
      const c = ensureContext();
      if (!c) return 'unavailable';
      return c.state;
    },
    unlock() {
      unlocked = true;
      if (!enabled) return Promise.resolve('muted');
      const c = ensureContext();
      if (!c) return Promise.resolve('unavailable');
      if (c.state === 'suspended') {
        return c.resume().then(() => c.state).catch(() => c.state);
      }
      return Promise.resolve(c.state);
    },
  };
})();

window.addEventListener('pointerdown', () => sfx.unlock(), { once: true, capture: true, passive: true });
window.addEventListener('keydown', () => sfx.unlock(), { once: true, capture: true });

let lastHoverSound = 0;
document.addEventListener('pointerover', (event) => {
  const target = event.target.closest?.('a, button, summary, .model-card, .leader-row, .ph-dither-btn, [role="button"]');
  if (!target || target.contains(event.relatedTarget)) return;
  if (target.classList.contains('chart-column')) return;
  const now = performance.now();
  if (now - lastHoverSound < 45) return;
  lastHoverSound = now;
  sfx.play(target.classList.contains('model-card') || target.classList.contains('leader-row') ? 'card' : 'hover');
});

document.addEventListener('toggle', (event) => {
  const target = event.target;
  if (!(target instanceof HTMLDetailsElement)) return;
  sfx.play(target.open ? 'open' : 'close');
}, true);

let lastScrollTickY = scrollY;
let lastScrollSound = 0;
addEventListener('scroll', () => {
  const now = performance.now();
  if (now - lastScrollSound < 70) return;
  if (Math.abs(scrollY - lastScrollTickY) < 90) return;
  lastScrollTickY = scrollY;
  lastScrollSound = now;
  sfx.play('scroll');
}, { passive: true });
document.addEventListener('click', (event) => {
  const target = event.target.closest?.('button, a, summary');
  if (!target) return;
  if (target.hasAttribute('data-ph-sfx-toggle')) return;
  if (target.hasAttribute('data-ph-theme-toggle')) { sfx.play('toggle'); return; }
  if (target.closest('.copy-btn')) { sfx.play('copy'); return; }
  if (target.closest('#refresh')) { sfx.play('refresh'); return; }
  if (target.closest('#back-to-top, #replay-intro, #intro-skip')) { sfx.play('toggle'); return; }
  sfx.play('click');
});

const sfxToggles = [...document.querySelectorAll('[data-ph-sfx-toggle]')];
const syncSfxToggles = () => {
  const on = sfx.enabled;
  for (const button of sfxToggles) {
    button.setAttribute('aria-pressed', String(on));
    button.setAttribute('aria-label', on ? 'Mute sound effects' : 'Enable sound effects');
    button.title = on ? 'Sound effects on' : 'Sound effects off';
    button.querySelector('[data-sfx-icon="on"]')?.toggleAttribute('hidden', !on);
    button.querySelector('[data-sfx-icon="off"]')?.toggleAttribute('hidden', on);
    const label = button.querySelector('[data-sfx-label]');
    if (label) label.textContent = on ? 'Sound on' : 'Sound off';
  }
};
for (const button of sfxToggles) {
  button.addEventListener('click', () => {
    sfx.setEnabled(!sfx.enabled);
    syncSfxToggles();
    if (sfx.enabled) sfx.play('toggle');
  });
}
syncSfxToggles();

// Ease-out cubic-bezier(0.23, 1, 0.32, 1), sampled exactly for count-up text.
const easeOut = (() => {
  const x1 = 0.23, y1 = 1, x2 = 0.32, y2 = 1;
  const cx = 3 * x1, bx = 3 * (x2 - x1) - cx, ax = 1 - cx - bx;
  const cy = 3 * y1, by = 3 * (y2 - y1) - cy, ay = 1 - cy - by;
  const sampleX = t => ((ax * t + bx) * t + cx) * t;
  const sampleY = t => ((ay * t + by) * t + cy) * t;
  const slopeX = t => (3 * ax * t + 2 * bx) * t + cx;
  return x => {
    let t = x;
    for (let i = 0; i < 8; i += 1) {
      const delta = sampleX(t) - x;
      if (Math.abs(delta) < 1e-5) break;
      const d = slopeX(t);
      if (Math.abs(d) < 1e-6) break;
      t -= delta / d;
    }
    t = Math.min(1, Math.max(0, t));
    return sampleY(t);
  };
})();

function animateValue(node, to, format, duration = 700) {
  if (!node) return;
  const target = Number(to) || 0;
  const from = Number(node.dataset.value || 0);
  node.dataset.value = String(target);
  if (reducedMotion.matches || from === target) {
    node.textContent = format(target);
    return;
  }
  if (node._countRaf) cancelAnimationFrame(node._countRaf);
  const start = performance.now();
  const tick = now => {
    const p = Math.min(1, (now - start) / duration);
    node.textContent = format(p < 1 ? from + (target - from) * easeOut(p) : target);
    if (p < 1) node._countRaf = requestAnimationFrame(tick);
    else node._countRaf = 0;
  };
  node._countRaf = requestAnimationFrame(tick);
}

// A bar counts in whole dither cells, so its steps stay the size of its own texture
// (app.css: --cell-bar / --cell-chart). Set from the measured box, so a resize keeps
// the cells and only the number of steps changes.
function cells(node, length, cell) {
  node.style.setProperty('--cells', String(Math.max(4, Math.round(length / cell))));
}

// Reveal work the first time the box is actually on screen. Bars that chomp while the
// page is still loading, below the fold, are a show nobody is watching.
function whenSeen(node, run, threshold = 0.2) {
  if (!node) return;
  if (!('IntersectionObserver' in window)) { run(); return; }
  const io = new IntersectionObserver((entries) => {
    if (!entries.some((entry) => entry.isIntersecting)) return;
    io.disconnect();
    run();
  }, { threshold });
  io.observe(node);
  return io;
}

// Live page backdrop: deterministic pixel specks drift upward at different depths as
// the page scrolls, while the grid shifts a fraction of the scroll distance.
const pageBgGrid = document.querySelector('.page-bg__grid');
const pixelLayer = document.querySelector('.page-bg__pixels');
const bgPixels = [];
if (pixelLayer) {
  const colors = ['bg-ph-purple', 'bg-ph-yellow', 'bg-ph-pink', 'bg-ph-periwinkle', 'bg-ph-orange'];
  let seed = 0x9e3779b9;
  const rand = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
    return seed / 4294967296;
  };
  for (let i = 0; i < 14; i += 1) {
    const node = document.createElement('i');
    const size = Math.round(4 + rand() * 7);
    const base = rand();
    node.className = `bg-pixel ${colors[i % colors.length]}`;
    node.style.left = `${(rand() * 100).toFixed(2)}%`;
    node.style.top = `${(base * 100).toFixed(2)}%`;
    node.style.width = `${size}px`;
    node.style.height = `${size}px`;
    node.style.setProperty('--o', (0.1 + rand() * 0.12).toFixed(2));
    node.style.setProperty('--tw', `${(rand() * 6).toFixed(1)}s`);
    pixelLayer.append(node);
    bgPixels.push({ node, base, speed: 0.06 + rand() * 0.16 });
  }
}
function updateBackdrop(vh) {
  const scroll = scrollY;
  if (pageBgGrid) {
    const x = -((scroll * 0.04) % 30);
    const y = -((scroll * 0.14) % 30);
    pageBgGrid.style.transform = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0)`;
  }
  const span = vh + 40;
  for (const pixel of bgPixels) {
    const raw = pixel.base * vh - scroll * pixel.speed + 20;
    const wrapped = ((raw % span) + span) % span;
    const delta = wrapped - 20 - pixel.base * vh;
    pixel.node.style.transform = `translate3d(0, ${delta.toFixed(1)}px, 0)`;
  }
}

// Scroll depth: share each section's viewport progress as --p so CSS layers can move
// at different speeds. Only sections near the screen update, one rAF per frame, and
// reduced motion leaves every layer at its natural position.
const parallaxSections = [...document.querySelectorAll('[data-parallax]')];
const parallaxLive = new Set();
const progressFill = el('scroll-progress-bar');
const backToTop = el('back-to-top');
const spyLinks = [...document.querySelectorAll('.ph-nav-link[href^="#"], .ph-navbar__menu-link[href^="#"]')];
const spySections = [...document.querySelectorAll('#models, #leaderboard, #activity, #contribute')];
let activeSection = '';
let parallaxTick = false;

function updateScrollUi() {
  const max = document.documentElement.scrollHeight - innerHeight;
  const progress = max > 0 ? Math.min(1, Math.max(0, scrollY / max)) : 0;
  if (progressFill) progressFill.style.transform = `scaleX(${progress.toFixed(4)})`;
  if (backToTop) backToTop.classList.toggle('is-visible', scrollY > 520);
  const marker = Math.min(innerHeight * 0.35, 280);
  let nextActive = '';
  for (const section of spySections) {
    const rect = section.getBoundingClientRect();
    if (rect.top <= marker && rect.bottom > marker) {
      nextActive = section.id;
      break;
    }
  }
  if (nextActive !== activeSection) {
    const hadSection = Boolean(activeSection);
    activeSection = nextActive;
    if (hadSection) sfx.play('section');
    for (const link of spyLinks) {
      if (link.getAttribute('href') === `#${activeSection}`) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
  }
}

function updateParallax() {
  parallaxTick = false;
  updateScrollUi();
  if (reducedMotion.matches) return;
  const vh = innerHeight;
  for (const section of parallaxLive) {
    const rect = section.getBoundingClientRect();
    const center = rect.top + rect.height / 2;
    const span = (vh + rect.height) / 2 || 1;
    const p = Math.max(-1, Math.min(1, (vh / 2 - center) / span));
    section.style.setProperty('--p', p.toFixed(4));
  }
  updateBackdrop(vh);
}
function scheduleParallax() {
  if (parallaxTick) return;
  parallaxTick = true;
  requestAnimationFrame(updateParallax);
}
function resetParallax() {
  for (const section of parallaxSections) section.style.removeProperty('--p');
  if (pageBgGrid) pageBgGrid.style.transform = '';
  for (const pixel of bgPixels) pixel.node.style.transform = '';
}
if (parallaxSections.length) {
  if ('IntersectionObserver' in window) {
    const parallaxObserver = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) parallaxLive.add(entry.target);
        else parallaxLive.delete(entry.target);
      }
      scheduleParallax();
    }, { rootMargin: '20% 0px 20% 0px' });
    parallaxSections.forEach((section) => parallaxObserver.observe(section));
  } else {
    parallaxSections.forEach((section) => parallaxLive.add(section));
  }
  addEventListener('scroll', scheduleParallax, { passive: true });
  addEventListener('resize', scheduleParallax, { passive: true });
  reducedMotion.addEventListener('change', () => {
    if (reducedMotion.matches) resetParallax();
    else scheduleParallax();
  });
  scheduleParallax();
}
if (backToTop) {
  backToTop.addEventListener('click', () => {
    scrollTo({ top: 0, behavior: reducedMotion.matches ? 'auto' : 'smooth' });
  });
}

function setMessage(container, text) {
  container.className = '';
  const message = document.createElement('p');
  message.className = 'py-5 text-sm';
  message.textContent = text;
  container.replaceChildren(message);
}

function setCount(id, value) {
  const node = el(id);
  const target = tokenCount(value);
  node.title = `${exact.format(target)} tokens`;
  animateValue(node, target, compact.format, 700);
}

let modelsAnimated = false;
const MODEL_BLOCKS = 24;

const MODEL_ACCENTS = ['var(--ph-yellow)', 'var(--ph-periwinkle)', 'var(--ph-orange)'];

function formatModelCost(value) {
  return value >= 1 ? wholeMoney.format(value) : money.format(value);
}

function makeModelCard(model, index, total, first) {
  const count = tokenCount(model.total);
  const input = tokenCount(model.input);
  const cache = tokenCount(model.cache_read);
  const output = tokenCount(model.output);
  const cost = estimateCost(model);

  const card = document.createElement('article');
  card.className = `model-card flex flex-col border border-border bg-background p-4 md:p-5${first ? ' card-enter block-anim' : ''}`;
  card.tabIndex = 0;
  card.style.setProperty('--card-i', String(Math.min(index, 8)));
  if (MODEL_ACCENTS[index]) card.style.setProperty('--model-accent', MODEL_ACCENTS[index]);
  card.title = `${model.label || 'Unknown'}: ${exact.format(count)} tokens in total. Input ${exact.format(input)}; cache reads ${exact.format(cache)}; output ${exact.format(output)}. ${cost ? `Est. API cost ${money.format(cost.value)}. ${cost.model}: $${cost.rates.input} input + $${cost.rates.cache} cache reads + $${cost.rates.output} output per million tokens. ${cost.assumption}` : 'No verified rate mapping; excluded from estimated spend.'}`;

  const head = document.createElement('div');
  head.className = 'flex items-start justify-between gap-3';
  const identity = document.createElement('div');
  identity.className = 'flex min-w-0 items-start gap-2.5';
  const modelRank = document.createElement('span');
  const rankColors = ['bg-ph-yellow text-ph-black', 'bg-ph-periwinkle text-ph-black', 'bg-ph-orange text-ph-black'];
  modelRank.className = `model-rank inline-flex h-7 w-7 shrink-0 items-center justify-center font-mono text-xs font-semibold ${rankColors[index] || 'border border-border'}`;
  modelRank.textContent = String(index + 1).padStart(2, '0');
  const name = document.createElement('h3');
  name.className = 'model-name pt-1 font-mono text-[14px] font-semibold leading-[1.35] [overflow-wrap:anywhere]';
  name.textContent = model.label || 'Unknown';
  identity.append(modelRank, name);
  const figure = document.createElement('div');
  figure.className = 'shrink-0 pl-1 text-right';
  const number = document.createElement('span');
  number.className = 'count block font-mono text-[22px] font-bold leading-none tabular-nums md:text-2xl';
  number.textContent = compact.format(count);
  number.dataset.count = String(count);
  const price = document.createElement('span');
  price.className = 'model-cost mt-1.5 block font-mono text-[11px] tabular-nums sm:text-xs';
  price.textContent = cost ? `Est. ${formatModelCost(cost.value)}${cost.assumption ? '*' : ''}` : 'Unpriced';
  figure.append(number, price);
  head.append(identity, figure);

  const blocks = document.createElement('div');
  blocks.className = 'model-blocks mt-4 mb-4 flex gap-[2px]';
  blocks.setAttribute('aria-hidden', 'true');
  const lit = count > 0 && total > 0 ? Math.max(1, Math.min(MODEL_BLOCKS, Math.round(count / total * MODEL_BLOCKS))) : 0;
  for (let step = 0; step < MODEL_BLOCKS; step += 1) {
    const block = document.createElement('i');
    block.className = `model-block h-3 flex-1${step < lit ? ' is-on' : ' bg-muted'}`;
    block.style.setProperty('--b', String(step));
    blocks.append(block);
  }

  const mix = document.createElement('dl');
  mix.className = 'model-mix mt-auto grid grid-cols-3 gap-2 border-t border-border pt-3';
  mix.setAttribute('aria-label', 'Token mix');
  for (const [label, hint, value] of [['Input', 'Input', input], ['Cache', 'Cache reads', cache], ['Output', 'Output', output]]) {
    const cell = document.createElement('div');
    cell.className = 'min-w-0';
    const term = document.createElement('dt');
    term.className = 'font-mono text-[10px] font-semibold tracking-wide uppercase';
    term.textContent = label;
    term.title = hint;
    const detail = document.createElement('dd');
    detail.className = 'mt-1 font-mono text-xs font-semibold tabular-nums sm:text-[13px]';
    detail.textContent = compact.format(value);
    detail.title = `${exact.format(value)} ${hint.toLowerCase()} tokens`;
    cell.append(term, detail);
    mix.append(cell);
  }

  card.append(head, blocks, mix);
  return card;
}

function renderModels(models, total) {
  const container = el('model-list');
  const wasExpanded = container.querySelector('details')?.open || false;
  container.replaceChildren();
  if (!models.length) {
    setMessage(container, 'No model usage has been reported yet.');
    return;
  }
  container.className = 'model-grid grid grid-cols-1 gap-3 md:grid-cols-2';
  const first = !modelsAnimated;
  modelsAnimated = true;
  const cards = [];
  const more = document.createElement('details');
  more.className = 'more-models col-span-full';
  more.open = wasExpanded;
  const summary = document.createElement('summary');
  const updateSummary = () => {
    summary.textContent = more.open ? 'Show fewer models' : `Show ${models.length - 8} more models`;
  };
  updateSummary();
  more.addEventListener('toggle', updateSummary);
  summary.className = 'flex cursor-pointer items-center gap-2.5 border-t border-border py-4 font-mono text-xs font-semibold tracking-wide uppercase hover:text-ph-purple dark:hover:text-ph-yellow';
  const moreGrid = document.createElement('div');
  moreGrid.className = 'grid grid-cols-1 gap-3 pt-2 pb-1 md:grid-cols-2';
  more.append(summary, moreGrid);
  for (const [index, model] of models.entries()) {
    const card = makeModelCard(model, index, total, first);
    cards.push(card);
    (index < 8 ? container : moreGrid).append(card);
  }
  if (models.length > 8) container.append(more);
  // The first time the cards scroll into view they rise in, then their lit pixel
  // blocks climb one by one and each token total ticks up. Later refreshes only update
  // values, so the layout settles instead of replaying.
  const draw = () => {
    container.classList.remove('is-waiting');
    cards.forEach((card) => card.classList.add('is-in'));
    if (!first) return;
    cards.forEach((card, index) => {
      const node = card.querySelector('.count[data-count]');
      if (!node) return;
      setTimeout(() => animateValue(node, Number(node.dataset.count), compact.format, 400), Math.min(index, 8) * 25 + 60);
    });
  };
  if (first) {
    container.classList.add('is-waiting');
    whenSeen(container, () => requestAnimationFrame(() => requestAnimationFrame(draw)), 0.1);
  } else {
    draw();
  }
}

const chartNode = el('chart');
const chartTooltip = el('chart-tooltip');
let chartInView = false;
let tooltipPinned = false;

function hideChartTooltip() {
  if (!chartTooltip) return;
  chartTooltip.hidden = true;
  tooltipPinned = false;
  chartNode.querySelectorAll('.chart-column.is-active').forEach(node => node.classList.remove('is-active'));
}

function showChartTooltip(column, day) {
  if (!chartTooltip) return;
  const panel = chartTooltip.parentElement;
  const total = tokenCount(day.total);
  chartTooltip.replaceChildren();
  const heading = document.createElement('span');
  heading.className = 'chart-tooltip__date';
  heading.textContent = date.format(parsedDay(day.label));
  const totalLine = document.createElement('strong');
  totalLine.className = 'chart-tooltip__total';
  totalLine.textContent = `${exact.format(total)} tokens`;
  const rows = document.createElement('div');
  rows.className = 'chart-tooltip__rows';
  for (const [label, value] of [
    ['Input', day.input],
    ['Cache reads', day.cache_read],
    ['Output', day.output],
    ['Cumulative', day.cumulative],
  ]) {
    if (value == null) continue;
    const row = document.createElement('div');
    row.className = 'chart-tooltip__row';
    const name = document.createElement('span');
    name.textContent = label;
    const amount = document.createElement('span');
    amount.textContent = compact.format(tokenCount(value));
    row.append(name, amount);
    rows.append(row);
  }
  chartTooltip.append(heading, totalLine, rows);
  chartTooltip.hidden = false;
  chartNode.querySelectorAll('.chart-column.is-active').forEach(node => node.classList.remove('is-active'));
  column.classList.add('is-active');
  const panelRect = panel.getBoundingClientRect();
  const chartRect = chartNode.getBoundingClientRect();
  const barRect = column.firstElementChild.getBoundingClientRect();
  const columnRect = column.getBoundingClientRect();
  const width = chartTooltip.offsetWidth;
  const height = chartTooltip.offsetHeight;
  let x = columnRect.left + columnRect.width / 2 - panelRect.left;
  x = Math.max(width / 2 + 8, Math.min(panelRect.width - width / 2 - 8, x));
  const minTop = chartRect.top - panelRect.top + 4;
  const maxTop = chartRect.bottom - panelRect.top - height - 4;
  let y = barRect.top - panelRect.top - height - 8;
  if (y < minTop) y = minTop;
  y = Math.min(Math.max(8, y), Math.max(8, maxTop));
  chartTooltip.style.left = `${Math.round(x)}px`;
  chartTooltip.style.top = `${Math.round(y)}px`;
}

document.addEventListener('pointerdown', (event) => {
  if (tooltipPinned && !event.target.closest?.('.chart-column')) hideChartTooltip();
});
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape') hideChartTooltip();
});
window.addEventListener('resize', hideChartTooltip);

// The column counts up in cells too: one step is three of its 6px dither blocks.
function cellChart() {
  const height = chartNode.clientHeight;
  chartNode.querySelectorAll('.chart-bar').forEach((bar) => {
    cells(bar, height * (parseFloat(bar.style.height) || 0) / 100, 18);
  });
}

function revealChart() {
  if (!chartInView) return;
  requestAnimationFrame(() => requestAnimationFrame(() => {
    cellChart();
    chartNode.classList.add('is-revealed');
  }));
}

if ('IntersectionObserver' in window) {
  const chartObserver = new IntersectionObserver(entries => {
    if (entries.some(entry => entry.isIntersecting)) {
      chartInView = true;
      revealChart();
      chartObserver.disconnect();
    }
  }, { threshold: 0.25 });
  chartObserver.observe(chartNode);
} else {
  chartInView = true;
}

function renderActivity(days) {
  const chart = el('chart');
  hideChartTooltip();
  chart.replaceChildren();
  const recent = days.slice().sort((a, b) => a.label.localeCompare(b.label)).slice(-30);
  if (!recent.length) {
    const empty = document.createElement('p');
    empty.className = 'empty py-12 text-sm';
    empty.textContent = 'No daily usage has been reported yet.';
    chart.append(empty);
    el('first-day').textContent = '—';
    el('last-day').textContent = '—';
    return;
  }
  const max = Math.max(...recent.map(day => tokenCount(day.total)), 1);
  recent.forEach((day, index) => {
    const column = document.createElement('div');
    const bar = document.createElement('div');
    column.className = 'chart-column flex h-full min-w-0 flex-1 items-end';
    column.tabIndex = 0;
    column.setAttribute('aria-label', `${date.format(parsedDay(day.label))}: ${exact.format(tokenCount(day.total))} tokens`);
    bar.className = 'chart-bar w-full min-h-[2px] bg-foreground transition-colors hover:bg-ph-purple dark:hover:bg-ph-yellow';
    bar.style.height = `${tokenCount(day.total) / max * 100}%`;
    bar.style.setProperty('--bar-i', String(index));
    column.append(bar);
    chart.append(column);
    column.addEventListener('pointerenter', (event) => {
      if (event.pointerType === 'touch') return;
      showChartTooltip(column, day);
      sfx.play('bar');
    });
    column.addEventListener('pointerleave', () => {
      if (!tooltipPinned) hideChartTooltip();
    });
    column.addEventListener('focus', () => { showChartTooltip(column, day); sfx.play('tooltip'); });
    column.addEventListener('blur', () => { if (!tooltipPinned) hideChartTooltip(); });
    column.addEventListener('click', (event) => {
      event.stopPropagation();
      if (tooltipPinned && column.classList.contains('is-active')) {
        hideChartTooltip();
      } else {
        tooltipPinned = true;
        showChartTooltip(column, day);
      }
    });
  });
  el('first-day').textContent = shortDate.format(parsedDay(recent[0].label));
  el('last-day').textContent = shortDate.format(parsedDay(recent.at(-1).label));
  if (chartInView) revealChart();
}

function render(stats) {
  const totals = stats.totals;
  const total = tokenCount(totals.input) + tokenCount(totals.cache_read) + tokenCount(totals.output);
  setCount('total', total);
  setCount('input', totals.input);
  setCount('cache', totals.cache_read);
  setCount('output', totals.output);
  animateValue(el('messages'), tokenCount(totals.messages), compact.format, 700);
  el('messages').title = `${exact.format(tokenCount(totals.messages))} messages`;
  el('date-range').textContent = totals.since ? `Recorded since ${date.format(parsedDay(totals.since))}` : 'No usage has been recorded yet';
  el('updated').textContent = totals.updated ? `Last contribution ${new Date(totals.updated).toLocaleString()}` : 'No contributions yet';
  el('participants').textContent = `${exact.format(tokenCount(totals.users))} contributors · ${exact.format(tokenCount(totals.installs))} installs`;
  const spend = estimateSpend(stats.by_model || [], total);
  animateValue(el('spend'), spend.value, money.format, 700);
  el('spend-coverage').textContent = `${compact.format(spend.unpricedTokens)} tokens left out: no price mapping, or outside the top 30 models.`;
  renderModels(stats.by_model || [], total);
  renderActivity(stats.by_day || []);
}

function deferred() {
  let resolve;
  const promise = new Promise(done => { resolve = done; });
  return { promise, resolve };
}
const statsReady = deferred();
const leadersReady = deferred();
let latestStats = null;
let latestLeaders = null;
let leaderboardAnimated = false;

async function refresh() {
  const button = el('refresh');
  button.disabled = true;
  button.classList.add('is-refreshing');
  el('dashboard').setAttribute('aria-busy', 'true');
  el('connection').textContent = 'Connecting';
  try {
    const response = await fetch(endpoint, { method: 'POST', headers: { apikey: publicKey, 'Content-Type': 'application/json' }, body: '{}' });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const stats = await response.json();
    if (!stats || !stats.totals || !Array.isArray(stats.by_model) || !Array.isArray(stats.by_day)) throw new Error('Unexpected response');
    latestStats = stats;
    statsReady.resolve(stats);
    render(stats);
    el('connection').textContent = 'Live data';
    sfx.play('success');
  } catch (error) {
    sfx.play('error');
    statsReady.resolve(null);
    el('connection').textContent = 'Connection failed';
    el('date-range').textContent = 'Could not load usage. Try refresh.';
    const modelList = el('model-list');
    if (modelList.querySelector('.loading-state')) setMessage(modelList, 'Usage is unavailable. Try refresh.');
    const chart = el('chart');
    if (chart.querySelector('.chart-loading')) {
      const message = document.createElement('p');
      message.className = 'empty py-12 text-sm';
      message.textContent = 'Activity is unavailable. Try refresh.';
      chart.replaceChildren(message);
    }
    console.error('Unable to load public usage:', error);
  } finally {
    button.disabled = false;
    button.classList.remove('is-refreshing');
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
    latestLeaders = leaders;
    leadersReady.resolve(leaders);
    const stats = latestStats || await Promise.race([statsReady.promise, new Promise(resolve => setTimeout(() => resolve(null), 6000))]);
    const statsModels = stats?.by_model || [];
    const statsTotal = stats ? tokenCount(stats.totals.input) + tokenCount(stats.totals.cache_read) + tokenCount(stats.totals.output) : 0;
    const spend = statsModels.length ? estimateSpend(statsModels, statsTotal) : null;
    const pricedTokens = spend ? statsTotal - spend.unpricedTokens : 0;
    const blendedRate = spend && pricedTokens > 0 ? spend.value / pricedTokens : null;
    list.replaceChildren();
    if (!leaders.length) {
      setMessage(list, 'No tokenmaxxers have opted in yet. Be the first to join below.');
      return;
    }
    list.className = '';
    const animateIn = !leaderboardAnimated;
    leaderboardAnimated = true;
    const top = Math.max(...leaders.map((leader) => tokenCount(leader.total)), 1);
    leaders.forEach((leader, index) => {
      const total = tokenCount(leader.total);
      const row = document.createElement('div');
      row.className = `leader-row grid grid-cols-[32px_minmax(0,1fr)_auto] items-center gap-x-3 gap-y-2 border-b border-border py-4 md:grid-cols-[56px_minmax(0,1fr)_minmax(120px,1.2fr)_140px] md:gap-6${animateIn ? ' row-enter' : ''}`;
      row.style.setProperty('--row-i', String(Math.min(index, 20)));
      const rank = document.createElement('span');
      const podiumColors = [
        'bg-ph-yellow text-ph-black',
        'bg-ph-periwinkle text-ph-black',
        'bg-ph-orange text-ph-black',
      ];
      rank.className = `rank col-start-1 row-start-1 inline-flex h-8 w-8 items-center justify-center justify-self-start font-mono text-xs font-semibold ${podiumColors[index] || 'border border-border'}`;
      rank.textContent = String(index + 1).padStart(2, '0');
      const nameWrap = document.createElement('div');
      nameWrap.className = 'col-start-2 row-start-1 flex min-w-0 items-center';
      const name = document.createElement('span');
      name.className = 'leader-name font-bold [overflow-wrap:anywhere]';
      name.textContent = leader.username;
      nameWrap.append(name);
      const bar = document.createElement('span');
      bar.className = 'leader-bar col-span-2 col-start-2 row-start-2 block h-1.5 overflow-hidden border border-border bg-muted md:col-span-1 md:col-start-3 md:row-start-1 md:h-2';
      bar.setAttribute('aria-hidden', 'true');
      const fill = document.createElement('i');
      const ratio = Math.max(total / top, 0.01);
      fill.className = `leader-fill block h-full ${index === 0 ? 'bg-ph-yellow' : 'bg-primary'}`;
      fill.style.setProperty('--ratio', String(ratio));
      bar.append(fill);
      bar.style.setProperty('--d', String(Math.min(index, 12)));
      const countWrap = document.createElement('span');
      countWrap.className = 'col-start-3 row-start-1 block text-right md:col-start-4 md:row-start-1';
      const count = document.createElement('span');
      count.className = 'count block font-mono text-[15px] font-bold tabular-nums';
      count.textContent = compact.format(total);
      count.title = `${exact.format(total)} tokens`;
      count.dataset.count = String(total);
      const estimate = blendedRate == null ? null : total * blendedRate;
      const usd = document.createElement('span');
      usd.className = 'leader-usd block font-mono text-xs leading-tight tabular-nums';
      usd.textContent = estimate == null ? '—' : `est. ${wholeMoney.format(estimate)}`;
      usd.title = estimate == null
        ? 'Estimated API cost is unavailable without priced model data.'
        : `Estimated API cost ~${money.format(estimate)} at the community blended rate; not per-user billing.`;
      countWrap.append(count, usd);
      row.append(rank, nameWrap, bar, countWrap);
      list.append(row);
    });
    // The first board is drawn the moment it scrolls into view (not while it is still
    // below the fold), and its counts tick up with their bars. Later refreshes only
    // update the values.
    const bars = [...list.querySelectorAll('.leader-bar')];
    // the rise waits for the board to be on screen, so it is never spent below the fold
    if (animateIn) list.classList.add('is-waiting');
    const draw = () => {
      list.classList.remove('is-waiting');
      bars.forEach((bar) => {
        cells(bar.firstElementChild, bar.firstElementChild.clientWidth, 24);
        bar.classList.add('is-in');
      });
      if (!animateIn) return;
      list.querySelectorAll('.leader-row').forEach((row, index) => {
        const node = row.querySelector('.count[data-count]');
        if (!node) return;
        setTimeout(() => animateValue(node, Number(node.dataset.count), compact.format, 400), Math.min(index, 12) * 15 + 40);
      });
    };
    if (animateIn) whenSeen(list, draw, 0.05);
    else draw();
  } catch (error) {
    leadersReady.resolve(null);
    setMessage(list, 'Leaderboard unavailable. Press Refresh to try again.');
    console.error('Unable to load leaderboard:', error);
  }
}

// Section headings are drawn in pixel columns the first time they are about to reach the
// screen: a stepped clip, not a fade, so the letterforms arrive the way a dithered display
// writes them. Only headings still below the fold are armed, so nothing ever flashes
// clipped, and nothing is armed while the intro still covers the page.
let headingsArmed = false;
// Reads the armed clip back before releasing it, so the wipe animates even when the
// document is in a background tab and requestAnimationFrame is not running.
function drawIn(heading) {
  if (!heading) return;
  heading.dataset.reveal = 'armed';
  void heading.getBoundingClientRect();
  heading.dataset.reveal = 'seen';
}
function armHeadings() {
  if (headingsArmed) return;
  if (document.documentElement.classList.contains('intro-open')) return;
  if (reducedMotion.matches || !('IntersectionObserver' in window)) return;
  headingsArmed = true;
  const io = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      io.unobserve(entry.target);
      drawIn(entry.target);
    }
  }, { threshold: 0, rootMargin: '0px 0px -8% 0px' });
  for (const heading of document.querySelectorAll('main h2.ph-headline')) {
    if (heading.getBoundingClientRect().top < innerHeight) continue;
    io.observe(heading);
  }
}
armHeadings();

// Purdue Hackers navbar mobile menu.
for (const navbar of document.querySelectorAll('[data-ph-navbar]')) {
  const toggle = navbar.querySelector('[data-ph-navbar-toggle]');
  const menu = navbar.querySelector('[data-ph-navbar-menu]');
  if (!toggle || !menu) continue;
  const setMenu = (open) => {
    toggle.setAttribute('aria-expanded', String(open));
    toggle.setAttribute('aria-label', open ? 'Close menu' : 'Open menu');
    menu.toggleAttribute('data-open', open);
    menu.setAttribute('aria-hidden', String(!open));
    menu.inert = !open;
    navbar.toggleAttribute('data-menu-open', open);
    document.documentElement.style.overflow = open ? 'hidden' : '';
  };
  setMenu(false);
  toggle.addEventListener('click', () => {
    const open = toggle.getAttribute('aria-expanded') !== 'true';
    setMenu(open);
    sfx.play(open ? 'open' : 'close');
  });
  menu.addEventListener('click', (event) => {
    if (event.target.closest('a')) setMenu(false);
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') setMenu(false);
  });
  const desktopQuery = matchMedia('(min-width: 768px)');
  const closeOnDesktop = () => { if (desktopQuery.matches) setMenu(false); };
  if (desktopQuery.addEventListener) desktopQuery.addEventListener('change', closeOnDesktop);
  else desktopQuery.addListener(closeOnDesktop);
}

// Purdue Hackers theme toggle. Middle-click follows the system theme.
const themeKey = 'ph-theme';
const getTheme = () => {
  try {
    const saved = localStorage.getItem(themeKey);
    if (saved === 'light' || saved === 'dark') return saved;
  } catch {}
  return matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
};
const applyTheme = (theme) => document.documentElement.classList.toggle('dark', theme === 'dark');
const setTheme = (theme) => {
  try {
    if (theme) localStorage.setItem(themeKey, theme);
    else localStorage.removeItem(themeKey);
  } catch {}
  applyTheme(getTheme());
};
const toggleTheme = (button) => {
  const next = getTheme() === 'dark' ? 'light' : 'dark';
  if (reducedMotion.matches || typeof document.startViewTransition !== 'function') {
    setTheme(next);
    return;
  }
  const rect = button.getBoundingClientRect();
  const x = rect.left + rect.width / 2;
  const y = rect.top + rect.height / 2;
  const radius = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  const transition = document.startViewTransition(() => setTheme(next));
  transition.ready.then(() => {
    document.documentElement.animate(
      { clipPath: [`circle(0px at ${x}px ${y}px)`, `circle(${radius}px at ${x}px ${y}px)`] },
      { duration: 300, easing: 'cubic-bezier(0.23, 1, 0.32, 1)', pseudoElement: '::view-transition-new(root)' },
    );
  }).catch(() => {});
};
for (const button of document.querySelectorAll('[data-ph-theme-toggle]')) {
  button.addEventListener('click', () => toggleTheme(button));
  button.addEventListener('auxclick', (event) => {
    if (event.button === 1) { setTheme(null); sfx.play('toggle'); }
  });
}
matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => applyTheme(getTheme()));

// Copy command buttons.
async function copyText(text) {
  if (navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {}
  }
  const area = document.createElement('textarea');
  area.value = text;
  area.setAttribute('readonly', '');
  area.style.position = 'fixed';
  area.style.opacity = '0';
  document.body.append(area);
  area.select();
  let ok = false;
  try { ok = document.execCommand('copy'); } catch {}
  area.remove();
  return ok;
}
for (const button of document.querySelectorAll('.copy-btn')) {
  const label = button.textContent;
  button.setAttribute('aria-live', 'polite');
  button.addEventListener('click', async () => {
    const ok = await copyText(button.dataset.copy || '');
    if (button._copyTimer) clearTimeout(button._copyTimer);
    button.classList.toggle('is-copied', ok);
    button.textContent = ok ? 'Copied' : 'Copy failed';
    button._copyTimer = setTimeout(() => {
      button.textContent = label;
      button.classList.remove('is-copied');
    }, 1600);
  });
}

// Wrapped-style intro.
const intro = el('intro');
const introStage = el('intro-stage');
const introProgress = el('intro-progress-fill');
const introSkip = el('intro-skip');
const introSeenKey = 'ph-intro-seen';
let introRun = 0;
let introCloseTimer = 0;

function hasSeenIntro() {
  try { return localStorage.getItem(introSeenKey) === '1'; } catch { return false; }
}
function markIntroSeen() {
  try { localStorage.setItem(introSeenKey, '1'); } catch {}
}

const gliderHtml = '<svg viewBox="0 0 3 3" xmlns="http://www.w3.org/2000/svg" shape-rendering="crispEdges" aria-hidden="true" focusable="false"><rect x="1" y="0" width="1" height="2" fill="currentColor"/><rect x="2" y="1" width="1" height="2" fill="currentColor"/><rect x="0" y="2" width="1" height="1" fill="currentColor"/></svg>';

function setPageInert(inert) {
  for (const node of document.querySelectorAll('body > *:not(#intro)')) {
    if (node.tagName === 'SCRIPT' || node.tagName === 'STYLE') continue;
    node.inert = inert;
  }
}
function makeEl(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}
function addAnim(node, i) {
  node.classList.add('intro-anim');
  node.style.setProperty('--i', String(i));
  return node;
}
function createScene(tone) {
  const scene = makeEl('section', `intro-scene intro-scene--${tone}`);
  scene.dataset.tone = tone;
  scene.inert = true;
  scene.setAttribute('aria-hidden', 'true');
  introStage.append(scene);
  return scene;
}

function sceneCurtain() {
  const scene = createScene('black');
  scene.dataset.kind = 'curtain';
  scene.classList.add('intro-scene--curtain');
  scene.innerHTML = `<div class="intro-curtain-content">${gliderHtml}<h2 class="intro-curtain-title intro-anim" style="--i: 1">Purdue Hackers</h2><span class="intro-curtain-rule" aria-hidden="true"></span><p class="intro-curtain-presents intro-anim" style="--i: 3">Presents</p></div>`;
  scene.querySelector('svg').classList.add('intro-curtain-glider');
  return scene;
}
function sceneHook() {
  const scene = createScene('yellow');
  scene.dataset.kind = 'hook';
  scene.innerHTML = `<h2 class="intro-title intro-anim" style="--i: 0">Unlimited<br>Antigravity.</h2>`;
  return scene;
}
function sceneTurn() {
  const scene = createScene('cream');
  scene.dataset.kind = 'turn';
  scene.innerHTML = '<p class="intro-kicker intro-anim" style="--i: 0">So we did the math</p><h2 class="intro-title intro-anim" style="--i: 1">We counted<br>every token.</h2>';
  return scene;
}
function sceneTotal(total, contributors) {
  const scene = createScene('black');
  scene.dataset.kind = 'total';
  const number = makeEl('p', 'intro-number intro-pop', '0');
  number.id = 'intro-total';
  scene.append(
    addAnim(makeEl('p', 'intro-kicker', 'Community total'), 0),
    number,
  );
  return scene;
}
function sceneTopModel(models) {
  const sorted = models.slice().sort((a, b) => tokenCount(b.total) - tokenCount(a.total));
  const top = sorted[0];
  if (!top || tokenCount(top.total) <= 0) return null;
  const sum = sorted.reduce((acc, model) => acc + tokenCount(model.total), 0) || 1;
  const share = Math.min(100, tokenCount(top.total) / sum * 100);
  const scene = createScene('purple');
  scene.dataset.kind = 'model';
  const track = addAnim(makeEl('div', 'intro-track'), 3);
  const fill = makeEl('div', 'intro-track-fill');
  fill.style.width = `${Math.max(share, 1)}%`;
  track.append(fill);
  scene.append(
    addAnim(makeEl('p', 'intro-kicker', 'The model of the year'), 0),
    addAnim(makeEl('h2', 'intro-title intro-model-name', top.label || 'Unknown'), 1),
    addAnim(makeEl('p', 'intro-share', `${share >= 10 ? share.toFixed(0) : share.toFixed(1)}% of all tokens`), 2),
    track,
  );
  return scene;
}
function sceneBusiestDay(days) {
  const recent = days.slice().sort((a, b) => a.label.localeCompare(b.label)).slice(-30);
  if (!recent.length) return null;
  const max = Math.max(...recent.map(day => tokenCount(day.total)), 1);
  const peak = recent.reduce((best, day) => tokenCount(day.total) > tokenCount(best.total) ? day : best, recent[0]);
  const scene = createScene('pink');
  scene.dataset.kind = 'day';
  const bars = makeEl('div', 'intro-days');
  bars.setAttribute('aria-hidden', 'true');
  recent.forEach((day, index) => {
    const bar = makeEl('span', `intro-day${day.label === peak.label ? ' is-peak' : ''}`);
    bar.style.height = `${Math.max(tokenCount(day.total) / max * 100, 2)}%`;
    bar.style.setProperty('--i', String(index));
    bars.append(bar);
  });
  scene.append(
    addAnim(makeEl('p', 'intro-kicker', 'The busiest day'), 0),
    addAnim(makeEl('h2', 'intro-title intro-date', date.format(parsedDay(peak.label))), 1),
    addAnim(makeEl('p', 'intro-share', `${compact.format(tokenCount(peak.total))} tokens`), 2),
    bars,
  );
  return scene;
}
function scenePodium(leaders) {
  const top = leaders.slice().sort((a, b) => tokenCount(b.total) - tokenCount(a.total)).slice(0, 3);
  if (!top.length) return null;
  const scene = createScene('cream');
  scene.dataset.kind = 'podium';
  const list = makeEl('div', 'intro-podium');
  top.forEach((leader, index) => {
    const row = makeEl('div', 'intro-podium-row');
    row.style.setProperty('--i', String(index));
    row.append(
      makeEl('span', `intro-rank intro-rank--${index + 1}`, String(index + 1).padStart(2, '0')),
      makeEl('span', 'intro-name', leader.username),
      makeEl('span', 'intro-score', compact.format(tokenCount(leader.total))),
    );
    list.append(row);
  });
  scene.append(
    addAnim(makeEl('p', 'intro-kicker', 'Top of the leaderboard'), 0),
    addAnim(makeEl('h2', 'intro-title', 'Tokenmaxxers'), 1),
    list,
  );
  return scene;
}
function sceneClose() {
  const scene = createScene('black');
  scene.dataset.kind = 'close';
  scene.innerHTML = `${gliderHtml}<h2 class="intro-title intro-anim" style="--i: 1">AGY usage<span class="intro-dot">.</span></h2>`;
  scene.querySelector('svg').classList.add('intro-glider');
  const button = addAnim(makeEl('button', 'intro-btn', 'See the dashboard'), 2);
  button.type = 'button';
  button.addEventListener('click', closeIntro);
  scene.append(button);
  return scene;
}

function showScene(scenes, index) {
  scenes.forEach((scene, i) => {
    const active = i === index;
    scene.classList.toggle('is-active', active);
    scene.classList.toggle('is-leaving', i < index);
    scene.inert = !active;
    scene.setAttribute('aria-hidden', String(!active));
  });
  const tone = scenes[index]?.dataset.tone || 'black';
  intro.dataset.tone = tone;
  if (tone === 'black' || tone === 'cream') {
    intro.style.setProperty('--intro-ink', 'var(--foreground)');
    intro.style.setProperty('--intro-solid', 'var(--background)');
  } else if (tone === 'purple') {
    intro.style.setProperty('--intro-ink', 'var(--ph-cream)');
    intro.style.setProperty('--intro-solid', 'var(--ph-black)');
  } else {
    intro.style.setProperty('--intro-ink', 'var(--ph-black)');
    intro.style.setProperty('--intro-solid', 'var(--ph-cream)');
  }
}

function setProgress(value, ms) {
  introProgress.style.transition = `transform ${ms}ms linear`;
  introProgress.style.transform = `scaleX(${value})`;
}

function closeIntro() {
  if (intro.hidden) return;
  introRun += 1;
  clearTimeout(introCloseTimer);
  document.documentElement.classList.remove('intro-open');
  setPageInert(false);
  armHeadings();
  // the curtain lifts and the headline is drawn in its columns: the intro hands off to
  // the sentence it was announcing, starting once the curtain has cleared the headline
  if (!reducedMotion.matches) {
    setTimeout(() => { if (intro.hidden || intro.classList.contains('is-closing')) drawIn(document.querySelector('main h1.ph-headline')); }, 200);
  }
  introProgress.style.transition = 'transform 200ms linear';
  introProgress.style.transform = 'scaleX(1)';
  if (reducedMotion.matches) {
    intro.hidden = true;
    intro.classList.remove('is-static', 'is-closing');
  } else {
    intro.classList.add('is-closing');
    introCloseTimer = setTimeout(() => {
      intro.hidden = true;
      intro.classList.remove('is-closing');
    }, 520);
  }
  const action = document.querySelector('main .ph-dither-btn');
  if (action) action.focus({ preventScroll: true });
}

function startStaticIntro({ force = false } = {}) {
  if (!intro || !intro.hidden) return;
  if (!force && hasSeenIntro()) return;
  markIntroSeen();
  clearTimeout(introCloseTimer);
  introRun += 1;
  introStage.replaceChildren();
  intro.classList.remove('is-closing');
  intro.classList.add('is-static');
  intro.style.setProperty('--intro-ink', 'var(--foreground)');
  intro.style.setProperty('--intro-solid', 'var(--background)');
  introProgress.style.transition = 'none';
  introProgress.style.transform = 'scaleX(1)';
  const scene = createScene('black');
  scene.innerHTML = `${gliderHtml}<p class="intro-kicker intro-anim">Purdue Hackers presents</p><h2 class="intro-title intro-anim">Unlimited<br>Antigravity.</h2>`;
  scene.querySelector('svg').classList.add('intro-glider');
  const button = makeEl('button', 'intro-btn intro-anim', 'See the dashboard');
  button.type = 'button';
  button.addEventListener('click', closeIntro);
  scene.append(button);
  intro.hidden = false;
  document.documentElement.classList.add('intro-open');
  setPageInert(true);
  showScene([scene], 0);
  button.focus({ preventScroll: true });
}

async function startIntro({ force = false } = {}) {
  if (!intro || !intro.hidden) return;
  if (!force && hasSeenIntro()) return;
  if (reducedMotion.matches) {
    startStaticIntro({ force });
    return;
  }
  markIntroSeen();
  clearTimeout(introCloseTimer);
  introRun += 1;
  const run = introRun;
  introStage.replaceChildren();
  intro.classList.remove('is-closing', 'is-static');
  introProgress.style.transition = 'none';
  introProgress.style.transform = 'scaleX(0)';
  intro.hidden = false;
  document.documentElement.classList.add('intro-open');
  setPageInert(true);
  introSkip.focus({ preventScroll: true });
  // Try to start audio now; if the browser blocks it, the first click or key
  // during the intro unlocks sound for the remaining scenes.
  sfx.unlock();

  const scenes = [sceneCurtain(), sceneHook(), sceneTurn()];
  const beat = async (index, ms, onEnter) => {
    if (run !== introRun) return false;
    showScene(scenes, index);
    const kind = scenes[index]?.dataset.kind;
    if (kind) sfx.play(`intro-${kind}`);
    setProgress(Math.min(1, (index + 1) / Math.max(scenes.length, 8)), ms);
    if (onEnter) onEnter();
    await new Promise(resolve => setTimeout(resolve, ms));
    return run === introRun;
  };
  const timeout = ms => new Promise(resolve => setTimeout(() => resolve(null), ms));

  if (!(await beat(0, 1500))) return;
  if (!(await beat(1, 1600))) return;

  if (run !== introRun) return;
  showScene(scenes, 2);
  setProgress(3 / 8, 1200);
  const beat2Start = performance.now();
  const stats = latestStats || await Promise.race([statsReady.promise, timeout(6000)]);
  if (run !== introRun) return;
  if (!stats) {
    closeIntro();
    return;
  }
  const leaders = latestLeaders || await Promise.race([leadersReady.promise, timeout(2000)]);
  if (run !== introRun) return;
  const hold = Math.max(0, 1200 - (performance.now() - beat2Start));
  if (hold) await new Promise(resolve => setTimeout(resolve, hold));
  if (run !== introRun) return;

  const totals = stats.totals;
  const total = tokenCount(totals.input) + tokenCount(totals.cache_read) + tokenCount(totals.output);
  scenes.push(sceneTotal(total, tokenCount(totals.users)));
  const topScene = sceneTopModel(stats.by_model || []);
  if (topScene) scenes.push(topScene);
  const dayScene = sceneBusiestDay(stats.by_day || []);
  if (dayScene) scenes.push(dayScene);
  const podiumScene = scenePodium(Array.isArray(leaders) ? leaders : []);
  if (podiumScene) scenes.push(podiumScene);
  scenes.push(sceneClose());

  let index = 3;
  if (!(await beat(index, 1700, () => animateValue(el('intro-total'), total, compact.format, 1400)))) return;
  index += 1;
  while (index < scenes.length - 1) {
    if (!(await beat(index, 1300))) return;
    index += 1;
  }
  if (!(await beat(scenes.length - 1, 1300))) return;
  if (run === introRun) closeIntro();
}

introSkip.addEventListener('click', closeIntro);
document.addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && intro && !intro.hidden) closeIntro();
});
el('replay-intro')?.addEventListener('click', () => startIntro({ force: true }));

el('refresh').addEventListener('click', refreshLeaderboard);
refreshLeaderboard();
setInterval(() => { if (!document.hidden) refreshLeaderboard(); }, 60000);
el('refresh').addEventListener('click', refresh);
refresh();
startIntro();
