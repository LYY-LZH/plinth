// The guide bar's progress (item 365). A task row that is finished lets its words go, its rounded ground gathers into
// the icon dot, and that dot flies — with a little momentum, along a curve — into the next free place of the progress
// rail, while the row after it moves up into the place it left and takes focus. When the last node has landed the
// nodes gather into one short capsule with a check, which holds for a moment and then unfolds into the real primary
// action.
//
// What this module decides, and what it must never decide:
//   * onboarding.js says which step is on screen; nothing here reads the saved onboarding step, so a resumed or
//     replayed guide claims nothing it did not do in this session.
//   * A node is earned by a stage this session itself walked and has now moved beyond, and only when the step it
//     moved to is a milestone of the run. An error, a wait, a cancellation, a recovery, the answer of a diagnose,
//     Back, Skip and a repeated store refresh earn nothing, take nothing away and replay nothing: a download that
//     was resumed and then cancelled or failed earns nothing, because this session never walked the stages before
//     it and a failure completes nothing.
//   * The state is committed at once and the travel is dressing. Every piece made here is `aria-hidden` and
//     `pointer-events: none` (css/guide.css), so nothing in it can take a click, and an interruption settles the
//     state it was flying to instead of leaving a half-finished picture.
//   * With reduced motion nothing travels: the nodes are simply filled.
const STAGES = ['find', 'prepare', 'progress', 'chat'];
// The real stages of a first run, by the guide's own step ids. Ids that are not a stage of the run (a help topic,
// a parameter page, a log page) are not here: they claim nothing.
const STAGE_OF = {
  find: 0, import: 0, library: 0, indexing: 0, libraryError: 0,
  prepare: 1,
  progress: 2, waiting: 2, failed: 2,
  chat: 3, running: 3,
};
// The steps that are a milestone of the run: only these complete the stages before them. Everything else — an error,
// a wait, a cancellation, a recovery, the answer of a diagnose — completes nothing, whatever stage it sits in.
const MILESTONE = { prepare: 1, progress: 2, chat: 3, running: 3 };
// The row that waits behind the current one. Only where the guide's own order says what comes next.
const NEXT_TASK = { find: 'prepare', import: 'prepare', library: 'prepare', prepare: 'progress', progress: 'chat' };
const ICON = {
  find: 'search', import: 'folder', library: 'folder', indexing: 'folder', libraryError: 'warning',
  prepare: 'prepare', progress: 'download', waiting: 'clock', failed: 'warning',
  chat: 'chat', running: 'start', done: 'check',
};

export const stageCount = STAGES.length;
/** The stage a step belongs to; `done` is the end of the run; anything else is a branch and claims nothing. */
export const stageOf = (id) => (id === 'done' ? STAGES.length : Object.hasOwn(STAGE_OF, id) ? STAGE_OF[id] : null);
/** The task row that waits behind this one, or null when the guide's own order does not say. */
export const nextTask = (id) => NEXT_TASK[id] || null;
export const iconOf = (id) => ICON[id] || 'info';
/**
 * The nodes a guide that has already shown the stages in `walked` and earned the ones in `earned` earns by now
 * showing `id`: one for every stage this session itself walked and has now moved beyond, and only when `id` is a
 * milestone of the run. A stage the session never showed is never claimed for it, so a resumed run, a cancelled or
 * failed transfer and the answer of a diagnose back-fill nothing.
 */
export const nodesFor = (walked, earned, id) => {
  const s = id === 'done' ? STAGES.length : Object.hasOwn(MILESTONE, id) ? MILESTONE[id] : null;
  if (s == null) return [];
  const out = [];
  for (let k = 0; k < Math.min(s, STAGES.length); k++) if (walked[k] && !earned[k]) out.push(k);
  return out;
};

const icon = (name) => `<svg class="icon sm" aria-hidden="true" focusable="false"><use href="vendor/sprite.svg#i-${name}"/></svg>`;

/* ---------- state ---------- */
const none = () => STAGES.map(() => false);
let walked = none();  // the stages this session has shown
let earned = none();  // the nodes this session has proved (committed the moment the guide moves)
let landed = none();  // the nodes the rail already shows; one that is still flying lands later
let flying = [];      // the nodes a flight is carrying; an interruption lands them at once
let lastId = null;
let snap = null;      // where the row on screen was before the last repaint
let generation = 0;   // a superseded flight must not land on the picture that replaced it
let live = { anims: [], els: [] };
let spent = false;    // the rail has become the primary action: it is not drawn again
let gated = null;
const timers = new Set();    // the bar whose next row is still waiting for the finished row's words to go

const reduced = () => !!(typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
const tok = (name) => (typeof getComputedStyle === 'function' ? getComputedStyle(document.documentElement).getPropertyValue(name).trim() : '');
const ms = (name) => parseFloat(tok(name)) || 0;
const curve = (name) => tok(name) || 'linear';
const box = (el) => {
  const r = el.getBoundingClientRect();
  return { left: r.left, top: r.top, width: r.width, height: r.height };
};
const track = (anim, el) => { if (anim) live.anims.push(anim); if (el) live.els.push(el); return anim; };
const count = (nodes) => nodes.filter(Boolean).length;
/** A deadline for a flight: an animation that never reports back (a window that stopped painting) still settles. */
const deadline = (fn, wait) => {
  const t = setTimeout(() => { timers.delete(t); fn(); }, wait);
  if (typeof t === 'object' && t.unref) t.unref();
  timers.add(t);
  return t;
};

/** Forgets a session: a new guide, a dismissal, a replay. Nothing earned carries over. */
export function reset() {
  finish();
  walked = none(); earned = none(); landed = none(); lastId = null; snap = null; spent = false;
}
/** What the rail knows right now (the repaint and the tests read this, nothing else). */
export const progress = () => ({ earned: count(earned), landed: count(landed), total: STAGES.length, nodes: [...earned], shown: [...landed] });
/** The rail's markup. `hidden` is a replay: a replayed topic claims nothing, so it shows no progress at all. */
export const railHtml = (hidden) => (hidden || spent ? ''
  : `<div class="guide-rail" aria-hidden="true">${STAGES.map((s, i) => `<i class="guide-dot${landed[i] ? ' is-done' : ''}" data-stage="${i}">${icon(iconOf(s))}</i>`).join('')}</div>`);

/** Remembers where the row on screen is, before onboarding.js replaces the bar's markup. */
export function capture(dock) {
  const row = dock?.querySelector?.('.guide-row.is-current');
  if (!row) { snap = null; return; }
  const ico = row.querySelector('.guide-row-ico') || row;
  const next = dock.querySelector('.guide-row.is-next');
  snap = {
    row: box(row),
    ico: box(ico),
    icon: ico.innerHTML || '',
    text: row.querySelector('.guide-text')?.innerHTML || '',
    next: next ? box(next) : null,
  };
}

/**
 * The guide moved to `id` and has repainted. Earns what that move proves, and travels only for what is new.
 * Returns the number of nodes the move earned (0 for a repeat, a branch, Back, a recovery or a failure).
 */
export function advance(dock, id, { replay = false } = {}) {
  const changed = id !== lastId;
  lastId = id;
  if (!changed) { snap = null; return 0; }
  const s = snap;
  snap = null;
  // A guide that was opened to look again claims nothing at all: it does not even walk a stage.
  if (replay) return 0;
  const gained = nodesFor(walked, earned, id);
  const stage = stageOf(id);
  if (stage != null) walked[stage] = true;
  for (const i of gained) earned[i] = true;
  if (!gained.length) {
    // A move that proves nothing still ends a capsule that was stretching over the bar.
    if (live.els.length) { finish(); paintDots(dock); }
    return 0;
  }
  // A superseded flight settles at once, with the nodes it was carrying; this move's own nodes then travel.
  if (live.anims.length || flying.length) finish();
  if (!dock || reduced() || !s || typeof document === 'undefined' || !dock.animate) {
    for (const i of gained) landed[i] = true;
    paintDots(dock);
    if (id === 'done') settle(dock);
    return gained.length;
  }
  fly(dock, gained, id, s);
  return gained.length;
}

/** The next row stays out of sight until the finished row's words are gone. The gate lives on the bar, so a repaint
 *  of the bar's markup (a language change, a target that is not there) cannot let the two rows overlap. */
function gate(dock, on) {
  if (on) { if (dock?.dataset) { dock.dataset.guideIn = '1'; gated = dock; } return; }
  if (gated?.dataset) delete gated.dataset.guideIn;
  gated = null;
}

/** Stops every flight at once and leaves the state it was flying to in place. */
function finish() {
  generation += 1;
  for (const t of timers) clearTimeout(t);
  timers.clear();
  gate(null, false);
  for (const a of live.anims) { try { a.cancel(); } catch { /* already finished */ } }
  for (const el of live.els) el.remove?.();
  live = { anims: [], els: [] };
  for (const i of flying) landed[i] = true;
  flying = [];
}

function paintDots(dock) {
  if (!dock?.querySelectorAll) return;
  [...dock.querySelectorAll('.guide-dot')].forEach((d, i) => d.classList.toggle('is-done', !!landed[i]));
}

/* ---------- one completed row -> the nodes it proved ---------- */
function fly(dock, nodes, id, s) {
  const gen = generation;
  flying = nodes;
  const slots = [...dock.querySelectorAll('.guide-dot')];
  const enter = curve('--motion-ease-enter'), move = curve('--motion-ease-move'), exit = curve('--motion-ease-exit');

  // The row that is finished stays where it was while its words go; its rounded ground gathers into the icon's box.
  gate(dock, true);
  const ghost = document.createElement('div');
  ghost.className = 'guide-ghost';
  ghost.setAttribute('aria-hidden', 'true');
  ghost.style.cssText = `left:${s.row.left}px;top:${s.row.top}px;width:${s.row.width}px;height:${s.row.height}px`;
  ghost.innerHTML = `<div class="guide-ghost-row"><span class="guide-row-ico">${s.icon}</span><div class="guide-text">${s.text.replace(/sid="[^"]*"/g, '')}</div></div>`;
  const ground = document.createElement('i');
  ground.className = 'guide-ghost guide-ghost-ground';
  ground.setAttribute('aria-hidden', 'true');
  ground.style.cssText = `left:${s.row.left}px;top:${s.row.top}px;width:${s.row.width}px;height:${s.row.height}px`;
  document.body.appendChild(ground);
  document.body.appendChild(ghost);
  live.els.push(ghost, ground);

  // The finished row's words go for good: the fade is held (never snaps back) and the words themselves are then
  // removed, so nothing of the old step can sit over the row that takes its place before the flight has landed.
  const words = ghost.firstElementChild;
  const gone = () => { words?.remove?.(); };
  const fade = words?.animate ? track(words.animate([{ opacity: 1 }, { opacity: 0 }], { duration: ms('--motion-short'), easing: exit, fill: 'forwards' }), null) : null;
  if (fade) fade.finished.then(gone, () => {}); else gone();
  deadline(gone, ms('--motion-short') + ms('--motion-instant'));

  const gx = s.ico.left - s.row.left, gy = s.ico.top - s.row.top;
  const sx = Math.max(0.05, s.ico.width / Math.max(1, s.row.width)), sy = Math.max(0.05, s.ico.height / Math.max(1, s.row.height));
  track(ground.animate([
    { transform: 'translate3d(0, 0, 0) scale(1, 1)' },
    { transform: `translate3d(${gx}px, ${gy}px, 0) scale(${sx}, ${sy})` },
  ], { duration: ms('--motion-base'), easing: move, fill: 'forwards' }), null);

  // Each node this move proved leaves that dot and lands in its own place of the rail.
  const stagger = ms('--motion-stagger');
  let last = null;
  nodes.forEach((node, i) => {
    const slot = slots[node];
    if (!slot) return;
    const to = box(slot);
    const chip = document.createElement('span');
    chip.className = 'guide-dot is-done guide-ghost';
    chip.setAttribute('aria-hidden', 'true');
    chip.innerHTML = slot.innerHTML || s.icon;
    chip.style.cssText = `left:${s.ico.left}px;top:${s.ico.top}px;width:${s.ico.width}px;height:${s.ico.height}px`;
    document.body.appendChild(chip);
    live.els.push(chip);
    // The dot is there as the words go; it leaves only when the ground has gathered into it.
    track(chip.animate([{ opacity: 0 }, { opacity: 1 }], { duration: ms('--motion-short'), easing: enter, fill: 'forwards' }), null);
    const dx = to.left - s.ico.left, dy = to.top - s.ico.top;
    // x leads and y catches up: the dot travels along a curve, not a straight line, and settles with a little damping.
    const anim = chip.animate([
      { transform: 'translate3d(0, 0, 0)' },
      { transform: `translate3d(${dx * 0.62}px, ${dy * 0.22}px, 0)`, offset: 0.55 },
      { transform: `translate3d(${dx}px, ${dy}px, 0)` },
    ], { duration: ms('--motion-long'), delay: ms('--motion-base') + i * stagger, easing: curve('--motion-spring-selection'), fill: 'both' });
    track(anim, null);
    last = anim;
  });

  // The row that waited behind it moves up into the place the finished one left, once the finished row's words are gone.
  const cur = dock.querySelector('.guide-row.is-current');
  if (cur?.animate) {
    const a = box(cur);
    const from2 = s.next || { left: a.left, top: a.top + a.height, width: a.width, height: a.height };
    cur.animate([
      { transform: `translate3d(${from2.left - a.left}px, ${from2.top - a.top}px, 0)` },
      { transform: 'translate3d(0, 0, 0)' },
    ], { duration: ms('--motion-medium'), delay: ms('--motion-short'), easing: enter, fill: 'backwards' });
    // The row that now waits behind it appears only when the row above has left the place it shares with it.
    const next = dock.querySelector('.guide-row.is-next');
    if (next?.animate) next.animate([{ opacity: 0 }, { opacity: 1 }], { duration: ms('--motion-short'), delay: ms('--motion-short') + ms('--motion-medium'), easing: enter, fill: 'backwards' });
  }

  if (!last) { finish(); paintDots(dock); return; }
  let landedOnce = false;
  const land = () => {
    if (gen !== generation || landedOnce) return;
    landedOnce = true;
    for (const t of timers) clearTimeout(t);
    timers.clear();
    for (const el of live.els) el.remove?.();
    live = { anims: [], els: [] };
    gate(dock, false);
    for (const i of nodes) landed[i] = true;
    flying = [];
    paintDots(dock);
    if (id === 'done') settle(dock);
  };
  last.finished.then(land, () => {});
  deadline(land, ms('--motion-base') + ms('--motion-long') + nodes.length * ms('--motion-stagger') + ms('--motion-expressive'));
}

/* ---------- the last node -> a capsule with a check -> the real primary action ---------- */
// The beats, all from the shared motion tokens (the reference recording: the last node lands, the nodes gather, the
// check is there, it holds, and only then does the capsule unfold into the real control):
//   gather   --motion-expressive after the landing, so the rail is read before it moves
//   capsule  --motion-base       the nodes gather into one place and the short capsule with its check is there
//   hold     --motion-expressive the check is on the short capsule, alone, long enough to be seen
//   unfold   --motion-long       the capsule stretches into the real primary action, in step with the bar's own shift:
//                                a wide bar is a long crossing, and a short beat would read as a jump
//   let go   --motion-short      the capsule fades and the real control's own words are there
function settle(dock) {
  const rail = dock?.querySelector?.('.guide-rail');
  const primary = dock?.querySelector?.('[data-guide-primary]');
  const dots = rail ? [...rail.querySelectorAll('.guide-dot')] : [];
  if (!rail || !primary || !dots.length || reduced() || typeof document === 'undefined' || !primary.animate) return;
  const gen = generation;
  const move = curve('--motion-ease-move'), enter = curve('--motion-ease-enter');
  const beat = ms('--motion-expressive'), gather = ms('--motion-base'), appear = ms('--motion-short'),
    hold = ms('--motion-expressive'), unfold = ms('--motion-long'), release = ms('--motion-short');
  const tGather = beat, tCheck = tGather + gather, tUnfold = tCheck + hold;

  // The nodes gather into the place nearest the real action, so the capsule has as little of the bar to cross as this
  // window allows.
  const last = box(dots[dots.length - 1]);
  const H0 = last.height, W0 = H0 * 2;   // the short capsule: two dots wide, one dot high
  const S = { left: last.left - H0, top: last.top, width: W0, height: H0 };
  const H1 = box(primary).height;
  dots.forEach((d, i) => {
    if (i === dots.length - 1 || !d.animate) return;
    const r = box(d);
    track(d.animate([
      { transform: 'translate3d(0, 0, 0)' },
      { transform: `translate3d(${last.left - r.left}px, ${last.top - r.top}px, 0)` },
    ], { duration: gather, delay: tGather, easing: move, fill: 'forwards' }), null);
  });

  // The capsule: two round ends and the ground between them, so a stretch never squashes the ends. It is drawn where
  // the nodes gathered and is moved only by a transform, so it never touches the layout under it.
  const cap = document.createElement('div');
  cap.className = 'guide-ghost guide-capsule';
  cap.setAttribute('aria-hidden', 'true');
  cap.style.cssText = `left:${S.left}px;top:${S.top}px;width:${S.width}px;height:${S.height}px`;
  const parts = [
    { cls: 'cap', rect: { left: 0, top: 0, width: H0, height: H0 } },
    { cls: 'cap', rect: { left: W0 - H0, top: 0, width: H0, height: H0 } },
    { cls: 'mid', rect: { left: H0 / 2, top: 0, width: Math.max(1, W0 - H0), height: H0 } },
  ].map((p) => {
    const el = document.createElement('i');
    el.className = `guide-capsule-${p.cls}`;
    el.style.cssText = `left:${p.rect.left}px;top:${p.rect.top}px;width:${p.rect.width}px;height:${p.rect.height}px`;
    cap.appendChild(el);
    return { el, rect: p.rect };
  });
  const cs = parseFloat(tok('--size-icon-sm')) || 20;
  const check = document.createElement('span');
  check.className = 'guide-capsule-check';
  check.innerHTML = icon('check');
  check.style.cssText = `left:${(W0 - cs) / 2}px;top:${(H0 - cs) / 2}px;width:${cs}px;height:${cs}px`;
  cap.appendChild(check);
  document.body.appendChild(cap);
  live.els.push(cap);
  // It comes in as the nodes arrive, so the gathering reads as one motion.
  track(cap.animate([{ opacity: 0 }, { opacity: 1 }], { duration: appear, delay: tCheck - appear, easing: enter, fill: 'both' }), null);

  // The unfold is measured when it starts: the rail is spent by then, so the capsule aims at the place the real
  // control has after the bar has shifted, and the two arrive together.
  const stretch = () => {
    if (gen !== generation) return;
    spent = true;
    const movers = [dock.querySelector('.guide-row.is-current'), dock.querySelector('.guide-actions')].filter(Boolean);
    const before = movers.map((el) => [el, box(el)]);
    rail.remove?.();
    const F = box(primary);
    const ends = [
      { left: F.left - S.left, top: F.top - S.top, width: H1, height: H1 },
      { left: F.left - S.left + F.width - H1, top: F.top - S.top, width: H1, height: H1 },
      { left: F.left - S.left + H1 / 2, top: F.top - S.top, width: Math.max(1, F.width - H1), height: H1 },
    ];
    const to = (from, end) => `translate3d(${end.left - from.left}px, ${end.top - from.top}px, 0) scale(${Math.max(0.05, end.width / Math.max(1, from.width))}, ${Math.max(0.05, end.height / Math.max(1, from.height))})`;
    for (const [i, p] of parts.entries()) {
      track(p.el.animate([{ transform: 'translate3d(0, 0, 0) scale(1, 1)' }, { transform: to(p.rect, ends[i]) }],
        { duration: unfold, easing: move, fill: 'forwards' }), null);
    }
    // The check rides the capsule and lets go of it as the real control's own words take over.
    const cx = (F.left + F.width / 2) - (S.left + W0 / 2), cy = (F.top + F.height / 2) - (S.top + H0 / 2);
    const checkAnim = track(check.animate([
      { transform: 'translate3d(0, 0, 0)', opacity: 1 },
      { transform: `translate3d(${cx}px, ${cy}px, 0)`, opacity: 1, offset: 0.55 },
      { transform: `translate3d(${cx}px, ${cy}px, 0)`, opacity: 0 },
    ], { duration: unfold, easing: move, fill: 'forwards' }), null);
    // The bar glides into the place the rail leaves, in step with the capsule: the row never covers the actions
    // (css/guide.css keeps the real controls above it) and nothing of it takes a click.
    for (const [el, b] of before) {
      const a = box(el);
      const dx = b.left - a.left, dy = b.top - a.top;
      if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5 || !el.animate) continue;
      track(el.animate([{ transform: `translate3d(${dx}px, ${dy}px, 0)` }, { transform: 'translate3d(0, 0, 0)' }],
        { duration: unfold, easing: move }), null);
    }
    // The capsule lets go: the button was there, and clickable, all along, and its own words are there again.
    const fade = track(cap.animate([{ opacity: 1 }, { opacity: 0 }], { duration: release, delay: unfold, easing: enter, fill: 'forwards' }), null);
    let doneOnce = false;
    const done = () => {
      if (gen !== generation || doneOnce) return;
      doneOnce = true;
      cap.remove?.();
      live.els = live.els.filter((el) => el !== cap);
      live.anims = [];
    };
    (fade || checkAnim)?.finished?.then?.(done, () => {});
    deadline(done, unfold + release + ms('--motion-expressive'));
  };
  deadline(stretch, tUnfold);
}
