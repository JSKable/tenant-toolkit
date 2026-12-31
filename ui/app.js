'use strict';

const invoke = window.__TAURI__.core.invoke;
const listen = window.__TAURI__.event.listen;

// ------------------------------------------------------------------ utils
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

const ICONS = {
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  user: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  users: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0"/><path d="M16 4.5a3.5 3.5 0 0 1 0 7"/><path d="M18.5 14.5a6.5 6.5 0 0 1 3 5.5"/>',
  mail: '<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="m3.5 7 8.5 6 8.5-6"/>',
  userPlus: '<circle cx="10" cy="8" r="4"/><path d="M2.5 21a7.5 7.5 0 0 1 15 0"/><path d="M19 8v6M16 11h6"/>',
  userMinus: '<circle cx="10" cy="8" r="4"/><path d="M2.5 21a7.5 7.5 0 0 1 15 0"/><path d="M16 11h6"/>',
  bell: '<path d="M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9"/><path d="M10.3 21a1.94 1.94 0 0 0 3.4 0"/>',
  undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
  logout: '<path d="M15 4h3a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-3"/><path d="M10 17l-5-5 5-5"/><path d="M5 12h11"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>',
  moon: '<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>',
  copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>',
  external: '<path d="M14 4h6v6"/><path d="M20 4l-9 9"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  alert: '<path d="M12 3 2 20h20L12 3z"/><path d="M12 10v4M12 17h.01"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
  upload: '<path d="M12 15V4M7 9l5-5 5 5"/><path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  download: '<path d="M12 4v11M7 10l5 5 5-5"/><path d="M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3"/>',
  key: '<circle cx="8" cy="15" r="4"/><path d="M11 12l9-9M17 6l3 3M15 8l2 2"/>',
  eye: '<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  shield: '<path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6l8-3z"/>',
  sparkle: '<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/><path d="M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z"/>',
  briefcase: '<rect x="3" y="7" width="18" height="13" rx="2"/><path d="M8 7V5a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M3 13h18"/>',
  file: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8l-5-5z"/><path d="M14 3v5h5M9 13h6M9 17h6"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  badge: '<circle cx="12" cy="9" r="6"/><path d="M8.5 14 7 22l5-3 5 3-1.5-8"/>',
  list: '<path d="M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01"/>',
  chevrons: '<path d="m7 15 5 5 5-5M7 9l5-5 5 5"/>',
  refresh: '<path d="M20 11a8 8 0 0 0-14.9-3.5L4 9"/><path d="M4 4v5h5"/><path d="M4 13a8 8 0 0 0 14.9 3.5L20 15"/><path d="M20 20v-5h-5"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  lock: '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
  unlock: '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 7.5-2"/>',
  zap: '<path d="M13 2 4 14h7l-1 8 9-12h-7z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  dot: '<circle cx="12" cy="12" r="3"/>',
  activity: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
  phone: '<rect x="7" y="2.5" width="10" height="19" rx="2.5"/><path d="M11 18.5h2"/>',
  call: '<path d="M5 4h4l2 5-2.5 1.5a11 11 0 0 0 5 5L15 13l5 2v4a2 2 0 0 1-2 2A16 16 0 0 1 3 6a2 2 0 0 1 2-2"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M13.5 6.5l4 4"/>',
  laptop: '<rect x="4" y="5" width="16" height="11" rx="1.5"/><path d="M2 19h20"/>',
  power: '<path d="M12 3v8"/><path d="M6.3 6.8a8 8 0 1 0 11.4 0"/>',
  trash: '<path d="M4 7h16M10 11v6M14 11v6"/><path d="M6 7l1 13h10l1-13M9 7V4h6v3"/>',
  more: '<circle cx="5" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="19" cy="12" r="1.3"/>',
  eraser: '<path d="M4 20h16"/><path d="M14.5 4.5l5 5-8.5 8.5H6l-2.5-2.5z"/>',
  home: '<path d="M4 11 12 4l8 7"/><path d="M6 9.5V20h12V9.5"/><path d="M10 20v-5h4v5"/>',
  inbox: '<path d="M3 13h5l1.5 3h5L16 13h5"/><path d="M5.5 5h13L21 13v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-5z"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .8-1 1.5v.7M12 17h.01"/>',
};
const icon = (name, cls = '') => `<svg class="i ${cls}" viewBox="0 0 24 24">${ICONS[name] || ''}</svg>`;
function hydrateIcons(root = document) {
  $$('svg[data-icon]', root).forEach((s) => {
    s.setAttribute('viewBox', '0 0 24 24');
    s.innerHTML = ICONS[s.dataset.icon] || '';
  });
}

/**
 * Short message in the corner. Everything except `log: false` is also kept in the
 * notifications panel. `undo`: an async function; adds an Undo button for 8 seconds.
 * `actions`: [{ label, run }] buttons. The same message again while it's showing is
 * counted on it (×2) instead of stacking another one. Hovering keeps it open.
 */
function toast(msg, type = 'info', { undo, log = true, actions = [], title = '' } = {}) {
  const box = $('#toasts');
  const key = `${type}|${msg}`;
  const same = !undo && [...box.children].find((x) => !x.classList.contains('out') && x.dataset.key === key);
  if (same) {
    same.dataset.n = (+same.dataset.n || 1) + 1;
    $('.toast-n', same).textContent = `×${same.dataset.n}`;
    same.arm?.();
    if (log) logNote(msg, type);
    return;
  }
  const el = document.createElement('div');
  el.className = `toast ${type}`;
  el.dataset.key = key;
  el.innerHTML = icon(type === 'success' ? 'check' : type === 'error' ? 'alert' : 'info') + `<span ${title ? `title="${esc(title)}"` : ''}>${esc(msg)} <b class="toast-n"></b></span>`
    + (actions.length ? `<span class="toast-actions">${actions.map((a, i) => `<button class="btn sm ghost" data-ta="${i}">${esc(a.label)}</button>`).join('')}</span>` : '')
    + (undo ? `<button class="btn sm ghost toast-undo">${icon('undo', 'sm')}Undo</button>` : '');
  box.append(el);
  // At most three at a time; older ones are still in the notifications panel.
  [...box.children].filter((x) => !x.classList.contains('out')).slice(0, -3).forEach((x) => { x.classList.add('out'); setTimeout(() => x.remove(), 300); });
  const close = () => { el.classList.add('out'); setTimeout(() => el.remove(), 300); };
  let timer;
  el.arm = () => { clearTimeout(timer); timer = setTimeout(close, undo ? 8000 : actions.length || type === 'error' ? 7000 : 3000); };
  el.arm();
  el.addEventListener('mouseenter', () => clearTimeout(timer));
  el.addEventListener('mouseleave', () => el.arm());
  el.addEventListener('click', (e) => {
    const b = e.target.closest('[data-ta]');
    if (b) { actions[+b.dataset.ta].run(); close(); }
  });
  if (undo) {
    $('.toast-undo', el).addEventListener('click', async (e) => {
      e.currentTarget.disabled = true;
      clearTimeout(timer);
      try { await undo(); toast('Undone', 'success'); } catch (err) { toast(`Couldn't undo: ${err}`, 'error'); }
      close();
    });
  }
  if (log) logNote(msg, type);
}
const baseName = (p) => String(p).split(/[\\/]/).pop();
function openSaved(path, reveal = false) {
  invoke('open_saved', { path, reveal }).catch((e) => toast(String(e), 'error'));
}
/** "Saved name.xlsx" with Open and Show in folder; the full path is in the tooltip. */
function savedToast(path) {
  toast(`Saved ${baseName(path)}`, 'success', { title: path, actions: [{ label: 'Open', run: () => openSaved(path) }, { label: 'Show in folder', run: () => openSaved(path, true) }] });
}
/** The same, inline in a report's result. */
const savedLinks = (path) => `Saved as <b title="${esc(path)}">${esc(baseName(path))}</b>
  <span class="saved-links"><button class="btn sm ghost" data-saved="${esc(path)}">Open</button><button class="btn sm ghost" data-saved="${esc(path)}" data-reveal>Show in folder</button></span>`;

// ------------------------------------------------------------------ notifications panel
const notes = { items: JSON.parse(localStorage.getItem('tt-notes') || '[]'), unread: 0 };
function logNote(msg, type) {
  notes.items.unshift({ msg: String(msg), type, time: new Date().toISOString(), tenant: app.session?.tenantName || '' });
  notes.items.length = Math.min(notes.items.length, 80);
  localStorage.setItem('tt-notes', JSON.stringify(notes.items));
  if ($('#notes-panel')?.classList.contains('hidden')) notes.unread++;
  drawNotes();
}
function drawNotes() {
  const badge = $('#notes-count');
  if (!badge) return;
  badge.textContent = notes.unread > 9 ? '9+' : notes.unread;
  badge.classList.toggle('hidden', !notes.unread);
  const panel = $('#notes-panel');
  if (panel.classList.contains('hidden')) return;
  panel.innerHTML = `<div class="notes-head"><b>Notifications</b><span class="spacer"></span>
      ${notes.items.length ? '<button class="btn sm ghost" data-notes-clear>Clear</button>' : ''}</div>
    <div class="notes-list">${notes.items.length ? notes.items.map((n) => `<div class="note ${n.type}">
      ${icon(n.type === 'success' ? 'check' : n.type === 'error' ? 'alert' : 'info', 'sm')}
      <div><div>${esc(n.msg)}</div><span class="sub">${esc(ago(n.time))}${n.tenant ? ' · ' + esc(n.tenant) : ''}</span></div></div>`).join('')
      : '<div class="picker-msg">Nothing yet. Results of background work, like Exchange steps for new accounts, show up here.</div>'}</div>`;
}
function toggleNotes(force) {
  const panel = $('#notes-panel');
  const open = force ?? panel.classList.contains('hidden');
  panel.classList.toggle('hidden', !open);
  if (open) { notes.unread = 0; drawNotes(); }
  drawNotes();
}

async function copy(text, label = 'Copied to clipboard') {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const ta = document.createElement('textarea');
    ta.value = text;
    document.body.append(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }
  toast(label, 'success', { log: false });
}

/** Generic modal. `actions`: [{label, value, kind: 'primary'|'danger'|''}]. Resolves with the clicked value (null on cancel). */
function openModal({ title, body, actions = [{ label: 'Close', value: null }], wide = false, onMount, page }) {
  if (page) return openReportPage({ page, title, body, actions, onMount });
  return new Promise((resolve) => {
    const back = document.createElement('div');
    back.className = 'modal-back';
    const tenant = app.session ? `<div class="modal-tenant" title="The tenant this applies to"><span class="tdot"></span>${esc(app.session.tenantName || app.session.tenantId)}</div>` : '';
    back.innerHTML = `<div class="card modal ${wide ? 'wide' : ''}">${tenant}<h3>${esc(title)}</h3><div class="modal-body">${body}</div>
      <div class="row">${actions.map((a, i) => `<button class="btn ${a.kind || ''}" data-a="${i}">${esc(a.label)}</button>`).join('')}</div></div>`;
    const done = (v) => {
      back.remove();
      document.removeEventListener('keydown', onKey);
      resolve(v);
    };
    const onKey = (e) => { if (e.key === 'Escape') done(null); };
    back.addEventListener('mousedown', (e) => { if (e.target === back) done(null); });
    back.addEventListener('click', (e) => {
      const b = e.target.closest('[data-a]');
      if (!b) return;
      const a = actions[+b.dataset.a];
      const v = typeof a.value === 'function' ? a.value(back) : a.value;
      if (v !== undefined) done(v);
    });
    document.addEventListener('keydown', onKey);
    document.body.append(back);
    onMount?.(back);
    (back.querySelector('.btn.primary, .btn.danger') || back.querySelector('[data-a]')).focus({ preventScroll: true });
  });
}
/**
 * A report as a page in Reports rather than a dialog: room for its results, and it stays
 * there while you visit other pages. "All reports" keeps the last result to come back to.
 * Close and Cancel actions are left out: the back button does that.
 */
const reportPages = {};
function openReportPage({ page, title, body, actions, onMount }) {
  return new Promise((resolve) => {
    showView('reports');
    closeReportPage(true);
    const el = document.createElement('div');
    el.className = 'report-page';
    el.dataset.page = page;
    el.resolve = resolve;
    const tenant = app.session ? `<div class="modal-tenant" title="The tenant this report is for"><span class="tdot"></span>${esc(app.session.tenantName || app.session.tenantId)}</div>` : '';
    el.innerHTML = `<div class="rp-top"><button class="btn sm ghost" data-rp-back>${icon('arrow', 'sm flip')}All reports</button><span class="spacer"></span>${tenant}</div>
      <div class="rp-title"><h2>${esc(title)}</h2><span class="spacer"></span>
        <div class="row">${actions.map((a, i) => (/^(close|cancel)$/i.test(a.label) ? '' : `<button class="btn ${a.kind || ''}" data-a="${i}">${esc(a.label)}</button>`)).join('')}</div></div>
      <div class="card rp-body">${body}</div>`;
    el.addEventListener('click', (e) => {
      if (e.target.closest('[data-rp-back]')) { closeReportPage(true); return; }
      const b = e.target.closest('[data-a]');
      if (!b || b.closest('.report-page') !== el) return;
      const a = actions[+b.dataset.a];
      if (typeof a.value === 'function') a.value(el);
    });
    $('#rp-page').append(el);
    $('#rp-page').classList.remove('hidden');
    $('#rp-grid').classList.add('hidden');
    onMount?.(el);
    $('.content').scrollTop = 0;
  });
}
/** Back to the report list. With `keep`, a report that has a result (or is still running) can be reopened. */
function closeReportPage(keep) {
  const el = $('#rp-page .report-page');
  if (el) {
    el.remove();
    el.resolve?.(null);
    const hasResult = [...el.querySelectorAll('[id$="-status"]')].some((x) => x.innerHTML.trim());
    if (keep && (hasResult || el.dataset.running)) reportPages[el.dataset.page] = { el, at: new Date() };
  }
  $('#rp-page').classList.add('hidden');
  $('#rp-grid').classList.remove('hidden');
  drawReports();
}
function showLastReport(id) {
  const last = reportPages[id];
  if (!last) return;
  closeReportPage(true);
  delete reportPages[id];
  $('#rp-page').append(last.el);
  $('#rp-page').classList.remove('hidden');
  $('#rp-grid').classList.add('hidden');
}

/** Headline counts at the top of a report: [[count, label, tone]]. */
const scoreRow = (items) => `<div class="score-row">${items.filter(Boolean).map(([n, label, tone]) =>
  `<div class="score ${tone || ''}"><b>${esc(n)}</b><span>${esc(label)}</span></div>`).join('')}</div>`;

async function confirmModal({ title, body, confirm = 'Continue', danger = false }) {
  const v = await openModal({ title, body: `<p>${body}</p>`, actions: [{ label: 'Cancel', value: false }, { label: confirm, value: true, kind: danger ? 'danger' : 'primary' }] });
  return v === true;
}

const PALETTE = ['#6366f1', '#3b82f6', '#06b6d4', '#10b981', '#f59e0b', '#ef4444', '#ec4899', '#8b5cf6', '#14b8a6'];
function initials(name) {
  const p = String(name || '?').trim().split(/\s+/).filter(Boolean);
  return ((p[0]?.[0] || '?') + (p.length > 1 ? p[p.length - 1][0] : '')).toUpperCase();
}
function avatar(name, size = '', id = '') {
  let h = 0;
  for (const c of String(name || '')) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const a = PALETTE[h % PALETTE.length];
  const b = PALETTE[(h >>> 4) % PALETTE.length];
  return `<div class="avatar ${size}" ${id ? `id="${id}"` : ''} style="background:linear-gradient(135deg,${a},${b})">${esc(initials(name))}</div>`;
}

/** The tenant's colours, the same pair as its avatar, so it's recognisable everywhere. */
function tenantColours(name) {
  let h = 0;
  for (const c of String(name || '')) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return [PALETTE[h % PALETTE.length], PALETTE[(h >>> 4) % PALETTE.length]];
}
function applyTenantColour(info) {
  const [a, b] = tenantColours(info.tenantName || info.displayName);
  document.documentElement.style.setProperty('--tenant-a', a);
  document.documentElement.style.setProperty('--tenant-b', b);
  $('#tenant-pill').innerHTML = `<span class="tdot"></span>${esc(info.tenantName || info.tenantId)}`;
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const MONTHS_LONG = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
function validDate(s) {
  if (!s) return null;
  const d = new Date(s);
  return isNaN(d) || d.getFullYear() < 1990 ? null : d;
}
/** "16 Nov 2025": day first with the month in words, so it reads the same whatever the computer's region. */
function fmtDay(s) {
  const d = validDate(s);
  return d ? `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}` : '';
}
/** "16 Nov 2025, 1:02 pm" */
function fmtDate(s) {
  const d = validDate(s);
  return d ? `${fmtDay(d)}, ${d.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}` : '';
}
function ago(s) {
  const d = new Date(s);
  if (!s || isNaN(d) || d.getFullYear() < 1990) return '';
  const sec = (Date.now() - d) / 1000;
  const units = [[31536000, 'year'], [2592000, 'month'], [86400, 'day'], [3600, 'hour'], [60, 'minute']];
  for (const [n, u] of units) {
    const v = Math.floor(sec / n);
    if (v >= 1) return `${v} ${u}${v > 1 ? 's' : ''} ago`;
  }
  return 'just now';
}
const stamp = () => new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '');
const slug = (s) => String(s || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 40);
const emailRe = /^[^\s@,;<>]+@[^\s@,;<>]+\.[^\s@,;<>]+$/;

function emptyState(ic, title, text = '') {
  return `<div class="empty"><div class="ico">${icon(ic, 'lg')}</div><b>${esc(title)}</b>${text ? `<p>${esc(text)}</p>` : ''}</div>`;
}

const SKU = {
  ENTERPRISEPACK: 'Office 365 E3', ENTERPRISEPREMIUM: 'Office 365 E5', STANDARDPACK: 'Office 365 E1',
  SPE_E3: 'Microsoft 365 E3', SPE_E5: 'Microsoft 365 E5', SPE_F1: 'Microsoft 365 F3', M365_F1: 'Microsoft 365 F1',
  O365_BUSINESS_ESSENTIALS: 'Microsoft 365 Business Basic', O365_BUSINESS_PREMIUM: 'Microsoft 365 Business Standard',
  SPB: 'Microsoft 365 Business Premium', O365_BUSINESS: 'Microsoft 365 Apps for business',
  OFFICESUBSCRIPTION: 'Microsoft 365 Apps for enterprise', EXCHANGESTANDARD: 'Exchange Online (Plan 1)',
  EXCHANGEENTERPRISE: 'Exchange Online (Plan 2)', EMS: 'EMS E3', EMSPREMIUM: 'EMS E5', AAD_PREMIUM: 'Entra ID P1',
  AAD_PREMIUM_P2: 'Entra ID P2', POWER_BI_PRO: 'Power BI Pro', POWER_BI_STANDARD: 'Power BI (free)',
  FLOW_FREE: 'Power Automate Free', TEAMS_EXPLORATORY: 'Teams Exploratory', DEVELOPERPACK_E5: 'Microsoft 365 E5 Developer',
  VISIOCLIENT: 'Visio Plan 2', PROJECTPROFESSIONAL: 'Project Plan 3', MCOMEETADV: 'Audio Conferencing',
  MCOEV: 'Teams Phone Standard', WIN_DEF_ATP: 'Defender for Endpoint P2', Microsoft_Teams_Enterprise_New: 'Teams Enterprise',
  Microsoft_365_Copilot: 'Microsoft 365 Copilot', EXCHANGEDESKLESS: 'Exchange Online Kiosk', INTUNE_A: 'Intune Plan 1',
};
const skuName = (part) => SKU[part] || part;

// ------------------------------------------------------------------ CSV
function parseCsv(text) {
  text = text.replace(/^﻿/, '');
  const first = text.split(/\r?\n/, 1)[0] || '';
  const delim = [',', ';', '\t'].map((d) => [d, first.split(d).length]).sort((a, b) => b[1] - a[1])[0][0];
  const rows = [];
  let row = [], cell = '', q = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) {
      if (c === '"') {
        if (text[i + 1] === '"') { cell += '"'; i++; } else q = false;
      } else cell += c;
    } else if (c === '"') q = true;
    else if (c === delim) { row.push(cell); cell = ''; }
    else if (c === '\n' || c === '\r') {
      if (c === '\r' && text[i + 1] === '\n') i++;
      row.push(cell); rows.push(row); row = []; cell = '';
    } else cell += c;
  }
  if (cell !== '' || row.length) { row.push(cell); rows.push(row); }
  return rows.filter((r) => r.some((c) => c.trim() !== ''));
}
const normKey = (k) => String(k).toLowerCase().replace(/[^a-z0-9]/g, '');
function csvObjects(text) {
  const rows = parseCsv(text);
  if (!rows.length) return { headers: [], items: [] };
  const headers = rows[0].map((h) => normKey(h));
  return { headers, items: rows.slice(1).map((r) => Object.fromEntries(headers.map((h, i) => [h, (r[i] ?? '').trim()]))) };
}
function csvCell(v, raw = false) {
  v = String(v ?? '');
  if (!raw && /^[=+\-@\t\r]/.test(v)) v = "'" + v; // defuse spreadsheet formulas
  return /[",\n\r]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
}
async function saveCsv(fileName, header, lines) {
  const content = '﻿' + [header, ...lines].map((r) => r.join(',')).join('\r\n') + '\r\n';
  try {
    const path = await invoke('save_text_file', { fileName, content });
    if (path) savedToast(path);
    return path || null; // null = the save dialog was cancelled
  } catch (e) {
    toast(String(e), 'error');
    return false;
  }
}
/** A formatted Excel workbook: summary sheet plus one sheet per table. */
async function saveXlsx(fileName, book) {
  try {
    const path = await invoke('save_xlsx', { fileName, book });
    if (path) savedToast(path);
    return path || null;
  } catch (e) {
    toast(String(e), 'error');
    return false;
  }
}
/** Report output format, remembered between reports. */
const reportFormat = () => localStorage.getItem('reportFormat') || 'xlsx';
const formatChooser = () => `<div class="mt-row"><span class="hint">Save as</span><div class="seg sm" data-format>
    <button class="${reportFormat() === 'xlsx' ? 'active' : ''}" data-f="xlsx">Excel (formatted for clients)</button>
    <button class="${reportFormat() === 'csv' ? 'active' : ''}" data-f="csv">CSV</button></div></div>`;
function wireFormatChooser(m) {
  $('[data-format]', m)?.addEventListener('click', (e) => {
    const b = e.target.closest('[data-f]');
    if (!b) return;
    localStorage.setItem('reportFormat', b.dataset.f);
    $$('[data-format] button', m).forEach((x) => x.classList.toggle('active', x === b));
  });
}
const todayLong = () => { const d = new Date(); return `${d.getDate()} ${MONTHS_LONG[d.getMonth()]} ${d.getFullYear()}`; };
/** A report as a workbook. `internal`: not for the client, so it isn't "Prepared for" them. `keepEmpty`: keep sheets with no rows. */
function reportBook({ title, summary = [], notes = [], sheets, tenant = app.session?.tenantName || app.session?.tenantId || '', internal = false, keepEmpty = false }) {
  return { title, subtitle: `${internal ? 'Internal: do not send to client · ' : ''}${tenant} · ${todayLong()}`, preparedFor: internal ? '' : tenant, date: todayLong(), summary, notes, sheets: sheets.filter((s) => keepEmpty || s.rows.length || s === sheets[0]) };
}
/**
 * Saves a report table as Excel (with a summary sheet) or CSV, per the chosen format.
 * `rows` hold plain values; `status` lists the columns coloured by result in Excel.
 * `xlsxOnly`: the report needs all its sheets, so CSV isn't offered.
 */
function saveReport({ base, xlsxOnly = false, ...report }) {
  const { sheets } = report;
  if (!xlsxOnly && reportFormat() === 'csv') {
    const s = sheets[0];
    return saveCsv(`${base}.csv`, s.columns, s.rows.map((r) => r.map((c) => csvCell(c))));
  }
  return saveXlsx(`${base}.xlsx`, reportBook(report));
}
function pickFile() {
  return new Promise((resolve) => {
    const inp = $('#file-input');
    inp.value = '';
    inp.onchange = async () => {
      const f = inp.files[0];
      resolve(f ? { name: f.name, text: await f.text() } : null);
    };
    inp.click();
  });
}
function parseIdentifiers(text) {
  const seen = new Map();
  text.split(/[\s,;]+/)
    .map((s) => s.trim().replace(/^["'<]+|["'>]+$/g, ''))
    .filter((s) => s && !/^(upn|userprincipalname|email|mail|e-mail|id|objectid|user|users)$/i.test(s))
    .forEach((s) => { if (!seen.has(s.toLowerCase())) seen.set(s.toLowerCase(), s); });
  return [...seen.values()];
}
/** Appends the user column of a CSV (or its first column) to a textarea. */
async function importUsersCsv(textarea, onDone) {
  const f = await pickFile();
  if (!f) return;
  const { headers, items } = csvObjects(f.text);
  const col = ['userprincipalname', 'upn', 'email', 'mail', 'emailaddress', 'objectid', 'id', 'user'].find((c) => headers.includes(c));
  const values = (col ? items.map((r) => r[col]) : parseCsv(f.text).map((r) => r[0])).filter(Boolean);
  textarea.value = (textarea.value.trim() ? textarea.value.trim() + '\n' : '') + values.join('\n');
  onDone?.();
  toast(`Imported ${values.length} rows from ${f.name}`, 'success');
}

// ------------------------------------------------------------------ app state
const app = { session: null, settings: {}, progressEl: null, domains: [], skus: [], skuLists: [], profiles: [], adding: false };

function applyTheme(t) {
  document.documentElement.dataset.theme = t;
  const s = $('#theme-btn svg');
  if (s) s.innerHTML = ICONS[t === 'dark' ? 'sun' : 'moon'];
}

function setBusy(busy) {
  $$('.action-bar .btn').forEach((b) => (b.disabled = busy));
  document.body.style.cursor = busy ? 'progress' : '';
}

function startProgress(sel, label) {
  const el = $(sel);
  el.innerHTML = `<div class="card progress-card"><div class="progress-top"><b class="ph">${esc(label)}</b><span class="pc"></span></div>
    <div class="bar indeterminate"><i></i></div></div>`;
  app.progressEl = el;
}
function onProgress(p) {
  const el = app.progressEl;
  if (!el || !el.querySelector('.bar')) return;
  el.querySelector('.ph').textContent = p.phase + '…';
  const bar = el.querySelector('.bar');
  if (p.total > 0 && p.done > 0) {
    bar.classList.remove('indeterminate');
    bar.firstElementChild.style.width = Math.round((p.done / p.total) * 100) + '%';
    el.querySelector('.pc').textContent = `${p.done} / ${p.total}`;
  } else {
    bar.classList.add('indeterminate');
    bar.firstElementChild.style.width = '';
    el.querySelector('.pc').textContent = '';
  }
}
function endProgress() {
  if (app.progressEl) app.progressEl.innerHTML = '';
  app.progressEl = null;
}

// ------------------------------------------------------------------ results table
const STATUS = { success: 'Done', ready: 'Ready', skipped: 'Skipped', failed: 'Failed' };
function renderResults(el, rows, { title, columns, fileName }) {
  const counts = {};
  rows.forEach((r) => (counts[r.status] = (counts[r.status] || 0) + 1));
  const present = ['success', 'ready', 'skipped', 'failed'].filter((k) => counts[k]);
  const visible = columns.filter((c) => !c.exportOnly);
  let filter = 'all';
  el.innerHTML = `<div class="card results">
    <div class="results-head"><h3>${esc(title)}</h3>
      <div class="stat-row">${present.map((k) => `<span class="chip ${k}"><span class="d"></span>${counts[k]} ${STATUS[k].toLowerCase()}</span>`).join('')}</div>
      <span class="spacer"></span>
      <div class="seg sm">${['all', ...present].map((k) => `<button data-f="${k}" class="${k === 'all' ? 'active' : ''}">${k === 'all' ? 'All' : STATUS[k]}</button>`).join('')}</div>
      <button class="btn sm" data-export>${icon('download', 'sm')}Export CSV</button>
    </div>
    <div class="table-wrap"><table><thead><tr><th>Status</th>${visible.map((c) => `<th>${esc(c.label)}</th>`).join('')}<th>Details</th></tr></thead><tbody></tbody></table></div>
  </div>`;
  const tbody = el.querySelector('tbody');
  const draw = () => {
    tbody.innerHTML = rows
      .filter((r) => filter === 'all' || r.status === filter)
      .map((r) => `<tr><td><span class="chip ${r.status}"><span class="d"></span>${STATUS[r.status] || esc(r.status)}</span></td>
        ${visible.map((c) => `<td>${c.render ? c.render(r) : esc(r[c.key])}</td>`).join('')}<td class="msg">${esc(r.message)}</td></tr>`)
      .join('');
  };
  draw();
  el.querySelector('.seg').addEventListener('click', (e) => {
    const b = e.target.closest('[data-f]');
    if (!b) return;
    filter = b.dataset.f;
    $$('.seg button', el).forEach((x) => x.classList.toggle('active', x === b));
    draw();
  });
  el.querySelector('[data-export]').addEventListener('click', () => {
    const header = ['status', ...columns.map((c) => c.key), 'message'];
    const lines = rows.map((r) => [csvCell(r.status), ...columns.map((c) => csvCell(r[c.key], c.raw)), csvCell(r.message)]);
    saveCsv(fileName, header, lines);
  });
  tbody.addEventListener('click', (e) => {
    const c = e.target.closest('[data-copy]');
    if (c) copy(c.dataset.copy);
  });
  el.scrollIntoView({ behavior: 'smooth', block: 'start' });
}
function summarise(rows, verb) {
  const n = (s) => rows.filter((r) => r.status === s).length;
  const parts = [];
  if (n('success')) parts.push(`${n('success')} ${verb}`);
  if (n('ready')) parts.push(`${n('ready')} ready`);
  if (n('skipped')) parts.push(`${n('skipped')} skipped`);
  if (n('failed')) parts.push(`${n('failed')} failed`);
  toast(parts.join(' · ') || 'Nothing to do', n('failed') ? 'error' : 'success');
}
const userCell = (r) => (r.displayName || r.userPrincipalName
  ? `${esc(r.displayName)}<div class="sub">${esc(r.userPrincipalName)}</div>`
  : '<span class="sub">—</span>');
const copyCell = (value, shown) => (value
  ? `<span class="copy-cell"><span class="mono">${esc(shown ?? value)}</span><button class="btn sm ghost icon" data-copy="${esc(value)}" title="Copy">${icon('copy', 'sm')}</button></span>`
  : '<span class="sub">—</span>');
const USER_COLUMNS = [
  { key: 'input', label: 'Input', render: (r) => `<span class="mono">${esc(r.input)}</span>` },
  { key: 'displayName', label: 'User', render: userCell },
  { key: 'userPrincipalName', exportOnly: true },
  { key: 'objectId', exportOnly: true },
];

// ------------------------------------------------------------------ pickers
function picker(root, { placeholder, search, option, selected, onChange, browse = false }) {
  let current = null, timer = null, seq = 0, items = [], hl = -1, input, menu;

  const renderMenu = () => {
    menu.innerHTML = items.length
      ? items.map((it, i) => `<div class="picker-opt ${i === hl ? 'hl' : ''}" data-i="${i}">${option(it)}</div>`).join('')
      : '<div class="picker-msg">No matches</div>';
  };
  function choose(it) {
    current = it;
    root.innerHTML = selected(it);
    $('[data-clear]', root)?.addEventListener('click', () => {
      current = null;
      renderInput();
      onChange?.(null);
      input.focus();
    });
    onChange?.(it);
  }
  async function run(q) {
    const my = ++seq;
    menu.classList.remove('hidden');
    menu.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Searching…</div>';
    try {
      const res = await search(q);
      if (my !== seq) return;
      items = res;
      hl = items.length ? 0 : -1;
      renderMenu();
    } catch (e) {
      if (my === seq) menu.innerHTML = `<div class="picker-msg">${esc(e)}</div>`;
    }
  }
  function renderInput() {
    root.innerHTML = `<div class="picker"><div class="picker-input">${icon('search', 'sm')}
      <input type="text" placeholder="${esc(placeholder)}" spellcheck="false" autocomplete="off" /></div>
      <div class="picker-menu hidden"></div></div>`;
    input = $('input', root);
    menu = $('.picker-menu', root);
    items = [];
    input.addEventListener('input', () => {
      clearTimeout(timer);
      const q = input.value.trim();
      if (q.length < 2 && !browse) { menu.classList.add('hidden'); return; }
      timer = setTimeout(() => run(q), browse ? 120 : 300);
    });
    input.addEventListener('focus', () => {
      if (items.length) menu.classList.remove('hidden');
      else if (browse && !input.value.trim()) run('');
    });
    input.addEventListener('blur', () => setTimeout(() => menu.classList.add('hidden'), 150));
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && input.value.trim() && !items.length) { clearTimeout(timer); run(input.value.trim()); e.preventDefault(); return; }
      if (!items.length) return;
      if (e.key === 'ArrowDown') { hl = Math.min(items.length - 1, hl + 1); renderMenu(); e.preventDefault(); }
      else if (e.key === 'ArrowUp') { hl = Math.max(0, hl - 1); renderMenu(); e.preventDefault(); }
      else if (e.key === 'Enter' && hl >= 0) { choose(items[hl]); e.preventDefault(); }
      else if (e.key === 'Escape') menu.classList.add('hidden');
    });
    menu.addEventListener('mousedown', (e) => {
      const o = e.target.closest('[data-i]');
      if (o) { e.preventDefault(); choose(items[+o.dataset.i]); }
    });
  }
  renderInput();
  return { get: () => current, set: choose, clear: () => { current = null; renderInput(); } };
}

function groupPicker(root, opts = {}) {
  return picker(root, {
    placeholder: 'Search groups by name or email…',
    search: (q) => invoke('search_groups', { query: q }),
    option: (g) => `<div class="avatar sm" style="background:var(--accent-soft);color:var(--accent)">${icon('users', 'sm')}</div>
      <div class="name"><b>${esc(g.displayName)}</b><span>${esc(g.mail || g.description || '')}</span></div>
      <span class="chip ${g.manageable ? '' : 'warn'}">${esc(g.dynamic ? 'Dynamic' : g.kind)}</span>`,
    selected: (g) => `<div class="picked"><div class="gi">${icon('users')}</div>
      <div class="name"><b>${esc(g.displayName)}</b><span>${esc(g.kind)}${g.mail ? ' · ' + esc(g.mail) : ''}</span></div>
      <button class="btn sm ghost icon" data-clear title="Choose another group">${icon('x', 'sm')}</button></div>
      ${g.manageable ? '' : `<div class="alert warn">${icon('alert', 'sm')}<span>${esc(g.reason)}</span></div>`}`,
    ...opts,
  });
}

function userPicker(root, opts = {}) {
  return picker(root, {
    placeholder: 'Search users by name, UPN or email…',
    search: (q) => findUsers(q),
    browse: true,
    option: (u) => `${avatar(u.displayName, 'sm')}<div class="name"><b>${esc(u.displayName)}</b><span>${esc(u.userPrincipalName)}</span></div>
      ${u.accountEnabled === false ? '<span class="chip danger">Blocked</span>' : ''}`,
    selected: (u) => `<div class="picked">${avatar(u.displayName)}
      <div class="name"><b>${esc(u.displayName)}</b><span>${esc(u.userPrincipalName)}</span></div>
      <button class="btn sm ghost icon" data-clear title="Choose someone else">${icon('x', 'sm')}</button></div>`,
    ...opts,
  });
}

/** Several groups at once: a search box that adds chips. Dynamic and AD-synced groups can't take members, so they're refused. */
function multiGroupPicker(root, { onChange } = {}) {
  let chosen = [];
  root.innerHTML = '<div data-search></div><div class="chosen-list" data-list></div>';
  const list = $('[data-list]', root);
  const search = groupPicker($('[data-search]', root), {
    placeholder: 'Search groups or distribution lists to add…',
    onChange: (g) => {
      if (!g) return;
      search.clear();
      if (g.dynamic || g.synced) return toast(`${g.displayName}: ${g.reason}`, 'error');
      if (chosen.some((x) => x.id === g.id)) return toast(`${g.displayName} is already on the list`, 'info');
      chosen.push(g);
      draw();
      onChange?.();
      $('input', $('[data-search]', root))?.focus();
    },
  });
  function draw() {
    list.innerHTML = chosen.map((g, i) => `<div class="chosen">
      <div class="gi">${icon('users', 'sm')}</div>
      <div class="name"><b>${esc(g.displayName)}</b><span>${esc(g.mail || '')}</span></div>
      <span class="chip ${g.manageable ? 'accent' : 'info'}">${esc(g.kind)}</span>
      ${g.manageable ? '' : '<span class="sub" title="Exchange Online adds members to mail-enabled groups once it sees the new account">via Exchange</span>'}
      <button class="btn sm ghost icon" data-rm="${i}" title="Remove">${icon('x', 'sm')}</button></div>`).join('');
  }
  list.addEventListener('click', (e) => {
    const b = e.target.closest('[data-rm]');
    if (b) { chosen.splice(+b.dataset.rm, 1); draw(); onChange?.(); }
  });
  return {
    get: () => [...chosen],
    clear: () => { chosen = []; search.clear(); draw(); },
  };
}

/** Shared mailboxes to grant: Full Access always, Send As per mailbox. The list comes from Exchange once and is filtered locally. */
function sharedMailboxPicker(root, { onChange } = {}) {
  let chosen = [];
  root.innerHTML = '<div data-search></div><div class="chosen-list" data-list></div>';
  const list = $('[data-list]', root);
  const all = async () => {
    if (!sm.rows.length) sm.rows = await invoke('list_shared_mailboxes');
    return sm.rows;
  };
  const search = picker($('[data-search]', root), {
    placeholder: 'Search shared mailboxes by name or address…',
    search: async (q) => {
      const f = q.toLowerCase();
      const hits = (await all()).filter((m) => [m.displayName, m.primarySmtp, m.alias].some((v) => String(v || '').toLowerCase().includes(f))).slice(0, 20);
      if (!hits.length && emailRe.test(q)) return [{ displayName: q, primarySmtp: q, typed: true }];
      return hits;
    },
    option: (m) => `<div class="avatar sm" style="background:var(--accent-soft);color:var(--accent)">${icon('inbox', 'sm')}</div>
      <div class="name"><b>${esc(m.displayName)}</b><span>${esc(m.typed ? 'Not in the shared mailbox list: use this address anyway' : m.primarySmtp)}</span></div>`,
    selected: () => '',
    onChange: (m) => {
      if (!m) return;
      search.clear();
      const addr = String(m.primarySmtp).toLowerCase();
      if (chosen.some((x) => x.address === addr)) return toast(`${m.displayName} is already on the list`, 'info');
      chosen.push({ address: addr, displayName: m.displayName, sendAs: false });
      draw();
      onChange?.();
    },
  });
  function draw() {
    list.innerHTML = chosen.map((m, i) => `<div class="chosen">
      <div class="gi">${icon('inbox', 'sm')}</div>
      <div class="name"><b>${esc(m.displayName)}</b><span>${esc(m.address)}</span></div>
      <label class="check-inline" title="Let them send as this mailbox, not just on behalf of it"><span class="switch"><input type="checkbox" data-sa="${i}" ${m.sendAs ? 'checked' : ''} /><span class="track"></span></span>Send As</label>
      <button class="btn sm ghost icon" data-rm="${i}" title="Remove">${icon('x', 'sm')}</button></div>`).join('');
  }
  list.addEventListener('click', (e) => {
    const b = e.target.closest('[data-rm]');
    if (b) { chosen.splice(+b.dataset.rm, 1); draw(); onChange?.(); }
  });
  list.addEventListener('change', (e) => {
    if (e.target.matches('[data-sa]')) { chosen[+e.target.dataset.sa].sendAs = e.target.checked; onChange?.(); }
  });
  return {
    get: () => chosen.map(({ address, sendAs }) => ({ address, sendAs })),
    count: () => chosen.length,
    clear: () => { chosen = []; search.clear(); draw(); },
  };
}

/** Split groups into those Graph can add members to and mail-enabled ones Exchange has to handle. */
function groupOptions(groups) {
  const seen = new Set(), extra = [], dls = [];
  for (const g of groups) {
    if (!g || seen.has(g.id) || g.dynamic || g.synced) continue;
    seen.add(g.id);
    (g.manageable ? extra : dls).push(g.id);
  }
  return { extraGroupIds: extra, distributionListIds: dls };
}

/** Checkbox list of the tenant's licences with seat availability. */
function skuList(root, { checked = [], locked = [], compact = false } = {}) {
  const sel = new Set(checked.map((x) => x.toLowerCase()));
  const lock = new Set(locked.map((x) => x.toLowerCase()));
  function render() {
    if (!app.skus.length) {
      root.innerHTML = '<span class="hint">No licences found in this tenant.</span>';
      return;
    }
    root.innerHTML = `<div class="sku-list ${compact ? 'compact' : ''}">${app.skus.map((k) => {
      const id = k.skuId.toLowerCase();
      const pct = k.enabled ? Math.min(100, (k.consumed / k.enabled) * 100) : 100;
      const isLocked = lock.has(id);
      return `<label class="sku-row ${isLocked ? 'locked' : ''}">
        <input type="checkbox" value="${esc(k.skuId)}" ${sel.has(id) || isLocked ? 'checked' : ''} ${isLocked ? 'disabled' : ''} />
        <span class="box">${icon('check')}</span>
        <span class="sku-name"><b>${esc(skuName(k.skuPartNumber))}</b><span>${isLocked ? 'Assigned via group · ' : ''}${esc(k.skuPartNumber)}</span></span>
        <span class="sku-avail ${k.available <= 0 ? 'none' : ''}"><span>${k.available} of ${k.enabled} free</span><span class="mini-bar"><i style="width:${pct}%"></i></span></span>
      </label>`;
    }).join('')}</div>`;
  }
  root.addEventListener('change', (e) => {
    if (!e.target.matches('input[type=checkbox]')) return;
    const id = e.target.value.toLowerCase();
    if (e.target.checked) sel.add(id); else sel.delete(id);
  });
  render();
  const api = {
    get: () => app.skus.filter((k) => sel.has(k.skuId.toLowerCase())).map((k) => k.skuId), render,
    clear: () => { sel.clear(); render(); },
    set: (ids) => { sel.clear(); ids.forEach((x) => sel.add(String(x).toLowerCase())); render(); },
  };
  return api;
}
async function loadSkus() {
  try {
    app.skus = await invoke('list_skus');
  } catch (e) {
    app.skus = [];
    console.warn(e);
  }
  app.skuLists.forEach((l) => l.render());
}

// ------------------------------------------------------------------ login & accounts
function friendlyAuthError(e) {
  const s = String(e);
  const tips = [
    [/AADSTS65001|consent_required|AADSTS90094/i, 'An administrator must grant consent for the requested permissions. Sign in once as a Global or Privileged Role Administrator and tick "Consent on behalf of your organization".'],
    [/AADSTS50020/, "This account doesn't belong to the selected tenant. Check the Tenant field."],
    [/AADSTS700016/, "The application ID wasn't found in this tenant. Check the client ID under Advanced, or clear it to use the default."],
    [/AADSTS90002|AADSTS900023|AADSTS90072/, "Tenant not found. Use your tenant's domain (contoso.onmicrosoft.com) or tenant ID."],
    [/AADSTS53003|AADSTS53000/, 'Blocked by a Conditional Access policy. You may need a compliant device or a policy exclusion for this app.'],
    [/AADSTS50105/, "Your account isn't assigned to the application in this tenant."],
    [/AADSTS700082|AADSTS50173|invalid_grant/i, 'The saved sign-in has expired. Sign in again to continue.'],
  ];
  const tip = tips.find(([re]) => re.test(s));
  return tip ? `${tip[1]}<div class="hint" style="margin-top:6px">${esc(s)}</div>` : esc(s);
}
function showLoginError(err) {
  const box = $('#login-error');
  if (!err) { box.classList.add('hidden'); return; }
  box.innerHTML = `${icon('alert', 'sm')}<div>${friendlyAuthError(err)}</div>`;
  box.classList.remove('hidden');
}
function setLoginWaiting(on) {
  $('#login-waiting').classList.toggle('hidden', !on);
  if (on) {
    $('#login-form').classList.add('hidden');
    $('#login-profiles').classList.add('hidden');
  } else {
    renderLoginPanels();
  }
}
let showForm = false;
function renderLoginPanels() {
  const hasProfiles = app.profiles.length > 0;
  const formVisible = !hasProfiles || showForm;
  $('#login-profiles').classList.toggle('hidden', formVisible);
  $('#login-form').classList.toggle('hidden', !formVisible);
  $('#login-back').classList.toggle('hidden', !(hasProfiles || app.adding));
  $('#login-intro').textContent = app.adding
    ? 'Sign in to another tenant or account. Your current tenant stays signed in.'
    : hasProfiles && !formVisible ? 'Welcome back. Choose an account to continue.' : 'Sign in with a Microsoft Entra admin account to look up users and manage guests, groups and accounts.';
}
async function showLogin({ adding = false } = {}) {
  app.adding = adding;
  showForm = adding;
  try { app.profiles = await invoke('list_profiles'); } catch { app.profiles = []; }
  $('#profile-list').innerHTML = app.profiles.map((p) => `<div class="profile-item" role="button" tabindex="0" data-profile="${esc(p.id)}">
      ${avatar(p.tenantName || p.account)}
      <div class="meta"><b>${esc(p.tenantName || p.tenantId)}</b><span>${esc(p.account)}</span></div>
      ${p.connected ? '<span class="chip success">Signed in</span>' : p.remember ? '<span class="chip accent">Saved</span>' : '<span class="chip">Needs sign-in</span>'}
      <button class="btn sm ghost icon rm" data-remove="${esc(p.id)}" title="Forget this account">${icon('x', 'sm')}</button>
    </div>`).join('');
  showLoginError(null);
  renderLoginPanels();
  $('#login').classList.remove('hidden');
  if (adding) $('#app').classList.add('hidden');
}

async function loginWithProfile(id) {
  showLoginError(null);
  setLoginWaiting(true);
  try {
    const info = await invoke('switch_profile', { profileId: id, interactiveOk: true });
    afterLogin(info);
  } catch (err) {
    setLoginWaiting(false);
    if (!/cancelled/i.test(String(err))) showLoginError(err);
  }
}
async function doLogin(e) {
  e.preventDefault();
  showLoginError(null);
  setLoginWaiting(true);
  try {
    const info = await invoke('login', {
      account: $('#login-account').value.trim(),
      tenant: $('#login-tenant').value.trim(),
      clientId: $('#login-client').value.trim(),
      remember: $('#login-remember').checked,
    });
    afterLogin(info);
  } catch (err) {
    setLoginWaiting(false);
    if (!/cancelled/i.test(String(err))) showLoginError(err);
  }
}
function afterLogin(info) {
  // A fresh page gives each tenant a clean slate.
  if (app.session) location.reload();
  else enterApp(info);
}

function enterApp(info) {
  app.session = info;
  $('#tenant-name').textContent = info.tenantName || info.tenantId || 'Connected';
  $('#tenant-name').title = info.tenantId;
  $('#me-upn').textContent = info.userPrincipalName;
  $('#me-avatar').outerHTML = avatar(info.tenantName || info.displayName, 'sm', 'me-avatar');
  $('#login').classList.add('hidden');
  $('#login-waiting').classList.add('hidden');
  $('#app').classList.remove('hidden');
  document.title = `Tenant Toolkit · ${info.tenantName || info.userPrincipalName}`;
  applyTenantColour(info);
  loadDomains();
  loadSkus();
  loadExchangeQueue();
  lookupEmpty();
  $('#lookup-q').focus();
}

async function loadDomains() {
  try {
    app.domains = await invoke('list_domains');
  } catch {
    app.domains = app.session?.defaultDomain ? [app.session.defaultDomain] : [];
  }
  const opts = app.domains.map((d) => `<option value="${esc(d)}">${esc(d)}</option>`).join('');
  $('#single-domain').innerHTML = opts;
  $('#bulk-domain').innerHTML = opts;
}

async function toggleAccountMenu(force) {
  const menu = $('#account-menu');
  const open = force ?? menu.classList.contains('hidden');
  if (!open) { menu.classList.add('hidden'); return; }
  try { app.profiles = await invoke('list_profiles'); } catch { app.profiles = []; }
  menu.innerHTML = `<div class="menu-label">Tenants &amp; accounts</div>
    ${app.profiles.map((p) => `<button class="menu-item" data-switch="${esc(p.id)}">
      ${avatar(p.tenantName || p.account, 'sm')}
      <div class="meta"><b>${esc(p.tenantName || p.tenantId)}</b><span>${esc(p.account)}</span></div>
      ${p.active ? `<span class="chip success">${icon('check', 'sm')}Current</span>` : p.connected ? '<span class="chip accent">Signed in</span>' : p.remember ? '<span class="chip">Saved</span>' : ''}
    </button>`).join('')}
    <div class="menu-sep"></div>
    <button class="menu-item" data-add>${icon('plus')}<div class="meta"><b>Add tenant or account</b></div></button>`;
  menu.classList.remove('hidden');
}
async function switchTo(id) {
  toggleAccountMenu(false);
  if (id === app.session?.profileId) return;
  const p = app.profiles.find((x) => x.id === id);
  toast(`Switching to ${p?.tenantName || 'tenant'}…`, 'info', { log: false });
  try {
    await invoke('switch_profile', { profileId: id, interactiveOk: true });
    // Start clean so nothing from the last tenant can show under the new one's name,
    // but come back to the same page and tab. The all-tenants report isn't per tenant, so it's kept.
    sessionStorage.setItem('tt-restore', JSON.stringify({
      view: $('.nav-item.active')?.dataset.view || 'lookup',
      tabs: ['#dev-tabs', '#q-tabs', '#create-mode'].map((s) => [s, $(`${s} .active`)?.dataset.t || $(`${s} .active`)?.dataset.mode]).filter(([, v]) => v),
      msp: msp.rows,
      from: app.session?.tenantName,
    }));
    location.reload();
  } catch (e) {
    if (!/cancelled/i.test(String(e))) toast(String(e), 'error');
  }
}

/** After switching tenant: back to the page and tabs you were on. */
function restoreAfterSwitch(info) {
  const saved = JSON.parse(sessionStorage.getItem('tt-restore') || 'null');
  sessionStorage.removeItem('tt-restore');
  if (!saved) return;
  if (saved.msp?.length) msp.rows = saved.msp;
  showView(saved.view);
  for (const [sel, v] of saved.tabs || []) $(`${sel} [data-t="${v}"], ${sel} [data-mode="${v}"]`)?.click();
  if (saved.view === 'msp' && msp.rows.length) { drawMsp(); $('#msp-export').disabled = false; }
  toast(`Switched to ${info.tenantName || info.tenantId}`, 'success', { log: false });
}

// ------------------------------------------------------------------ all tenants (MSP report)
const msp = { rows: [], running: false, open: new Set(), sort: { key: 'tenantName', dir: 1 } };
/** A short reason for a check that couldn't run, to show in the cell itself. */
function mspShort(note) {
  if (!note) return 'n/a';
  if (/P1 or P2/.test(note)) return 'needs P1';
  if (/Intune/.test(note)) return 'no Intune';
  if (/allowed/.test(note)) return 'no access';
  return 'failed';
}
const mspScore = (r) => (r.secureScore?.max ? Math.round((r.secureScore.current / r.secureScore.max) * 100) : null);
const MSP_COLS = [
  ['unusedLicences', 'Unused seats', 'licences', { warnOnly: true }],
  ['blocked.count', 'Blocked but licensed', 'blocked', { warnOnly: true }],
  ['noMfa.count', 'No MFA', 'noMfa', { warnOnly: true }],
  ['noMfa.admins.count', 'Admins no MFA', 'noMfa', {}],
  ['globalAdmins.count', 'Global admins', 'globalAdmins', { bad: (n) => n > 4 || n < 2, warnOnly: true }],
  ['inactive.count', 'Inactive 90d', 'inactive', { warnOnly: true }],
  ['devices.stale', 'Stale devices', 'devices', { warnOnly: true }],
  ['devices.noncompliant', 'Non-compliant', 'devices', {}],
];
async function runMsp() {
  if (msp.running) return;
  msp.running = true;
  msp.rows = [];
  $('#msp-run').disabled = true;
  $('#msp-export').disabled = true;
  $('#msp-tiles').innerHTML = '';
  $('#msp-table').innerHTML = `<div class="card card-pad"><div class="picker-msg"><span class="spinner sm"></span>Checking every saved tenant…</div></div>`;
  const stop = await listen('msp-tenant', (e) => { msp.rows.push(e.payload); drawMsp(); });
  try {
    msp.rows = await invoke('all_tenants_report');
    drawMsp();
  } catch (e) {
    $('#msp-table').innerHTML = emptyState('alert', "Couldn't run the report", String(e));
  } finally {
    stop();
    msp.running = false;
    $('#msp-run').disabled = false;
    $('#msp-export').disabled = !msp.rows.length;
  }
}
const mspNum = (r, path) => path.split('.').reduce((v, k) => (v == null ? v : v[k]), r);
function mspCell(r, path, note, { bad = (n) => n > 0, warnOnly = false } = {}) {
  const n = mspNum(r, path);
  if (n == null) return `<td class="num"><span class="na" title="${esc(r.notes?.[note] || '')}">${esc(mspShort(r.notes?.[note]))}</span></td>`;
  return `<td class="num"><span class="${bad(n) ? (warnOnly ? 'txt-warn' : 'txt-danger') : ''}">${n.toLocaleString()}</span></td>`;
}
function mspList(title, list, line) {
  if (!list?.count) return '';
  const more = list.count - list.items.length;
  return `<div class="msp-list"><b>${esc(title)} <span class="count">${list.count}</span></b>
    <ul>${list.items.map((x) => `<li>${line(x)}</li>`).join('')}${more > 0 ? `<li class="sub">and ${more} more</li>` : ''}</ul></div>`;
}
const mspPerson = (u) => `${esc(u.displayName || u.userPrincipalName)}<span class="sub"> ${esc(u.userPrincipalName)}</span>`;
function mspDetail(r) {
  const notes = Object.entries(r.notes || {});
  const parts = [
    r.licences?.length ? `<div class="msp-list"><b>Unused paid seats <span class="count">${r.unusedLicences}</span></b><ul>${r.licences.map((l) => `<li>${esc(skuName(l.sku))}<span class="sub"> ${l.unused} of ${l.enabled} unused</span></li>`).join('')}</ul></div>` : '',
    mspList('Blocked but still licensed', r.blocked, mspPerson),
    mspList('Admins without MFA', r.noMfa?.admins, mspPerson),
    mspList('Everyone without MFA', r.noMfa, mspPerson),
    mspList('Global Administrators', r.globalAdmins, mspPerson),
    mspList('Licensed, no sign-in for 90 days', r.inactive, mspPerson),
    r.devices?.stale ? `<div class="msp-list"><b>Devices not seen for 30 days <span class="count">${r.devices.stale}</span></b><ul>${r.devices.staleItems.map((d) => `<li>${esc(d.deviceName)}<span class="sub"> ${esc(d.userPrincipalName || 'no user')} · ${esc(ago(d.lastSync))}</span></li>`).join('')}${r.devices.stale > r.devices.staleItems.length ? `<li class="sub">and ${r.devices.stale - r.devices.staleItems.length} more</li>` : ''}</ul></div>` : '',
  ].filter(Boolean);
  return `<div class="msp-detail">${parts.length ? parts.join('') : '<span class="sub">Nothing needs attention here.</span>'}
    ${notes.length ? `<div class="msp-notes">${notes.map(([k, v]) => `<span class="chip warn" title="${esc(v)}">${esc(MSP_NOTE[k] || k)}: ${esc(v)}</span>`).join('')}</div>` : ''}</div>`;
}
const MSP_NOTE = { licences: 'Licences', blocked: 'Blocked accounts', noMfa: 'MFA', globalAdmins: 'Admins', inactive: 'Inactive accounts', devices: 'Devices' };
function mspSorted() {
  const { key, dir } = msp.sort;
  const val = (r) => (key === 'tenantName' ? String(r.tenantName).toLowerCase() : key === 'score' ? mspScore(r) : mspNum(r, key));
  return [...msp.rows].sort((a, b) => {
    if (a.ok !== b.ok) return a.ok ? -1 : 1; // tenants that need a sign-in go last
    const x = val(a), y = val(b);
    if (x == null || y == null) return x == null && y == null ? 0 : x == null ? 1 : -1; // checks that couldn't run go last
    return (x < y ? -1 : x > y ? 1 : 0) * dir || String(a.tenantName).localeCompare(String(b.tenantName));
  });
}
function drawMsp() {
  const rows = mspSorted();
  const ok = rows.filter((r) => r.ok);
  const sum = (path) => ok.reduce((t, r) => t + (mspNum(r, path) || 0), 0);
  const tile = (label, value, sub, cls = '') => `<div class="card tile ${cls}"><span class="hint">${label}</span><b>${value}</b><span class="hint">${sub}</span></div>`;
  const adminsNoMfa = sum('noMfa.admins.count');
  $('#msp-tiles').innerHTML = [
    tile('Tenants', ok.length, rows.length > ok.length ? `${rows.length - ok.length} need you to sign in` : msp.running ? 'still checking…' : 'all checked', rows.length > ok.length ? 'warn' : ''),
    tile('Unused paid seats', sum('unusedLicences'), 'across every tenant', sum('unusedLicences') ? 'warn' : ''),
    tile('Blocked but licensed', sum('blocked.count'), 'licences you could reclaim', sum('blocked.count') ? 'warn' : ''),
    tile('Without MFA', sum('noMfa.count'), adminsNoMfa ? `${adminsNoMfa} of them admins` : 'no admins among them', adminsNoMfa ? 'danger' : sum('noMfa.count') ? 'warn' : ''),
    tile('Stale devices', sum('devices.stale'), 'not seen for 30 days', sum('devices.stale') ? 'warn' : ''),
  ].join('');
  if (!rows.length) return;
  const th = (key, label, num = true) => {
    const on = msp.sort.key === key;
    return `<th class="${num ? 'num ' : ''}sortable ${on ? 'sorted' : ''}" data-msp-sort="${key}" aria-sort="${on ? (msp.sort.dir > 0 ? 'ascending' : 'descending') : 'none'}">${esc(label)}${on ? (msp.sort.dir > 0 ? ' ↑' : ' ↓') : ''}</th>`;
  };
  $('#msp-table').innerHTML = `<div class="card results"><div class="table-wrap"><table class="msp-table"><thead><tr>
    ${th('tenantName', 'Tenant', false)}${MSP_COLS.map(([k, l]) => th(k, l)).join('')}${th('score', 'Secure Score')}<th></th></tr></thead><tbody>
    ${rows.map((r) => {
      if (!r.ok) return `<tr><td><b>${esc(r.tenantName)}</b><div class="sub">${esc(r.account)}</div></td>
        <td colspan="9"><span class="sub">${esc(r.error)}</span></td>
        <td class="row-actions"><button class="btn sm" data-msp-open="${esc(r.profileId)}">Sign in</button></td></tr>`;
      const sc = r.secureScore;
      const pct = sc && sc.max ? Math.round((sc.current / sc.max) * 100) : null;
      return `<tr class="clickable" data-msp-row="${esc(r.tenantId)}">
        <td><b>${esc(r.tenantName)}</b><div class="sub">${esc(r.account)}</div></td>
        ${MSP_COLS.map(([k, , note, o]) => mspCell(r, k, note, o)).join('')}
        <td class="num">${pct == null ? '<span class="sub">—</span>' : `<span class="${pct < 50 ? 'txt-warn' : ''}">${pct}%</span>`}</td>
        <td class="row-actions"><button class="btn sm ghost" data-msp-open="${esc(r.profileId)}" title="Switch to this tenant">Open</button></td></tr>
        ${msp.open.has(r.tenantId) ? `<tr class="detail-row"><td colspan="11">${mspDetail(r)}</td></tr>` : ''}`;
    }).join('')}
  </tbody></table></div></div>
  <p class="hint" style="margin-top:10px">Click a tenant for names, or a column heading to sort. "needs P1" and "no Intune" mean that check needs a licence the tenant doesn't have. Global admins are flagged when there are fewer than 2 or more than 4.</p>`;
}
function exportMsp() {
  const header = ['Tenant', 'Tenant ID', 'Account', 'Unused paid seats', 'Unused seats by licence', 'Blocked but licensed', 'Without MFA', 'Admins without MFA',
    'Global admins', 'Licensed, inactive 90 days', 'Intune devices', 'Stale devices (30 days)', 'Non-compliant devices', 'Secure Score %', 'Notes'];
  const lines = [...msp.rows].sort((a, b) => String(a.tenantName).localeCompare(String(b.tenantName))).map((r) => {
    const sc = r.secureScore;
    const n = (p) => mspNum(r, p) ?? '';
    return [r.tenantName, r.tenantId, r.account, n('unusedLicences'), (r.licences || []).map((l) => `${skuName(l.sku)}: ${l.unused}`).join('; '),
      n('blocked.count'), n('noMfa.count'), n('noMfa.admins.count'), n('globalAdmins.count'), n('inactive.count'), n('devices.total'), n('devices.stale'),
      n('devices.noncompliant'), sc && sc.max ? Math.round((sc.current / sc.max) * 100) : '',
      r.ok ? Object.entries(r.notes || {}).map(([k, v]) => `${MSP_NOTE[k] || k}: ${v}`).join('; ') : r.error].map((c) => csvCell(c));
  });
  saveCsv(`all-tenants-${stamp()}.csv`, header, lines);
}

// ------------------------------------------------------------------ navigation
function showView(v) {
  $$('.nav-item').forEach((b) => b.classList.toggle('active', b.dataset.view === v));
  $$('.view').forEach((s) => s.classList.toggle('active', s.id === 'view-' + v));
  $('.content').scrollTop = 0;
  if (v === 'audit') loadAudit();
  if (v === 'signins' && !si.loaded) loadSignIns();
  if (v === 'devices' && !devState.loaded) runDeviceSearch('');
  if (v === 'overview' && !ov.loaded) loadOverview();
  if (v === 'msp' && !msp.rows.length && !msp.running) runMsp();
  else if (v === 'msp' && msp.rows.length && !$('#msp-table').innerHTML) { drawMsp(); $('#msp-export').disabled = false; }
  if (v === 'respond' && !rs.busy) loadRespond();
  if (v === 'caswitch' && !cs.busy) openCaSwitch();
  if (v === 'create') drawExchangeQueue();
  if (v === 'recycle' && !rb.loaded) loadRecycle();
  if (v === 'shared' && !sm.loaded) loadShared();
  if (v === 'dls' && !dl.loaded) loadDls();
}

// ------------------------------------------------------------------ user lookup
const lookup = { timer: null, seq: 0, activeId: null, detail: null, all: null, loading: null, filter: 'all', shown: 0, selected: new Map(), lastRows: [] };
const USER_FILTERS = [
  ['all', 'All', () => true],
  ['members', 'Members', (u) => u.userType !== 'Guest'],
  ['guests', 'Guests', (u) => u.userType === 'Guest'],
  ['blocked', 'Blocked', (u) => u.accountEnabled === false],
];
const LIST_PAGE = 500;

/** Every user in the tenant, loaded once per sign-in. */
function loadAllUsers() {
  if (!lookup.loading) {
    lookup.loading = invoke('list_users')
      .then((users) => { lookup.all = users; return users; })
      .catch((e) => { lookup.loading = null; throw e; });
  }
  return lookup.loading;
}
const userMatches = (u, q) => !q || [u.displayName, u.userPrincipalName, u.mail].some((v) => (v || '').toLowerCase().includes(q));
/** Users matching a search, from the full list when it has loaded, otherwise from Graph. */
async function findUsers(q, limit = 300) {
  const t = q.trim().toLowerCase();
  if (!lookup.all && t.length >= 2) return invoke('search_users', { query: q });
  const all = await loadAllUsers().catch(() => null);
  if (!all) return t.length >= 2 ? invoke('search_users', { query: q }) : [];
  const hits = all.filter((u) => userMatches(u, t));
  // An object ID or an alias isn't in the list's fields: ask Graph.
  if (!hits.length && t.length >= 2) return invoke('search_users', { query: q });
  return hits.slice(0, limit);
}

function lookupEmpty() {
  if (!lookup.activeId) $('#lookup-detail').innerHTML = emptyState('user', 'No user selected', 'Pick someone from the list to see their profile, groups, licences and sign-in activity.');
  $('#lookup-results').innerHTML = '<div class="empty"><div class="spinner"></div><p class="hint">Loading users…</p></div>';
  loadAllUsers().then(() => showUserList()).catch((e) => {
    $('#lookup-results').innerHTML = emptyState('search', 'Find a user', `Search across display names, UPNs and email addresses. (Couldn't list every user: ${e})`);
  });
}

/** The full list, narrowed by the search box and the filter. */
function showUserList({ more = false } = {}) {
  if (!lookup.all) return;
  const q = $('#lookup-q').value.trim().toLowerCase();
  const test = USER_FILTERS.find((f) => f[0] === lookup.filter)[2];
  const rows = lookup.all.filter((u) => test(u) && userMatches(u, q));
  lookup.lastRows = rows;
  lookup.shown = more ? lookup.shown + LIST_PAGE : LIST_PAGE;
  const el = $('#lookup-results');
  const top = more ? el.scrollTop : 0;
  const counts = Object.fromEntries(USER_FILTERS.map(([k, , f]) => [k, lookup.all.filter(f).length]));
  const head = `<div class="list-head"><div class="seg sm" data-filters>${USER_FILTERS.map(([k, label]) =>
      `<button class="${k === lookup.filter ? 'active' : ''}" data-filter="${k}">${label} <span class="hint">${counts[k]}</span></button>`).join('')}</div>
    <label class="check-inline" title="Select everyone in this list"><input type="checkbox" data-pickall ${rows.length && rows.every((u) => lookup.selected.has(u.id)) ? 'checked' : ''} /></label>
    <span class="hint">${q ? `${rows.length} match${rows.length === 1 ? '' : 'es'}` : `${rows.length} user${rows.length === 1 ? '' : 's'}`}
      <button class="btn sm ghost icon" data-density title="${document.body.classList.contains('compact') ? 'Comfortable rows' : 'Compact rows'}">${icon('list', 'sm')}</button><button class="btn sm ghost icon" data-reload title="Reload the list">${icon('refresh', 'sm')}</button></span></div>`;
  if (!rows.length) {
    el.innerHTML = head + emptyState('search', 'No users found', q ? 'Press Enter to search by object ID or alias too.' : 'Nobody matches this filter.');
    return;
  }
  el.innerHTML = head + userRows(rows.slice(0, lookup.shown)) +
    (rows.length > lookup.shown ? `<button class="btn sm ghost list-more" data-more>Show ${Math.min(LIST_PAGE, rows.length - lookup.shown)} more of ${rows.length - lookup.shown}</button>` : '') +
    selBar();
  el.scrollTop = top;
}

async function runLookup(q) {
  const my = ++lookup.seq;
  $('#lookup-spin').classList.remove('hidden');
  try {
    const users = await invoke('search_users', { query: q });
    if (my !== lookup.seq) return;
    renderUserList(users);
    if (users.length === 1) selectUser(users[0].id);
  } catch (e) {
    if (my === lookup.seq) $('#lookup-results').innerHTML = emptyState('alert', 'Search failed', String(e));
  } finally {
    if (my === lookup.seq) $('#lookup-spin').classList.add('hidden');
  }
}

function renderUserList(users) {
  const el = $('#lookup-results');
  if (!users.length) {
    el.innerHTML = emptyState('search', 'No users found', 'Try part of a name, a full UPN, or an object ID.');
    return;
  }
  lookup.lastRows = users;
  el.innerHTML = userRows(users) + selBar();
}
function userRows(users) {
  return users.map((u) => `<div class="result-item ${u.id === lookup.activeId ? 'active' : ''}" data-id="${esc(u.id)}">
      <input type="checkbox" class="pick" data-pick="${esc(u.id)}" ${lookup.selected.has(u.id) ? 'checked' : ''} title="Select" />
      ${avatar(u.displayName)}
      <div class="meta"><b>${esc(u.displayName)}</b><span>${esc(u.userPrincipalName)}</span></div>
      <div class="tags">${u.userType === 'Guest' ? '<span class="chip accent">Guest</span>' : ''}${u.accountEnabled === false ? '<span class="chip danger">Blocked</span>' : ''}</div>
    </div>`).join('');
}

/** The bar of actions for the ticked users. */
function selBar() {
  const n = lookup.selected.size;
  if (!n) return '';
  return `<div class="sel-bar"><b>${n} selected</b><span class="spacer"></span>
    <button class="btn sm" data-selact="export" title="Save the selected users as a report">${icon('download', 'sm')}Export</button>
    <button class="btn sm" data-selact="group" title="Add or remove them from a group">${icon('users', 'sm')}Group</button>
    <button class="btn sm" data-selact="licences" title="Assign or remove licences">${icon('badge', 'sm')}Licences</button>
    <button class="btn sm" data-selact="offboard" title="Offboard them as a list">${icon('userMinus', 'sm')}Offboard</button>
    <button class="btn sm ghost icon" data-selact="clear" title="Clear the selection">${icon('x', 'sm')}</button></div>`;
}
function refreshSel() {
  const el = $('#lookup-results');
  el.querySelector('.sel-bar')?.remove();
  el.insertAdjacentHTML('beforeend', selBar());
  $$('[data-pick]', el).forEach((c) => { c.checked = lookup.selected.has(c.dataset.pick); });
  const all = $('[data-pickall]', el);
  if (all) all.checked = lookup.lastRows.length > 0 && lookup.lastRows.every((u) => lookup.selected.has(u.id));
}
/** Sends the ticked users to another screen as a pasted list. */
function selToList(view, textarea, after) {
  const upns = [...lookup.selected.values()].map((u) => u.userPrincipalName).filter(Boolean);
  showView(view);
  $(textarea).value = upns.join('\n');
  after?.();
  toast(`${upns.length} ${upns.length === 1 ? 'person' : 'people'} added to the list`, 'info');
}
function selAction(act) {
  const users = [...lookup.selected.values()];
  if (act === 'clear') { lookup.selected.clear(); refreshSel(); return; }
  if (act === 'export') {
    const tenant = slug(app.session?.tenantName || 'tenant');
    saveReport({
      base: `${tenant}-selected-users-${stamp()}`, title: 'Selected users',
      summary: [['Users', users.length], ['Blocked', users.filter((u) => u.accountEnabled === false).length], ['Guests', users.filter((u) => u.userType === 'Guest').length]],
      sheets: [{ name: 'Users', columns: ['Display name', 'UPN', 'Email', 'Job title', 'Department', 'Type', 'Sign-in'],
        rows: users.map((u) => [u.displayName, u.userPrincipalName, u.mail || '', u.jobTitle || '', u.department || '', u.userType || 'Member', u.accountEnabled === false ? 'Blocked' : 'Enabled']), status: [6] }],
    });
    return;
  }
  if (act === 'group') return selToList('group', '#group-users', updateGroupCount);
  if (act === 'licences') return selToList('licenses', '#lic-users', updateLicCount);
  if (act === 'offboard') {
    selToList('offboard', '#off-list', () => { setOffMode('many'); updateOffCount(); });
  }
}

async function selectUser(id, { keepScroll = false } = {}) {
  lookup.activeId = id;
  $$('#lookup-results .result-item').forEach((r) => r.classList.toggle('active', r.dataset.id === id));
  const el = $('#lookup-detail');
  const scroll = el.scrollTop;
  if (!keepScroll) el.innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    const d = await invoke('get_user_details', { id });
    if (lookup.activeId !== id) return;
    lookup.detail = d;
    renderUserDetail(d);
    if (keepScroll) el.scrollTop = scroll;
    loadMfaSection(d.user);
    loadUserDevices(d.user);
    loadUserApps(d.user);
  } catch (e) {
    if (lookup.activeId === id) el.innerHTML = emptyState('alert', "Couldn't load user", String(e));
  }
}

function kvGrid(pairs) {
  const items = pairs.filter(([, v]) => v !== undefined && v !== null && v !== '');
  if (!items.length) return '<span class="hint">Nothing recorded</span>';
  return `<dl class="kv">${items.map(([k, v, html]) => `<div><dt>${esc(k)}</dt><dd>${html ? v : esc(v)}</dd></div>`).join('')}</dl>`;
}
const when = (s) => (fmtDate(s) ? `<span class="nowrap">${esc(fmtDate(s))}</span><div class="hint">${esc(ago(s))}</div>` : '');
const person = (p) => `<div class="person" data-user="${esc(p.id)}">${avatar(p.displayName, 'sm')}<div><b>${esc(p.displayName)}</b><span>${esc(p.jobTitle || p.userPrincipalName || '')}</span></div></div>`;

function renderUserDetail(d) {
  const u = d.user;
  const guest = u.userType === 'Guest';
  const chips = [
    u.accountEnabled ? '<span class="chip success"><span class="d"></span>Enabled</span>' : '<span class="chip danger"><span class="d"></span>Sign-in blocked</span>',
    guest ? `<span class="chip accent">Guest${u.externalUserState ? ' · ' + esc(u.externalUserState) : ''}</span>` : '<span class="chip">Member</span>',
    u.onPremisesSyncEnabled ? '<span class="chip info">Synced from AD</span>' : '<span class="chip">Cloud only</span>',
    d.roles.length ? `<span class="chip warn">${icon('shield', 'sm')}Admin</span>` : '',
  ].join('');
  const aliases = (u.proxyAddresses || [])
    .filter((p) => /^smtp:/i.test(p))
    .map((p) => `<span class="chip ${p.startsWith('SMTP:') ? 'accent' : ''}" title="${p.startsWith('SMTP:') ? 'Primary' : 'Alias'}">${esc(p.slice(5))}</span>`)
    .join('');
  const si = d.signInActivity;
  const entra = `https://entra.microsoft.com/#view/Microsoft_AAD_UsersAndTenants/UserProfileMenuBlade/~/overview/userId/${encodeURIComponent(u.id)}`;

  $('#lookup-detail').innerHTML = `
  <div class="detail-top">
    <div class="detail-head">
      ${avatar(u.displayName, 'lg')}
      <div class="meta"><h2 class="selectable">${esc(u.displayName)}</h2>
        <div class="sub selectable">${esc(u.userPrincipalName)}${u.jobTitle ? ' · ' + esc(u.jobTitle) : ''}</div>
        <div class="chips">${chips}</div></div>
      <div class="actions">
        <button class="btn sm" data-copy="${esc(u.userPrincipalName)}" title="Copy UPN">${icon('copy', 'sm')}UPN</button>
        <button class="btn sm" data-copy="${esc(u.id)}" title="Copy object ID">${icon('copy', 'sm')}ID</button>
        <button class="btn sm" data-open="${esc(entra)}" title="Open in Entra admin center">${icon('external', 'sm')}Entra</button>
      </div>
    </div>
    <div class="detail-actions">
      <button class="btn sm" data-act="edit">${icon('edit', 'sm')}Edit</button>
      <button class="btn sm" data-act="reset">${icon('key', 'sm')}Reset password</button>
      ${u.accountEnabled
        ? `<button class="btn sm" data-act="block">${icon('lock', 'sm')}Block sign-in</button>`
        : `<button class="btn sm" data-act="unblock">${icon('unlock', 'sm')}Unblock sign-in</button>`}
      <button class="btn sm" data-act="revoke">${icon('zap', 'sm')}Revoke sessions</button>
      <button class="btn sm" data-act="licenses">${icon('badge', 'sm')}Manage licences</button>
      <button class="btn sm" data-act="signins">${icon('activity', 'sm')}Sign-in logs</button>
      <span class="spacer"></span>
      <button class="btn sm danger-soft" data-act="offboard">${icon('userMinus', 'sm')}Offboard</button>
    </div>
    <div class="detail-shortcuts">
      <button class="btn sm ghost" data-mfa="tap">${icon('zap', 'sm')}Temporary Access Pass</button>
      <button class="btn sm ghost" data-gadd>${icon('plus', 'sm')}Add to group</button>
      ${u.mail ? `<button class="btn sm ghost" data-mbx="permissions">${icon('inbox', 'sm')}Mailbox</button>` : ''}
      <button class="btn sm ghost" data-hub="like" title="Start a new account with this person's job details, manager, licences and groups">${icon('userPlus', 'sm')}New account like this</button>
      <button class="btn sm ghost" data-hub="audit" title="What this app has changed for them">${icon('list', 'sm')}Activity log</button>
      <button class="btn sm ghost" data-hub="entra" title="Changes to this account in Entra, by anyone">${icon('file', 'sm')}Entra audit log</button>
    </div>
  </div>
  <div class="detail-body">
    <div class="section"><h4>Profile</h4>${kvGrid([
      ['Email', u.mail], ['Job title', u.jobTitle], ['Department', u.department], ['Company', u.companyName],
      ['Office', u.officeLocation], ['Employee ID', u.employeeId], ['Employee type', u.employeeType],
      ['Mobile', u.mobilePhone], ['Business phone', (u.businessPhones || []).join(', ')],
      ['Location', [u.city, u.state, u.country].filter(Boolean).join(', ')], ['Usage location', u.usageLocation],
      ['Preferred language', u.preferredLanguage], ['Mail nickname', u.mailNickname],
      ['Created', when(u.createdDateTime), true], ['Password last changed', when(u.lastPasswordChangeDateTime), true],
      ['Object ID', `<span class="mono">${esc(u.id)}</span>`, true],
      ...(guest ? [['Invitation state changed', when(u.externalUserStateChangeDateTime), true], ['Other emails', (u.otherMails || []).join(', ')]] : []),
      ...(u.onPremisesSyncEnabled ? [['On-prem account', u.onPremisesSamAccountName], ['Last directory sync', when(u.onPremisesLastSyncDateTime), true]] : []),
    ])}</div>
    <div class="section"><h4>${icon('clock', 'sm')}Sign-in activity <span class="spacer"></span><button class="btn sm ghost" data-act="signins">${icon('activity', 'sm')}Troubleshoot sign-in</button></h4>${si
      ? kvGrid([
        ['Last interactive sign-in', when(si.lastSignInDateTime), true],
        ['Last non-interactive sign-in', when(si.lastNonInteractiveSignInDateTime), true],
        ['Last successful sign-in', when(si.lastSuccessfulSignInDateTime), true],
      ])
      : `<span class="hint">Not available${d.signInNote ? ': ' + esc(d.signInNote) : ''}. Requires Entra ID P1 and AuditLog.Read.All.</span>`}</div>
    ${u.mail ? `<div class="section"><h4>${icon('inbox', 'sm')}Mailbox <span class="hint" style="text-transform:none;letter-spacing:0;font-weight:400">Exchange Online</span></h4>
      <div class="chip-row">
        <button class="btn sm" data-mbx="storage">${icon('inbox', 'sm')}Size &amp; archive</button>
        <button class="btn sm" data-mbx="permissions">${icon('users', 'sm')}Permissions &amp; calendar</button>
        <button class="btn sm" data-mbx="rules">${icon('shield', 'sm')}Forwarding &amp; inbox rules</button>
        <button class="btn sm" data-mbx="autoreply">${icon('clock', 'sm')}Automatic replies</button>
        <button class="btn sm" data-mbx="settings">${icon('mail', 'sm')}Addresses &amp; settings</button>
        <button class="btn sm ghost" data-trace="${esc(u.mail)}">${icon('mail', 'sm')}Message trace</button>
      </div></div>` : ''}
    <div class="section" id="mfa-section"><h4>${icon('key', 'sm')}MFA &amp; sign-in methods</h4><div class="picker-msg"><span class="spinner sm"></span>Loading methods…</div></div>
    <div class="section" id="devices-section"><h4>${icon('laptop', 'sm')}Devices</h4><div class="picker-msg"><span class="spinner sm"></span>Loading devices…</div></div>
    ${aliases ? `<div class="section"><h4>Email addresses</h4><div class="chip-row">${aliases}</div></div>` : ''}
    <div class="section"><h4>Manager</h4>${d.manager ? person(d.manager) : '<span class="hint">No manager set</span>'}
      ${d.directReports.length ? `<h4 style="margin-top:16px">Direct reports <span class="count">${d.directReports.length}</span></h4><div>${d.directReports.map(person).join('')}</div>` : ''}</div>
    <div class="section"><h4>${icon('badge', 'sm')}Licences <span class="count">${d.licenses.length}</span></h4>
      ${d.licenses.length ? `<div class="chip-row">${d.licenses.map((l) => `<span class="chip accent" title="${esc(l.skuPartNumber)}">${esc(skuName(l.skuPartNumber))}${l.viaGroup ? ' · via group' : ''}</span>`).join('')}</div>` : '<span class="hint">No licences assigned</span>'}</div>
    ${d.roles.length ? `<div class="section"><h4>${icon('shield', 'sm')}Admin roles <span class="count">${d.roles.length}</span></h4><div class="chip-row">${d.roles.map((r) => `<span class="chip warn">${esc(r)}</span>`).join('')}</div></div>` : ''}
    <div class="section"><h4>${icon('users', 'sm')}Groups <span class="count">${d.groups.length}</span>
      ${d.groups.length > 6 ? '<input type="text" class="mini-filter" placeholder="Filter groups…" data-group-filter />' : ''}
      <span class="spacer"></span><button class="btn sm ghost" data-gadd>${icon('plus', 'sm')}Add to group</button></h4>
      ${groupRows(d.groups, u.id)}
    </div>
    <div class="section" id="apps-section"><h4>${icon('sparkle', 'sm')}Apps</h4><div class="picker-msg"><span class="spinner sm"></span>Loading apps…</div></div>
  </div>`;
}

async function userAction(act) {
  const d = lookup.detail;
  if (!d) return;
  const u = d.user;
  const name = esc(u.displayName);
  try {
    if (act === 'block' || act === 'unblock') {
      // Instant, with Undo: blocking someone is usually urgent and easy to reverse.
      const block = act === 'block';
      const set = async (enabled) => { await invoke('set_account_enabled', { id: u.id, enabled }); if (lookup.activeId === u.id) selectUser(u.id, { keepScroll: true }); };
      await set(!block);
      toast(block ? `Blocked sign-in for ${u.displayName}. Existing sessions carry on until they expire: revoke sessions to sign them out now.` : `Unblocked ${u.displayName}`, 'success', { undo: () => set(block) });
    } else if (act === 'revoke') {
      if (!(await confirmModal({ title: 'Revoke all sessions?', body: `Signs <b>${name}</b> out of every app and device. They'll need to sign in again.`, confirm: 'Revoke sessions', danger: true }))) return;
      await invoke('revoke_sessions', { id: u.id });
      toast(`Revoked sessions for ${u.displayName}`, 'success');
    } else if (act === 'reset') {
      await resetPasswordModal(u);
    } else if (act === 'licenses') {
      await licenceModal(d);
    } else if (act === 'edit') {
      await editUserModal(d);
    } else if (act === 'signins') {
      si.pick.set({ id: u.id, displayName: u.displayName, userPrincipalName: u.userPrincipalName, accountEnabled: u.accountEnabled });
      showView('signins');
    } else if (act === 'offboard') {
      showView('offboard');
      offPick.set({ id: u.id, displayName: u.displayName, userPrincipalName: u.userPrincipalName, accountEnabled: u.accountEnabled });
    }
  } catch (e) {
    toast(String(e), 'error');
  }
}

/** Shortcuts from a user's page to other pages, already filled in for them. */
function userShortcut(kind, u) {
  const who = { id: u.id, displayName: u.displayName, userPrincipalName: u.userPrincipalName, accountEnabled: u.accountEnabled };
  if (kind === 'like') {
    showView('create');
    $('#create-mode [data-mode=single]')?.click();
    copyPick.set(who);
    toast(`Filled in from ${u.displayName}: add the new person's name`, 'info', { log: false });
    fval('givenName').focus();
  } else if (kind === 'audit') {
    showView('audit');
    $('#audit-filter').value = u.userPrincipalName;
    drawAudit();
  } else if (kind === 'entra') {
    showView('entraaudit');
    ea.targetPick.set({ ...who, _k: 'user' });
    runEntraAudit();
  }
}

async function resetPasswordModal(u) {
  const initial = await invoke('generate_password');
  const res = await openModal({
    title: `Reset password for ${u.displayName}`,
    body: `<div class="stack">
      <label class="field">New password
        <div class="input-group"><input type="text" id="rp-pw" spellcheck="false" value="${esc(initial)}" class="mono" />
        <button type="button" class="btn" id="rp-gen">${icon('sparkle', 'sm')}Generate</button></div>
      </label>
      <label class="switch"><input type="checkbox" id="rp-force" checked /><span class="track"></span>Require change at next sign-in</label>
    </div>`,
    actions: [
      { label: 'Cancel', value: null },
      { label: 'Reset password', kind: 'primary', value: (m) => ({ password: $('#rp-pw', m).value, force: $('#rp-force', m).checked }) },
    ],
    onMount: (m) => $('#rp-gen', m).addEventListener('click', async () => { $('#rp-pw', m).value = await invoke('generate_password'); }),
  });
  if (!res) return;
  const pw = await invoke('reset_password', { id: u.id, password: res.password, forceChange: res.force });
  await openModal({
    title: 'Password reset',
    body: `<p>Share the new password with <b>${esc(u.displayName)}</b> securely.</p>
      <dl class="cred"><dt>Username</dt><dd class="selectable">${esc(u.userPrincipalName)}</dd><button class="btn sm ghost icon" data-c="${esc(u.userPrincipalName)}">${icon('copy', 'sm')}</button>
      <dt>Password</dt><dd class="selectable">${esc(pw)}</dd><button class="btn sm ghost icon" data-c="${esc(pw)}">${icon('copy', 'sm')}</button></dl>`,
    actions: [{ label: 'Copy both', kind: '', value: () => { copy(`Username: ${u.userPrincipalName}\nPassword: ${pw}`); return undefined; } }, { label: 'Done', kind: 'primary', value: null }],
    onMount: (m) => m.addEventListener('click', (e) => { const b = e.target.closest('[data-c]'); if (b) copy(b.dataset.c); }),
  });
}

async function licenceModal(d) {
  if (!app.skus.length) await loadSkus();
  const direct = d.licenses.filter((l) => l.direct).map((l) => l.skuId);
  const viaGroupOnly = d.licenses.filter((l) => l.viaGroup && !l.direct).map((l) => l.skuId);
  let list;
  const res = await openModal({
    title: `Licences for ${d.user.displayName}`,
    wide: true,
    body: `${d.user.usageLocation ? '' : `<div class="alert warn" style="margin:0 0 12px">${icon('alert', 'sm')}<span>No usage location is set, so new licences can't be assigned. Set one in Entra first.</span></div>`}
      <div id="lm-list" class="stack"></div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Save changes', kind: 'primary', value: () => list.get() }],
    onMount: (m) => { list = skuList($('#lm-list', m), { checked: direct, locked: viaGroupOnly }); },
  });
  if (!res) return;
  const lower = (a) => a.map((x) => x.toLowerCase());
  const add = res.filter((x) => !lower(direct).includes(x.toLowerCase()) && !lower(viaGroupOnly).includes(x.toLowerCase()));
  const remove = direct.filter((x) => !lower(res).includes(x.toLowerCase()));
  if (!add.length && !remove.length) return toast('No changes', 'info');
  await invoke('set_user_licenses', { id: d.user.id, add, remove });
  toast('Licences updated', 'success');
  loadSkus();
  selectUser(d.user.id, { keepScroll: true });
}

// ------------------------------------------------------------------ groups (single user / device)
/** Group rows with a remove button. memberId is the user or Entra device object. */
function groupRows(groups, memberId) {
  if (!groups.length) return '<span class="hint">Not a member of any groups</span>';
  return `<div class="group-list">${groups.map((g) => `<div class="group-row clickable" data-group="${esc(g.id)}" data-name="${esc(String(g.displayName || '').toLowerCase())}" title="View members and owners">
      <div class="gi">${icon('users', 'sm')}</div><div class="name">${esc(g.displayName)}</div>
      ${g.dynamic ? '<span class="chip info">Dynamic</span>' : ''}${g.synced ? '<span class="chip">AD-synced</span>' : ''}<span class="chip">${esc(g.kind)}</span>
      ${g.dynamic || g.synced
        ? `<span class="btn sm ghost icon locked" title="${esc(g.reason || '')}">${icon('lock', 'sm')}</span>`
        : `<button class="btn sm ghost icon" title="Remove from this group" data-gremove="${esc(g.id)}" data-gname="${esc(g.displayName)}" data-member="${esc(memberId)}">${icon('x', 'sm')}</button>`}
    </div>`).join('')}</div>`;
}

/** Removes straight away; the message offers Undo, which adds them back. */
async function removeFromGroup(groupId, groupName, memberId, memberName, refresh) {
  try {
    await invoke('group_remove_member', { groupId, memberId });
    toast(`Removed ${memberName} from ${groupName}`, 'success', {
      undo: async () => { await invoke('group_add_member', { groupId, memberId }); refresh?.(); },
    });
    refresh?.();
  } catch (e) {
    toast(String(e), 'error');
  }
}

async function addToGroupModal(memberId, memberName, refresh) {
  let pick;
  const g = await openModal({
    title: `Add ${memberName} to a group`,
    body: `<div class="stack"><div id="ag-pick"></div><span class="hint">Distribution lists are changed through Exchange Online and may ask you to sign in to it once.</span></div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Add to group', kind: 'primary', value: () => pick.get() || (toast('Choose a group', 'error'), undefined) }],
    onMount: (m) => { pick = groupPicker($('#ag-pick', m)); setTimeout(() => $('#ag-pick input', m)?.focus(), 50); },
  });
  if (!g) return;
  try {
    toast(await invoke('group_add_member', { groupId: g.id, memberId }), 'success');
    refresh?.();
  } catch (e) {
    toast(String(e), 'error');
  }
}

const MEMBER_ICON = { user: 'user', device: 'laptop', group: 'users', app: 'sparkle', contact: 'mail', other: 'dot' };
async function groupModal(groupId, onChange) {
  let data;
  let changed = false;
  const body = () => {
    const g = data.group;
    const locked = g.dynamic || g.synced;
    return `<div class="stack group-modal">
      <div class="chip-row"><span class="chip accent">${esc(g.kind)}</span>${g.dynamic ? '<span class="chip info">Dynamic</span>' : ''}${g.synced ? '<span class="chip">AD-synced</span>' : ''}
        ${g.mail ? `<span class="chip">${esc(g.mail)}</span>` : ''}${g.visibility ? `<span class="chip">${esc(g.visibility)}</span>` : ''}</div>
      ${g.description ? `<span class="hint">${esc(g.description)}</span>` : ''}
      ${g.membershipRule ? `<div class="hint">Rule: <span class="mono">${esc(g.membershipRule)}</span></div>` : ''}
      ${locked ? `<div class="alert warn" style="margin:0">${icon('lock', 'sm')}<span>${esc(g.reason)}</span></div>` : ''}
      <div class="section" style="padding-top:4px"><h4>Owners <span class="count">${data.owners.length}</span><span class="spacer"></span>
        ${g.synced ? '' : `<button class="btn sm ghost" data-gm="addOwner">${icon('plus', 'sm')}Add owner</button>`}</h4>
        ${memberRows(data.owners, !g.synced, 'removeOwner') || '<span class="hint">No owners</span>'}</div>
      <div class="section"><h4>Members <span class="count">${data.members.length}${data.truncated ? '+' : ''}</span>
        ${data.members.length > 8 ? '<input type="text" class="mini-filter" placeholder="Filter…" data-mfilter />' : ''}<span class="spacer"></span>
        ${locked ? '' : `<button class="btn sm ghost" data-gm="addMember">${icon('plus', 'sm')}Add member</button>`}</h4>
        <div class="member-scroll">${memberRows(data.members, !locked, 'removeMember') || '<span class="hint">No members</span>'}</div></div>
    </div>`;
  };
  const memberRows = (list, canRemove, act) => (list.length ? `<div class="method-list">${list.map((m) => `<div class="method-row" data-mname="${esc((m.displayName + ' ' + m.detail).toLowerCase())}">
      <div class="mi">${icon(MEMBER_ICON[m.kind] || 'dot', 'sm')}</div>
      <div class="txt"><b>${esc(m.displayName)}</b><div>${esc(m.detail)}${m.userType === 'Guest' ? ' · guest' : ''}${m.accountEnabled === false ? ' · sign-in blocked' : ''}</div></div>
      ${canRemove && m.kind !== 'contact' ? `<button class="btn sm ghost icon" title="Remove" data-gm="${act}" data-mid="${esc(m.id)}" data-mn="${esc(m.displayName)}">${icon('x', 'sm')}</button>` : ''}
    </div>`).join('')}</div>` : '');
  const load = async () => { data = await invoke('group_detail', { groupId }); };
  try { await load(); } catch (e) { return toast(String(e), 'error'); }
  await openModal({
    title: data.group.displayName,
    wide: true,
    body: `<div id="gm-body">${body()}</div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: (m) => {
      const redraw = async () => { await load(); $('#gm-body', m).innerHTML = body(); changed = true; };
      m.addEventListener('input', (e) => {
        if (!e.target.matches('[data-mfilter]')) return;
        const f = e.target.value.trim().toLowerCase();
        $$('.member-scroll .method-row', m).forEach((r) => r.classList.toggle('hidden', f && !r.dataset.mname.includes(f)));
      });
      m.addEventListener('click', async (e) => {
        const b = e.target.closest('[data-gm]');
        if (!b) return;
        const act = b.dataset.gm;
        try {
          if (act === 'addMember' || act === 'addOwner') {
            const box = $('.gm-add', m) || Object.assign(document.createElement('div'), { className: 'gm-add stack' });
            b.closest('.section').append(box);
            box.innerHTML = `<div class="gm-pick"></div><div class="row" style="justify-content:flex-end;gap:8px"><button class="btn sm" data-gm="cancelAdd">Cancel</button><button class="btn sm primary" data-gm="confirm-${act}">Add</button></div>`;
            box._pick = userPicker($('.gm-pick', box));
            setTimeout(() => $('.gm-pick input', box)?.focus(), 30);
          } else if (act === 'cancelAdd') {
            $('.gm-add', m)?.remove();
          } else if (act.startsWith('confirm-')) {
            const box = $('.gm-add', m);
            const u = box._pick.get();
            if (!u) return toast('Choose a user', 'error');
            b.disabled = true;
            if (act === 'confirm-addOwner') { await invoke('group_add_owner', { groupId, userId: u.id }); toast(`${u.displayName} is now an owner`, 'success'); }
            else toast(await invoke('group_add_member', { groupId, memberId: u.id }), 'success');
            await redraw();
          } else if (act === 'removeMember' || act === 'removeOwner') {
            const owner = act === 'removeOwner';
            const mid = b.dataset.mid, mn = b.dataset.mn;
            await invoke(owner ? 'group_remove_owner' : 'group_remove_member', owner ? { groupId, userId: mid } : { groupId, memberId: mid });
            toast(`Removed ${mn} as ${owner ? 'an owner' : 'a member'} of ${data.group.displayName}`, 'success', {
              undo: async () => {
                await invoke(owner ? 'group_add_owner' : 'group_add_member', owner ? { groupId, userId: mid } : { groupId, memberId: mid });
                changed = true;
                if (m.isConnected) await redraw(); else onChange?.();
              },
            });
            await redraw();
          }
        } catch (err) {
          b.disabled = false;
          toast(String(err), 'error');
        }
      });
    },
  });
  if (changed) onChange?.();
}

// ------------------------------------------------------------------ edit user
const EDIT_FIELDS = [
  ['displayName', 'Display name'], ['givenName', 'First name'], ['surname', 'Last name'],
  ['jobTitle', 'Job title'], ['department', 'Department'], ['companyName', 'Company'],
  ['officeLocation', 'Office'], ['employeeId', 'Employee ID'], ['mobilePhone', 'Mobile phone'],
  ['businessPhones', 'Business phone'], ['streetAddress', 'Street address'], ['city', 'City'],
  ['state', 'State'], ['country', 'Country'],
];

async function editUserModal(d) {
  const u = d.user;
  const orig = Object.fromEntries(EDIT_FIELDS.map(([k]) => [k, k === 'businessPhones' ? (u.businessPhones || [])[0] || '' : u[k] || '']));
  const [alias, domain] = String(u.userPrincipalName).split('@');
  if (!app.domains.length) await loadDomains();
  let mgrPick;
  let mgrChanged = false;
  const res = await openModal({
    title: `Edit ${u.displayName}`,
    wide: true,
    body: `<div class="stack edit-user">
      ${u.onPremisesSyncEnabled ? `<div class="alert warn" style="margin:0">${icon('alert', 'sm')}<span>This account is synced from Active Directory. Most details and the username must be changed in AD; changes here will be rejected.</span></div>` : ''}
      <div class="grid-3">${EDIT_FIELDS.map(([k, label]) => `<label class="field">${label}<input type="text" data-f="${k}" value="${esc(orig[k])}" /></label>`).join('')}
        <label class="field">Usage location<input type="text" data-f="usageLocation" maxlength="2" value="${esc(u.usageLocation || '')}" style="text-transform:uppercase" /></label></div>
      <div class="field">Manager<div id="eu-mgr"></div></div>
      <details class="rename" ${u.onPremisesSyncEnabled ? '' : ''}><summary>${icon('mail', 'sm')}Change username and email address</summary>
        <div class="stack" style="margin-top:12px">
          <span class="hint">Use this for a name change. They sign in with the new username straight away; Outlook, Teams and OneDrive on their devices may ask them to sign in again.</span>
          <div class="input-group"><input type="text" id="eu-alias" value="${esc(alias)}" spellcheck="false" /><span class="addon">@</span>
            <select id="eu-domain">${app.domains.map((x) => `<option ${x.toLowerCase() === String(domain).toLowerCase() ? 'selected' : ''}>${esc(x)}</option>`).join('')}</select></div>
          <label class="switch"><input type="checkbox" id="eu-email" checked /><span class="track"></span>Also change their primary email address (Exchange Online)</label>
          <label class="switch"><input type="checkbox" id="eu-keep" checked /><span class="track"></span>Keep the old address as an alias so mail sent to it still arrives</label>
        </div></details>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Save changes', kind: 'primary',
      value: (m) => {
        const changes = {};
        EDIT_FIELDS.forEach(([k]) => { const v = $(`[data-f=${k}]`, m).value.trim(); if (v !== String(orig[k]).trim()) changes[k] = v; });
        const ul = $('[data-f=usageLocation]', m).value.trim().toUpperCase();
        const newUpn = `${$('#eu-alias', m).value.trim()}@${$('#eu-domain', m).value}`.toLowerCase();
        const mgr = mgrPick.get();
        return {
          changes,
          usageLocation: ul !== (u.usageLocation || '') ? ul : null,
          managerId: mgrChanged ? (mgr ? mgr.id : '') : null,
          newUpn: newUpn !== String(u.userPrincipalName).toLowerCase() ? newUpn : null,
          updateEmail: $('#eu-email', m).checked, keepAlias: $('#eu-keep', m).checked,
        };
      },
    }],
    onMount: (m) => {
      mgrPick = userPicker($('#eu-mgr', m), { onChange: () => { mgrChanged = true; } });
      if (d.manager) { mgrPick.set(d.manager); mgrChanged = false; }
      $('#eu-email', m).addEventListener('change', (e) => { $('#eu-keep', m).disabled = !e.target.checked; });
    },
  });
  if (!res) return;
  const nothing = !Object.keys(res.changes).length && res.usageLocation === null && res.managerId === null && !res.newUpn;
  if (nothing) return toast('No changes', 'info');
  try {
    if (Object.keys(res.changes).length || res.usageLocation !== null || res.managerId !== null) {
      await invoke('update_user', { id: u.id, changes: res.changes, usageLocation: res.usageLocation, manager: { managerId: res.managerId } });
    }
    if (res.newUpn) {
      if (!(await confirmModal({ title: 'Change username?', body: `<b>${esc(u.userPrincipalName)}</b> → <b>${esc(res.newUpn)}</b>. They'll need to sign in with the new name.`, confirm: 'Change username' }))) return selectUser(u.id, { keepScroll: true });
      const msg = await invoke('rename_user', { id: u.id, newUpn: res.newUpn, updateEmail: res.updateEmail, keepOldAlias: res.keepAlias });
      toast(msg, /not changed/.test(msg) ? 'error' : 'success');
    } else {
      toast('Details saved', 'success');
    }
  } catch (e) {
    toast(String(e), 'error');
  }
  selectUser(u.id, { keepScroll: true });
}

// ------------------------------------------------------------------ apps (single user / device)
async function loadUserApps(u) {
  const el = () => (lookup.activeId === u.id ? $('#apps-section') : null);
  if (!el()) return;
  let list = null, err = '';
  try { list = await invoke('user_app_assignments', { id: u.id }); } catch (e) { err = String(e); }
  if (!el()) return;
  el().innerHTML = `<h4>${icon('sparkle', 'sm')}Apps <span class="count">${list ? list.length : 0}</span><span class="spacer"></span>
      <button class="btn sm ghost" data-app-act="intune">${icon('download', 'sm')}Install an Intune app</button>
      <button class="btn sm ghost" data-app-act="assign">${icon('plus', 'sm')}Give app access</button></h4>
    ${err ? `<span class="hint">Couldn't load app access: ${esc(err)}</span>`
      : list.length ? `<div class="method-list">${list.map((a) => `<div class="method-row"><div class="mi">${icon('sparkle', 'sm')}</div>
          <div class="txt"><b>${esc(a.app)}</b><div>${esc(a.role || 'Access')}${fmtDate(a.created) ? ` · since ${esc(fmtDate(a.created))}` : ''}</div></div>
          <button class="btn sm ghost icon" title="Remove access" data-app-act="remove" data-aid="${esc(a.id)}" data-aname="${esc(a.app)}">${icon('x', 'sm')}</button></div>`).join('')}</div>
        <div class="hint" style="margin-top:8px">Enterprise apps assigned directly to them. Access that comes from a group is managed through the group.</div>`
      : '<span class="hint">No enterprise apps assigned directly. Access may still come from their groups.</span>'}`;
}

async function assignAppModal(u) {
  let chosen = null;
  const res = await openModal({
    title: `Give ${u.displayName} access to an app`,
    body: `<div class="stack"><div id="aa-pick"></div><div id="aa-role"></div>
      <span class="hint">Gives single sign-on access to an enterprise app such as Salesforce or Zoom. Some apps also create the account on their side automatically (provisioning).</span></div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Give access', kind: 'primary',
      value: (m) => (chosen ? { app: chosen, roleId: $('#aa-role select', m)?.value || chosen.roles[0].id } : (toast('Choose an app', 'error'), undefined)),
    }],
    onMount: (m) => {
      picker($('#aa-pick', m), {
        placeholder: 'Search enterprise apps…',
        search: (q) => invoke('search_enterprise_apps', { query: q }),
        option: (a) => `<div class="avatar sm" style="background:var(--accent-soft);color:var(--accent)">${icon('sparkle', 'sm')}</div><div class="name"><b>${esc(a.displayName)}</b><span>${a.assignmentRequired ? 'Assignment required' : 'Open to everyone'}</span></div>`,
        selected: (a) => `<div class="picked"><div class="gi">${icon('sparkle')}</div><div class="name"><b>${esc(a.displayName)}</b><span>${a.roles.length} role${a.roles.length > 1 ? 's' : ''}</span></div>
          <button class="btn sm ghost icon" data-clear>${icon('x', 'sm')}</button></div>`,
        onChange: (a) => {
          chosen = a;
          $('#aa-role', m).innerHTML = a && a.roles.length > 1
            ? `<label class="field">Role<select>${a.roles.map((r) => `<option value="${esc(r.id)}">${esc(r.name)}</option>`).join('')}</select></label>` : '';
        },
      });
      setTimeout(() => $('#aa-pick input', m)?.focus(), 50);
    },
  });
  if (!res) return;
  try {
    await invoke('assign_app', { id: u.id, resourceId: res.app.id, appRoleId: res.roleId });
    toast(`${u.displayName} now has access to ${res.app.displayName}`, 'success');
    loadUserApps(u);
  } catch (e) {
    toast(String(e), 'error');
  }
}

async function removeAppAccess(u, assignmentId, appName) {
  if (!(await confirmModal({ title: 'Remove app access?', body: `<b>${esc(u.displayName)}</b> will no longer be able to sign in to <b>${esc(appName)}</b> (unless a group gives them access).`, confirm: 'Remove access', danger: true }))) return;
  try {
    await invoke('remove_app_assignment', { id: u.id, assignmentId, appName });
    toast(`Removed access to ${appName}`, 'success');
    loadUserApps(u);
  } catch (e) {
    toast(String(e), 'error');
  }
}

let intuneAppCache = null;
const INTENT = { required: ['accent', 'Required'], available: ['info', 'Available'], uninstall: ['danger', 'Uninstall'], availableWithoutEnrollment: ['info', 'Available (no enrolment)'] };
/**
 * Intune can only push apps to groups, so "install" means adding the user or
 * device to one of the groups the app is assigned to.
 * target: { kind: 'user'|'device', id (user id or Entra device object id), name, refresh }
 */
async function intuneInstallModal(target) {
  let apps;
  try {
    apps = intuneAppCache || (intuneAppCache = await invoke('intune_apps'));
  } catch (e) {
    return toast(String(e), 'error');
  }
  const draw = (f) => apps.filter((a) => !f || a.name.toLowerCase().includes(f) || a.publisher.toLowerCase().includes(f)).slice(0, 60).map((a) => {
    const usable = a.targets.filter((t) => t.kind === 'group' && t.intent !== 'uninstall' && !(target.kind === 'device' && t.intent === 'available'));
    const everyone = a.targets.find((t) => (t.kind === 'allUsers' || t.kind === 'allDevices') && t.intent !== 'uninstall');
    return `<div class="app-card">
      <div class="txt"><b>${esc(a.name)}</b><div class="hint">${esc(a.kind)}${a.publisher ? ' · ' + esc(a.publisher) : ''}</div></div>
      <div class="targets">
        ${everyone ? `<span class="hint">${INTENT[everyone.intent]?.[1] || everyone.intent} for ${esc(everyone.name.toLowerCase())}: nothing to do</span>` : ''}
        ${usable.map((t) => `<button class="btn sm" data-add-group="${esc(t.groupId)}" data-gname="${esc(t.name)}" data-app="${esc(a.name)}">
          <span class="chip ${INTENT[t.intent]?.[0] || ''}">${INTENT[t.intent]?.[1] || esc(t.intent)}</span>${esc(t.name)}</button>`).join('')}
        ${!usable.length && !everyone ? '<span class="hint">No group it can be added through</span>' : ''}
      </div></div>`;
  }).join('') || '<span class="hint">No assigned apps match.</span>';
  await openModal({
    title: `Install an app for ${target.name}`,
    wide: true,
    body: `<div class="stack">
      <span class="hint">Intune installs apps through group assignments. Pick the app and the group to add ${target.kind === 'device' ? 'this device' : 'them'} to; <b>Required</b> installs automatically, <b>Available</b> shows it in Company Portal.${target.kind === 'device' ? ' Available apps only work for users, so they aren\'t shown here.' : ''}</span>
      <div class="search-bar" style="height:40px;margin:0">${icon('search')}<input type="text" id="ia-q" placeholder="Filter apps…" /></div>
      <div class="app-list" id="ia-list">${draw('')}</div></div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: (m) => {
      $('#ia-q', m).addEventListener('input', (e) => { $('#ia-list', m).innerHTML = draw(e.target.value.trim().toLowerCase()); });
      setTimeout(() => $('#ia-q', m).focus(), 50);
      m.addEventListener('click', async (e) => {
        const b = e.target.closest('[data-add-group]');
        if (!b) return;
        b.disabled = true;
        try {
          await invoke('group_add_member', { groupId: b.dataset.addGroup, memberId: target.id });
          b.classList.add('done');
          b.innerHTML = `${icon('check', 'sm')}Added to ${esc(b.dataset.gname)}`;
          toast(`${b.dataset.app} will install after the next sync`, 'success');
          target.refresh?.();
        } catch (err) {
          b.disabled = false;
          toast(String(err), 'error');
        }
      });
    },
  });
}

// ------------------------------------------------------------------ copy from user or role (create)
let copyPick, copyGroups = [];
/** People and job titles in one search: picking a role copies what most people in it have in common. */
function copyPicker(root) {
  return picker(root, {
    placeholder: 'Search a colleague, or a job title or department…',
    search: async (q) => {
      const [users, roles] = await Promise.allSettled([invoke('search_users', { query: q }), invoke('search_roles', { query: q })]);
      if (users.status === 'rejected' && roles.status === 'rejected') throw users.reason;
      const r = roles.status === 'fulfilled' ? roles.value.map((x) => ({ ...x, role: true })) : [];
      const u = users.status === 'fulfilled' ? users.value : [];
      return [...r.slice(0, 4), ...u.slice(0, 8)];
    },
    option: (it) => (it.role
      ? `<div class="avatar sm role">${icon('briefcase', 'sm')}</div><div class="name"><b>${esc(it.jobTitle)}</b>
         <span>${it.count} ${it.count === 1 ? 'person' : 'people'}${it.departments?.length ? ' · ' + esc(it.departments.join(', ')) : ''}</span></div><span class="chip accent">Role</span>`
      : `${avatar(it.displayName, 'sm')}<div class="name"><b>${esc(it.displayName)}</b><span>${esc(it.userPrincipalName)}</span></div>
         ${it.accountEnabled === false ? '<span class="chip danger">Blocked</span>' : ''}`),
    selected: (it) => (it.role
      ? `<div class="picked"><div class="gi">${icon('briefcase')}</div><div class="name"><b>${esc(it.jobTitle)}</b><span>Role · ${it.count} ${it.count === 1 ? 'person' : 'people'}</span></div>
         <button class="btn sm ghost icon" data-clear title="Choose something else">${icon('x', 'sm')}</button></div>`
      : `<div class="picked">${avatar(it.displayName)}<div class="name"><b>${esc(it.displayName)}</b><span>${esc(it.userPrincipalName)}</span></div>
         <button class="btn sm ghost icon" data-clear title="Choose someone else">${icon('x', 'sm')}</button></div>`),
    onChange: (it) => (it?.role ? onCopyRole(it) : onCopyFrom(it)),
  });
}
function fillField(filled, name, v, label) {
  if (v && fval(name).value.trim() !== v) { fval(name).value = v; filled.push(label); }
}
function copyGroupsHtml(heading) {
  if (!copyGroups.length) return '';
  return `<div class="copy-groups"><b>${heading}</b> <span class="hint">(untick any you don't want)</span>
    <div class="checklist">${copyGroups.map((g, i) => `<label class="check-row compact">
      <span class="switch"><input type="checkbox" data-cg="${i}" ${g.include ? 'checked' : ''} ${g.dynamic || g.synced ? 'disabled' : ''} /><span class="track"></span></span>
      <span class="txt"><b>${esc(g.displayName)}</b><span>${esc(g.kind)}${g.held ? ` · ${esc(g.held)}` : ''}${g.dynamic ? ' · dynamic: they\'ll join automatically if they match the rule' : g.synced ? ' · AD-synced: add them in Active Directory' : !g.manageable ? ' · added through Exchange Online' : ''}</span></span>
    </label>`).join('')}</div></div>`;
}
async function onCopyFrom(u) {
  const el = $('#copy-summary');
  copyGroups = [];
  if (!u) { el.innerHTML = ''; return; }
  el.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading their details…</div>';
  try {
    const d = await invoke('get_user_details', { id: u.id });
    if (copyPick.get()?.id !== u.id) return;
    const x = d.user;
    const filled = [];
    const set = (name, v, label) => fillField(filled, name, v, label);
    set('jobTitle', x.jobTitle, 'job title'); set('department', x.department, 'department'); set('companyName', x.companyName, 'company');
    set('officeLocation', x.officeLocation, 'office'); set('city', x.city, 'city'); set('country', x.country, 'country');
    set('usageLocation', x.usageLocation, 'usage location');
    if (d.manager) set('manager', d.manager.userPrincipalName, 'manager');
    const dom = String(x.userPrincipalName).split('@')[1];
    if (dom && [...fval('domain').options].some((o) => o.value === dom)) fval('domain').value = dom;
    const direct = d.licenses.filter((l) => l.direct).map((l) => l.skuId);
    if (direct.length) { singleSkus.set(direct); filled.push(`${direct.length} licence${direct.length > 1 ? 's' : ''}`); }
    copyGroups = d.groups.map((g) => ({ ...g, include: !g.dynamic && !g.synced }));
    const viaGroup = d.licenses.filter((l) => l.viaGroup && !l.direct).length;
    el.innerHTML = `<div class="copy-box">
      <div class="hint">${filled.length ? `Filled in ${esc(filled.join(', '))}.` : 'Nothing to fill in.'}${viaGroup ? ` ${viaGroup} licence${viaGroup > 1 ? 's come' : ' comes'} from groups and will follow the group memberships.` : ''}</div>
      ${copyGroupsHtml('Groups to copy')}
    </div>`;
    updateSingleSummary();
  } catch (e) {
    el.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  }
}
async function onCopyRole(role) {
  const el = $('#copy-summary');
  copyGroups = [];
  el.innerHTML = `<div class="picker-msg"><span class="spinner sm"></span>Looking at what people in ${esc(role.jobTitle)} have in common…</div>`;
  try {
    const t = await invoke('role_template', { jobTitle: role.jobTitle });
    if (copyPick.get()?.jobTitle !== role.jobTitle) return;
    const n = t.sample;
    if (!n) { el.innerHTML = `<div class="alert warn">${icon('alert', 'sm')}<span>Nobody active has that job title any more.</span></div>`; return; }
    const most = (c) => c * 2 >= n; // held by at least half of them
    const filled = [];
    const f = t.fields;
    fillField(filled, 'jobTitle', t.jobTitle, 'job title');
    for (const [name, label] of [['department', 'department'], ['companyName', 'company'], ['officeLocation', 'office'], ['city', 'city'], ['country', 'country'], ['usageLocation', 'usage location']]) {
      if (f[name] && most(f[name].count)) fillField(filled, name, f[name].value, label);
    }
    if (f.manager && most(f.manager.count)) fillField(filled, 'manager', f.manager.value, `manager (${f.manager.name || f.manager.value})`);
    const lic = t.licences.filter((l) => most(l.count)).map((l) => l.skuId);
    if (lic.length) { singleSkus.set(lic); filled.push(`${lic.length} licence${lic.length > 1 ? 's' : ''}`); }
    copyGroups = t.groups.map((g) => ({ ...g, held: `${g.count} of ${n}`, include: most(g.count) && !g.dynamic && !g.synced }));
    const who = t.people.slice(0, 5).map((p) => p.displayName).join(', ') + (t.people.length > 5 ? ` and ${t.people.length - 5} more` : '');
    el.innerHTML = `<div class="copy-box">
      <div class="hint">Based on ${n === t.total ? `all ${n}` : `the ${n} newest of ${t.total}`} ${n === 1 ? 'person' : 'people'} in this role (${esc(who)}).
        ${filled.length ? `Filled in ${esc(filled.join(', '))}.` : 'They have no details in common to fill in.'} Anything held by at least half of them is ticked.</div>
      ${copyGroupsHtml('Groups people in this role are in')}
    </div>`;
    updateSingleSummary();
  } catch (e) {
    el.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  }
}
const copiedGroups = () => copyGroups.filter((g) => g.include);

// ------------------------------------------------------------------ MFA (single user)
const MFA_ICON = { password: 'key', authenticator: 'phone', phone: 'call', fido2: 'shield', whfb: 'lock', email: 'mail', softwareOath: 'clock', hardwareOath: 'key', tap: 'zap', platform: 'lock', certificate: 'badge', other: 'dot' };
const PREF_LABEL = { push: 'Authenticator notification', oath: 'Authenticator code', sms: 'Text message', voiceMobile: 'Call to mobile', voiceAlternateMobile: 'Call to alternate mobile', voiceOffice: 'Call to office phone', fido2: 'Passkey / security key', none: 'Not set' };
const PHONE_TYPES = { mobile: 'Mobile phone', alternateMobile: 'Alternate mobile', office: 'Office phone' };
const PER_USER = {
  disabled: ['Disabled', 'Not using legacy per-user MFA. MFA comes from Conditional Access or security defaults (recommended).'],
  enabled: ['Enabled', "They'll be asked to register MFA at their next sign-in, then it becomes Enforced."],
  enforced: ['Enforced', 'MFA is required on every sign-in through the legacy per-user setting.'],
};
const STRONG = (m) => !['password', 'email', 'tap'].includes(m.kind);
const mfaCache = new Map();

/** Which "preferred method" values make sense for the methods registered. */
function prefOptions(methods) {
  const out = [];
  if (methods.some((m) => m.kind === 'authenticator')) out.push('push');
  if (methods.some((m) => m.kind === 'softwareOath' || m.kind === 'authenticator')) out.push('oath');
  if (methods.some((m) => m.kind === 'phone' && m.phoneType === 'mobile')) out.push('sms', 'voiceMobile');
  if (methods.some((m) => m.kind === 'phone' && m.phoneType === 'alternateMobile')) out.push('voiceAlternateMobile');
  if (methods.some((m) => m.kind === 'phone' && m.phoneType === 'office')) out.push('voiceOffice');
  return out;
}

async function getMfa(id, fresh = false) {
  if (!fresh && mfaCache.has(id)) return mfaCache.get(id);
  const m = await invoke('get_mfa', { id });
  mfaCache.set(id, m);
  return m;
}

async function loadMfaSection(u, fresh = false) {
  const el = () => (lookup.activeId === u.id ? $('#mfa-section') : null);
  if (!el()) return;
  try {
    const m = await getMfa(u.id, fresh);
    if (el()) el().innerHTML = renderMfa(u, m);
  } catch (e) {
    if (el()) el().innerHTML = `<h4>${icon('key', 'sm')}MFA &amp; sign-in methods</h4><span class="hint">Couldn't load sign-in methods: ${esc(e)}</span>`;
  }
}

function renderMfa(u, m) {
  const strong = m.methods.filter(STRONG);
  const tap = m.methods.find((x) => x.kind === 'tap');
  const p = m.preferences;
  const prompted = p
    ? (p.systemEnabled ? `${esc(PREF_LABEL[p.systemMethod] || p.systemMethod || 'Strongest available')} <span class="hint">(system-preferred)</span>` : esc(PREF_LABEL[p.userMethod] || p.userMethod || 'Not set'))
    : '<span class="hint">Unknown</span>';
  const perUser = m.perUserMfa ? PER_USER[m.perUserMfa]?.[0] || m.perUserMfa : null;
  return `<h4>${icon('key', 'sm')}MFA &amp; sign-in methods <span class="count">${m.methods.length}</span><span class="spacer"></span>
      <button class="btn sm ghost" data-mfa="tap">${icon('zap', 'sm')}Temporary Access Pass</button>
      <button class="btn sm ghost" data-mfa="phone">${icon('call', 'sm')}Add phone</button>
      <button class="btn sm ghost danger-soft" data-mfa="reset">${icon('refresh', 'sm')}Reset MFA</button></h4>
    ${!strong.length && u.userType !== 'Guest' ? `<div class="alert warn" style="margin:0 0 12px">${icon('alert', 'sm')}<span>No MFA method registered, only ${m.methods.length ? esc(m.methods.map((x) => x.name).join(', ').toLowerCase()) : 'nothing'}. Issue a Temporary Access Pass so they can set one up.</span></div>` : ''}
    <div class="method-list">${m.methods.map((x) => `<div class="method-row">
        <div class="mi">${icon(MFA_ICON[x.kind] || 'dot', 'sm')}</div>
        <div class="txt"><b>${esc(x.name)}</b><div>${esc(x.detail || '')}${x.created && fmtDate(x.created) ? `${x.detail ? ' · ' : ''}added ${esc(fmtDate(x.created))}` : ''}</div></div>
        ${x.kind === 'phone' ? `<button class="btn sm ghost icon" title="Change number" data-mfa="phone" data-type="${esc(x.phoneType)}" data-number="${esc(x.detail.split(' · ')[0])}">${icon('edit', 'sm')}</button>` : ''}
        ${x.removable ? `<button class="btn sm ghost icon" title="Remove" data-mfa="remove" data-mid="${esc(x.id)}" data-kind="${esc(x.kind)}" data-name="${esc(x.name)}">${icon('x', 'sm')}</button>` : ''}
      </div>`).join('') || '<span class="hint">No methods registered</span>'}</div>
    <dl class="kv" style="margin-top:14px">
      <div><dt>Prompted with first</dt><dd>${prompted} ${p && prefOptions(m.methods).length ? `<button class="btn sm ghost link" data-mfa="pref">Change</button>` : ''}</dd></div>
      <div><dt>Legacy per-user MFA</dt><dd>${perUser ? esc(perUser) : '<span class="hint">Unknown</span>'} ${perUser ? '<button class="btn sm ghost link" data-mfa="perUser">Change</button>' : ''}</dd></div>
      ${tap ? `<div><dt>Temporary Access Pass</dt><dd>${esc(tap.detail)}</dd></div>` : ''}
    </dl>`;
}

async function mfaAction(act, u, data = {}) {
  try {
    const m = await getMfa(u.id);
    let changed = false;
    if (act === 'tap') changed = await tapModal(u, m);
    else if (act === 'reset') changed = await resetMfaModal(u, m);
    else if (act === 'phone') changed = await phoneModal(u, data.type, data.number);
    else if (act === 'pref') changed = await prefModal(u, m);
    else if (act === 'perUser') changed = await perUserModal(u, m);
    else if (act === 'remove') {
      if (!(await confirmModal({
        title: `Remove ${data.name}?`,
        body: `<b>${esc(u.displayName)}</b> won't be able to use it to sign in or approve MFA. If it was their only MFA method they'll be asked to register again.`,
        confirm: 'Remove', danger: true,
      }))) return;
      await invoke('remove_mfa_method', { id: u.id, methodId: data.mid, kind: data.kind, label: data.name });
      toast(`Removed ${data.name}`, 'success');
      changed = true;
    }
    if (changed) {
      mfaCache.delete(u.id);
      loadMfaSection(u, true);
      if (si.pick?.get()?.id === u.id) loadHealth(si.pick.get());
    }
  } catch (e) {
    toast(String(e), 'error');
  }
}

function lifetimeText(mins) {
  return mins >= 1440 && mins % 1440 === 0 ? `${mins / 1440} day${mins > 1440 ? 's' : ''}` : mins >= 60 && mins % 60 === 0 ? `${mins / 60} hour${mins > 60 ? 's' : ''}` : `${mins} minutes`;
}

/** Shows a freshly issued pass with copy buttons and instructions. */
async function showTap(u, t) {
  const until = new Date(new Date(t.start).getTime() + t.lifetimeMinutes * 60000);
  await openModal({
    title: 'Temporary Access Pass',
    body: `<p>Give this to <b>${esc(u.displayName)}</b> securely. It won't be shown again.</p>
      <div class="tap-code selectable">${esc(t.code)}</div>
      <dl class="cred"><dt>Username</dt><dd class="selectable">${esc(u.userPrincipalName)}</dd><button class="btn sm ghost icon" data-c="${esc(u.userPrincipalName)}">${icon('copy', 'sm')}</button>
        <dt>Valid until</dt><dd>${esc(fmtDate(until))}${t.usableOnce ? ' · one use' : ''}</dd><span></span></dl>
      <div class="alert info">${icon('info', 'sm')}<span>They go to <b>aka.ms/mysecurityinfo</b>, sign in with their username and this pass instead of a password, then add the Authenticator app or a passkey.</span></div>`,
    actions: [
      { label: 'Copy pass', value: () => { copy(t.code); return undefined; } },
      { label: 'Copy with instructions', value: () => { copy(`Username: ${u.userPrincipalName}\nTemporary Access Pass: ${t.code}\nValid until: ${fmtDate(until)}\n\nGo to https://aka.ms/mysecurityinfo, sign in with your username and this pass, then set up the Microsoft Authenticator app or a passkey.`); return undefined; } },
      { label: 'Done', kind: 'primary', value: null },
    ],
    onMount: (m) => m.addEventListener('click', (e) => { const b = e.target.closest('[data-c]'); if (b) copy(b.dataset.c); }),
  });
}

function tapFields(policy, prefix) {
  const min = policy?.minLifetime || 10, max = policy?.maxLifetime || 480, def = policy?.defaultLifetime || 60;
  const choices = [...new Set([60, 240, 480, 1440, 4320, def])].filter((x) => x >= min && x <= max).sort((a, b) => a - b);
  return `<label class="field">Valid for
      <select id="${prefix}-life">${choices.map((c) => `<option value="${c}" ${c === def ? 'selected' : ''}>${lifetimeText(c)}</option>`).join('')}</select></label>
    <label class="switch"><input type="checkbox" id="${prefix}-once" ${policy?.usableOnce ? 'checked disabled' : ''} /><span class="track"></span>One-time use${policy?.usableOnce ? ' <span class="hint">(required by your policy)</span>' : ''}</label>`;
}
function tapPolicyWarning(policy) {
  if (!policy) return `<div class="alert info">${icon('info', 'sm')}<span>Couldn't read your Temporary Access Pass policy. If issuing fails, check it's turned on in Entra → Protection → Authentication methods.</span></div>`;
  if (!policy.enabled) return `<div class="alert warn" style="margin:0">${icon('alert', 'sm')}<span>Temporary Access Pass is turned off in your tenant, so this will fail. Turn it on in Entra → Protection → Authentication methods → Policies.</span></div>`;
  return '';
}

async function tapModal(u, m) {
  const existing = m.methods.find((x) => x.kind === 'tap');
  const res = await openModal({
    title: `Temporary Access Pass for ${u.displayName}`,
    body: `<div class="stack">
      <span class="hint">A time-limited pass they sign in with instead of a password and MFA, so they can register a new phone or passkey. Ideal for a lost or replaced phone, or a new starter.</span>
      ${tapPolicyWarning(m.tapPolicy)}
      ${existing ? `<div class="alert warn" style="margin:0">${icon('alert', 'sm')}<span>They already have a pass (${esc(existing.detail)}). Issuing a new one replaces it.</span></div>` : ''}
      ${tapFields(m.tapPolicy, 'tp')}
    </div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Issue pass', kind: 'primary', value: (el) => ({ life: +$('#tp-life', el).value, once: $('#tp-once', el).checked }) }],
  });
  if (!res) return false;
  const t = await invoke('create_tap', { id: u.id, lifetimeMinutes: res.life, usableOnce: res.once, replace: !!existing });
  await showTap(u, t);
  return true;
}

async function resetMfaModal(u, m) {
  const removable = m.methods.filter((x) => x.removable && x.kind !== 'tap');
  if (!removable.length) {
    toast('There are no MFA methods to remove', 'info');
    return false;
  }
  const tapOk = m.tapPolicy?.enabled !== false;
  const res = await openModal({
    title: `Reset MFA for ${u.displayName}?`,
    body: `<div class="stack">
      <span class="hint">Removes the methods below, so next time they sign in they're asked to set up MFA again. Use this when they've lost or replaced their phone.</span>
      <div class="checklist">${removable.map((x, i) => `<label class="check-row compact">
        <span class="switch"><input type="checkbox" data-rm="${i}" ${x.kind === 'whfb' || x.kind === 'fido2' || x.kind === 'platform' ? '' : 'checked'} /><span class="track"></span></span>
        <span class="txt"><b>${esc(x.name)}</b><span>${esc(x.detail || '')}</span></span></label>`).join('')}</div>
      <label class="switch"><input type="checkbox" id="rm-revoke" checked /><span class="track"></span>Sign them out everywhere</label>
      <label class="switch"><input type="checkbox" id="rm-tap" ${tapOk ? 'checked' : ''} /><span class="track"></span>Issue a Temporary Access Pass so they can register again</label>
      <div id="rm-tap-opts" class="stack ${tapOk ? '' : 'hidden'}" style="margin:0 0 0 46px">${tapFields(m.tapPolicy, 'rmt')}</div>
      <span class="hint">Passkeys and Windows Hello are left alone unless you tick them; they're tied to a device the user may still have.</span>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Reset MFA', kind: 'danger',
      value: (el) => {
        const picked = $$('[data-rm]', el).filter((c) => c.checked).map((c) => removable[+c.dataset.rm]);
        if (!picked.length) { toast('Choose at least one method', 'error'); return undefined; }
        return { picked, revoke: $('#rm-revoke', el).checked, tap: $('#rm-tap', el).checked, life: +($('#rmt-life', el)?.value || 60), once: !!$('#rmt-once', el)?.checked };
      },
    }],
    onMount: (el) => $('#rm-tap', el).addEventListener('change', (e) => $('#rm-tap-opts', el).classList.toggle('hidden', !e.target.checked)),
  });
  if (!res) return false;
  setBusy(true);
  let results;
  try {
    results = await invoke('reset_mfa', { id: u.id, methods: res.picked.map((x) => ({ id: x.id, kind: x.kind, name: x.name })), revoke: res.revoke });
  } finally {
    setBusy(false);
  }
  const failed = results.filter((r) => !r.ok);
  let tap = null, tapErr = '';
  if (res.tap) {
    try {
      tap = await invoke('create_tap', { id: u.id, lifetimeMinutes: res.life, usableOnce: res.once, replace: true });
    } catch (e) { tapErr = String(e); }
  }
  if (failed.length || tapErr) {
    await openModal({
      title: failed.length ? 'MFA reset finished with problems' : 'MFA reset',
      body: `<div class="run-list" style="padding:0">${results.map((r) => `<div class="run-row ${r.ok ? 'ok' : 'err'}"><div class="st">${icon(r.ok ? 'check' : 'x', 'sm')}</div>
        <div class="txt"><b>${esc(r.name)}</b><div>${esc(r.message)}</div></div></div>`).join('')}
        ${tapErr ? `<div class="run-row err"><div class="st">${icon('x', 'sm')}</div><div class="txt"><b>Temporary Access Pass</b><div>${esc(tapErr)}</div></div></div>` : ''}</div>`,
      actions: [{ label: 'Close', kind: 'primary', value: null }],
    });
  } else {
    toast(`Reset MFA for ${u.displayName}`, 'success');
  }
  if (tap) await showTap(u, tap);
  return true;
}

async function phoneModal(u, type = '', number = '') {
  const res = await openModal({
    title: type ? `Change ${PHONE_TYPES[type] || 'phone'}` : `Add a phone for ${u.displayName}`,
    body: `<div class="stack">
      <label class="field">Type<select id="ph-type" ${type ? 'disabled' : ''}>${Object.entries(PHONE_TYPES).map(([k, v]) => `<option value="${k}" ${k === type ? 'selected' : ''}>${v}</option>`).join('')}</select></label>
      <label class="field">Number <span class="opt">with country code</span><input type="text" id="ph-num" value="${esc(number)}" placeholder="+61 412 345 678" spellcheck="false" autocomplete="off" /></label>
      <span class="hint">Used for text message and phone call verification. Office phones can only receive calls.</span>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (el) => ({ type: $('#ph-type', el).value, number: $('#ph-num', el).value }) }],
    onMount: (el) => setTimeout(() => $('#ph-num', el).focus(), 50),
  });
  if (!res) return false;
  await invoke('set_phone_method', { id: u.id, phoneType: res.type, number: res.number });
  toast(`${PHONE_TYPES[res.type]} saved`, 'success');
  return true;
}

async function prefModal(u, m) {
  const opts = prefOptions(m.methods);
  const p = m.preferences || {};
  const res = await openModal({
    title: 'Method they\'re prompted with first',
    body: `<div class="stack">
      ${p.systemEnabled ? `<div class="alert info">${icon('info', 'sm')}<span>System-preferred MFA is on for this user, so Entra prompts with the strongest method they have. This setting only applies if that's turned off.</span></div>` : ''}
      <label class="field">Preferred method<select id="pf-m">${opts.map((o) => `<option value="${o}" ${o === p.userMethod ? 'selected' : ''}>${PREF_LABEL[o]}</option>`).join('')}</select></label>
      <span class="hint">They can still choose another method when signing in.</span>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (el) => $('#pf-m', el).value }],
  });
  if (!res) return false;
  await invoke('set_preferred_method', { id: u.id, method: res });
  toast(`Preferred method set to ${PREF_LABEL[res]}`, 'success');
  return true;
}

async function perUserModal(u, m) {
  const res = await openModal({
    title: 'Legacy per-user MFA',
    body: `<div class="stack">
      <span class="hint">The old per-user MFA setting. Microsoft recommends leaving it <b>Disabled</b> and requiring MFA with Conditional Access instead; having both can cause extra or confusing prompts.</span>
      <div class="checklist">${Object.entries(PER_USER).map(([k, [label, desc]]) => `<label class="check-row compact">
        <span class="radio"><input type="radio" name="pu" value="${k}" ${k === m.perUserMfa ? 'checked' : ''} /></span>
        <span class="txt"><b>${label}</b><span>${esc(desc)}</span></span></label>`).join('')}</div>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (el) => $('[name=pu]:checked', el)?.value || null }],
  });
  if (!res || res === m.perUserMfa) return false;
  await invoke('set_per_user_mfa', { id: u.id, mfaState: res });
  toast(`Per-user MFA set to ${PER_USER[res][0]}`, 'success');
  return true;
}

// ------------------------------------------------------------------ devices (Intune)
const devState = { seq: 0, activeId: null, detail: null, loaded: false, timer: null };
const osOf = (d) => {
  const o = String(d.operatingSystem || '').toLowerCase();
  return o.includes('windows') ? 'windows' : o.includes('mac') ? 'macos' : /ios|ipad/.test(o) ? 'ios' : o.includes('android') ? 'android' : o.includes('linux') ? 'linux' : 'other';
};
const isMobile = (d) => ['ios', 'android'].includes(osOf(d));
const COMPLIANCE = {
  compliant: ['success', 'Compliant'], noncompliant: ['danger', 'Not compliant'], inGracePeriod: ['warn', 'In grace period'],
  conflict: ['warn', 'Conflict'], error: ['danger', 'Error'], configManager: ['info', 'Config Manager'], unknown: ['', 'Unknown'],
};
const POLICY_STATE = {
  compliant: ['success', 'Compliant'], nonCompliant: ['danger', 'Not compliant'], noncompliant: ['danger', 'Not compliant'], error: ['danger', 'Error'],
  conflict: ['warn', 'Conflict'], notApplicable: ['', 'Not applicable'], notAssigned: ['', 'Not assigned'], remediated: ['success', 'Remediated'], unknown: ['', 'Pending'],
};
const compChip = (st) => { const [c, l] = COMPLIANCE[st] || ['', st || 'Unknown']; return `<span class="chip ${c}"><span class="d"></span>${esc(l)}</span>`; };
const daysSince = (s) => (s && !isNaN(new Date(s)) ? Math.floor((Date.now() - new Date(s)) / 86400000) : null);
function fmtBytes(n) {
  if (!n) return '';
  const u = ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  return `${n.toFixed(i >= 3 ? 0 : 1)} ${u[i]}`;
}
const OWNER = { company: 'Company-owned', personal: 'Personal' };
const devIcon = (d) => (isMobile(d) ? 'phone' : 'laptop');

/**
 * Remote actions. os: platforms it applies to (omitted = all). menu: shown under "More".
 * danger: needs a strong confirmation.
 */
const DEV_ACTIONS = [
  { id: 'sync', label: 'Sync', icon: 'refresh' },
  { id: 'reboot', label: 'Restart', icon: 'power', os: ['windows', 'macos', 'ios'], confirm: 'The device restarts straight away with no warning, so any unsaved work is lost.' },
  { id: 'lock', label: 'Remote lock', icon: 'lock', os: ['ios', 'android'], confirm: 'Locks the screen. The user unlocks it with their passcode.' },
  { id: 'defenderQuick', label: 'Quick scan', icon: 'shield', os: ['windows'] },
  { id: 'primaryUser', label: 'Change primary user', icon: 'user' },
  { id: 'retire', label: 'Retire', icon: 'userMinus', kind: 'danger-soft' },
  { id: 'wipe', label: 'Wipe', icon: 'eraser', kind: 'danger-soft' },
  { id: 'defenderFull', label: 'Full antivirus scan', icon: 'shield', os: ['windows'], menu: true },
  { id: 'defenderSignatures', label: 'Update antivirus', icon: 'download', os: ['windows'], menu: true },
  { id: 'rotateLaps', label: 'Rotate local admin password', icon: 'key', os: ['windows'], menu: true, confirm: 'Sets a new local administrator password next time the device checks in. The current one stops working.' },
  { id: 'rotateBitlocker', label: 'Rotate BitLocker keys', icon: 'key', os: ['windows'], menu: true, confirm: 'Creates new BitLocker recovery keys next time the device checks in. Old keys stop working.' },
  { id: 'freshStart', label: 'Fresh Start', icon: 'refresh', os: ['windows'], menu: true },
  { id: 'remediation', label: 'Run a remediation', icon: 'zap', os: ['windows'], menu: true },
  { id: 'delete', label: 'Delete from Intune', icon: 'trash', menu: true, danger: true },
];
const devActionsFor = (d) => DEV_ACTIONS.filter((a) => !a.os || a.os.includes(osOf(d)));

function devEmpty() {
  $('#dev-detail').innerHTML = emptyState('laptop', 'No device selected', 'Pick a device to see its compliance, recovery keys and remote actions.');
}

async function runDeviceSearch(q) {
  const my = ++devState.seq;
  devState.loaded = true;
  $('#dev-spin').classList.remove('hidden');
  if (!q) $('#dev-results').innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    const list = await invoke('search_devices', { query: q });
    if (my !== devState.seq) return;
    renderDeviceList(list, q);
    if (q && list.length === 1) selectDevice(list[0].id);
  } catch (e) {
    if (my === devState.seq) $('#dev-results').innerHTML = emptyState('alert', 'Search failed', String(e));
  } finally {
    if (my === devState.seq) $('#dev-spin').classList.add('hidden');
  }
}

function renderDeviceList(list, q) {
  const el = $('#dev-results');
  if (!list.length) {
    el.innerHTML = q
      ? emptyState('search', 'No devices found', 'Try the start of the device name, the full serial number, or the user\'s name or email.')
      : emptyState('check', 'No non-compliant devices', 'Every managed device is compliant. Search to find a specific one.');
    return;
  }
  el.innerHTML = `${q ? '' : `<div class="list-caption">${icon('alert', 'sm')}Non-compliant devices <span class="count">${list.length}</span></div>`}
    ${list.map((d) => {
      const stale = daysSince(d.lastSyncDateTime);
      return `<div class="result-item ${d.id === devState.activeId ? 'active' : ''}" data-dev="${esc(d.id)}">
        <div class="dev-ico ${osOf(d)}">${icon(devIcon(d), 'sm')}</div>
        <div class="meta"><b>${esc(d.deviceName)}</b><span>${esc(d.userDisplayName || d.userPrincipalName || 'No primary user')} · ${esc(d.operatingSystem)}</span></div>
        <div class="tags">${d.complianceState !== 'compliant' ? compChip(d.complianceState) : ''}${stale !== null && stale > 30 ? `<span class="chip warn">${stale}d ago</span>` : ''}</div>
      </div>`;
    }).join('')}`;
}

async function selectDevice(id, { keepScroll = false } = {}) {
  devState.activeId = id;
  $$('#dev-results .result-item').forEach((r) => r.classList.toggle('active', r.dataset.dev === id));
  const el = $('#dev-detail');
  const scroll = el.scrollTop;
  if (!keepScroll) el.innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    const d = await invoke('get_device', { id });
    if (devState.activeId !== id) return;
    devState.detail = d;
    renderDevice(d);
    if (keepScroll) el.scrollTop = scroll;
    loadDeviceGroups(d.device);
    loadDeviceApps(d.device);
  } catch (e) {
    if (devState.activeId === id) el.innerHTML = emptyState('alert', "Couldn't load device", String(e));
  }
}

function policyList(items, note, { onlyProblems = false } = {}) {
  if (!items) return `<span class="hint">Not available${note ? ': ' + esc(note) : ''}</span>`;
  if (!items.length) return '<span class="hint">No policies assigned</span>';
  const bad = items.filter((p) => !['compliant', 'notApplicable', 'notAssigned', 'remediated', 'unknown'].includes(p.state));
  const shown = onlyProblems ? bad : [...bad, ...items.filter((p) => !bad.includes(p))];
  const okCount = items.length - bad.length;
  return `${shown.length ? `<div class="policy-list">${shown.map((p) => {
      const [c, l] = POLICY_STATE[p.state] || ['', p.state];
      return `<div class="policy-row"><span class="chip ${c}">${esc(l)}</span><div style="min-width:0"><b>${esc(p.name || 'Unnamed policy')}</b>
        ${p.settings.length ? `<ul class="setting-list">${p.settings.map((s) => `<li><b>${esc(friendlySetting(s.setting))}</b>${s.error ? ` · ${esc(s.error)}` : ''}${s.current != null && s.current !== '' ? ` <span class="hint">(currently ${esc(s.current)})</span>` : ''}</li>`).join('')}</ul>` : ''}
      </div></div>`;
    }).join('')}</div>` : ''}
    ${onlyProblems && okCount ? `<div class="hint" style="margin-top:${shown.length ? 8 : 0}px">${okCount} ${okCount === 1 ? 'policy' : 'policies'} applied without problems.</div>` : ''}`;
}
/** The checks on the device page: result chip per check, then why it isn't compliant. */
function deviceChecks(c) {
  if (!c) return '';
  if (c.note) return `<div class="hint" style="margin-bottom:8px">${esc(c.note)}</div>`;
  const chip = (r) => {
    if (r === 'Compliant') return ['success', 'Compliant'];
    if (r.startsWith('Not compliant')) return ['danger', 'Not compliant'];
    if (r.startsWith('Unknown') || r === 'Not evaluated yet') return ['warn', r.startsWith('Unknown') ? 'Unknown' : r];
    return ['', r];
  };
  return `<div class="check-list">${c.checks.map((k) => {
      const [cls, label] = chip(k.result);
      const why = k.result.startsWith('Not compliant: ') ? k.result.slice(15) : k.result.startsWith('Unknown: ') ? k.result.slice(9) : '';
      return `<div class="check-item"><span>${esc(k.label)}</span><span class="chip ${cls}">${esc(label)}</span>${why ? `<div class="hint">${esc(why)}</div>` : ''}</div>`;
    }).join('')}</div>
    ${c.issues?.length ? `<div class="alert warn" style="margin:8px 0 10px">${icon('alert', 'sm')}<span><b>Why it isn't compliant:</b> ${c.issues.map(esc).join(' · ')}</span></div>` : ''}`;
}
/** "Windows10CompliancePolicy.BitLockerEnabled" -> "Bit locker enabled"; acronyms are kept. */
function friendlySetting(s) {
  const words = String(s || '').split('.').pop()
    .replace(/BitLocker/g, 'Bitlocker').replace(/([a-z0-9])([A-Z])/g, '$1 $2').replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2').split(' ').filter(Boolean);
  return words.map((w, i) => (/^[A-Z0-9]{2,}$/.test(w) ? w : i === 0 ? w[0].toUpperCase() + w.slice(1) : w.toLowerCase())).join(' ').replace(/^Bitlocker|\bbitlocker/g, 'BitLocker').replace(/^Os\b|\bos\b/g, 'OS');
}
const ENROLMENT = {
  windowsAzureADJoin: 'Entra join', windowsAutoEnrollment: 'Windows automatic enrolment', windowsCoManagement: 'Co-management', windowsBulkAzureDomainJoin: 'Provisioning package',
  windowsAzureADJoinUsingDeviceAuth: 'Entra join (device auth)', windowsBulkUserless: 'Bulk, no user', userEnrollment: 'User enrolment', deviceEnrollmentManager: 'Device enrolment manager',
  appleBulkWithUser: 'Apple automated (with user)', appleBulkWithoutUser: 'Apple automated (no user)', appleUserEnrollment: 'Apple User Enrolment',
  appleUserEnrollmentWithServiceAccount: 'Apple User Enrolment', azureAdJoinUsingAzureVmExtension: 'Entra join (Azure VM)',
  androidEnterpriseDedicatedDevice: 'Android dedicated', androidEnterpriseFullyManaged: 'Android fully managed', androidEnterpriseCorporateWorkProfile: 'Android corporate work profile',
};
const AGENT = {
  mdm: 'Intune', eas: 'Exchange ActiveSync', easMdm: 'Intune + Exchange ActiveSync', configurationManagerClient: 'Configuration Manager',
  configurationManagerClientMdm: 'Co-managed (Configuration Manager + Intune)', configurationManagerClientMdmEas: 'Co-managed + Exchange ActiveSync',
  intuneClient: 'Intune PC agent', googleCloudDevicePolicyController: 'Google Cloud DPC', jamf: 'Jamf', microsoft365ManagedMdm: 'Microsoft 365 MDM',
};
const VOLUME = { operatingSystemVolume: 'Operating system drive', fixedDataVolume: 'Fixed data drive', removableDataVolume: 'Removable drive', 1: 'Operating system drive', 2: 'Fixed data drive', 3: 'Removable drive' };

function renderDevice(x) {
  const d = x.device;
  // Intune also lists compliance policies for other platforms as "not applicable": leave those out.
  const applied = x.compliance?.filter((p) => !['notApplicable', 'notAssigned'].includes(p.state));
  const os = osOf(d);
  const stale = daysSince(d.lastSyncDateTime);
  const acts = devActionsFor(d);
  const intune = `https://intune.microsoft.com/#view/Microsoft_Intune_Devices/DeviceSettingsMenuBlade/~/overview/mdmDeviceId/${encodeURIComponent(d.id)}`;
  const chips = [
    compChip(d.complianceState),
    `<span class="chip">${esc(OWNER[d.managedDeviceOwnerType] || 'Unknown owner')}</span>`,
    `<span class="chip">${esc(d.operatingSystem)} ${esc(d.osVersion || '')}</span>`,
    d.isEncrypted === true ? `<span class="chip success">${icon('lock', 'sm')}Encrypted</span>` : d.isEncrypted === false ? '<span class="chip warn">Not encrypted</span>' : '',
    d.jailBroken === 'True' ? '<span class="chip danger">Jailbroken / rooted</span>' : '',
    d.autopilotEnrolled ? '<span class="chip info">Autopilot</span>' : '',
  ].join('');
  const storage = d.totalStorageSpaceInBytes ? `${fmtBytes(d.freeStorageSpaceInBytes)} free of ${fmtBytes(d.totalStorageSpaceInBytes)}` : '';
  const lowDisk = d.totalStorageSpaceInBytes && d.freeStorageSpaceInBytes / d.totalStorageSpaceInBytes < 0.1;

  $('#dev-detail').innerHTML = `
  <div class="detail-top">
    <div class="detail-head">
      <div class="dev-ico lg ${os}">${icon(devIcon(d))}</div>
      <div class="meta"><h2 class="selectable">${esc(d.deviceName)}</h2>
        <div class="sub selectable">${esc([d.manufacturer, d.model].filter(Boolean).join(' '))}${d.serialNumber ? ' · ' + esc(d.serialNumber) : ''}</div>
        <div class="chips">${chips}</div></div>
      <div class="actions">
        ${d.serialNumber ? `<button class="btn sm" data-copy="${esc(d.serialNumber)}" title="Copy serial number">${icon('copy', 'sm')}Serial</button>` : ''}
        <button class="btn sm" data-open="${esc(intune)}" title="Open in the Intune admin center">${icon('external', 'sm')}Intune</button>
      </div>
    </div>
    <div class="detail-actions">
      ${acts.filter((a) => !a.menu && !a.kind).map((a) => `<button class="btn sm" data-dact="${a.id}">${icon(a.icon, 'sm')}${esc(a.label)}</button>`).join('')}
      <div class="dropdown"><button class="btn sm" data-more title="More actions">${icon('more', 'sm')}More</button>
        <div class="menu hidden">${acts.filter((a) => a.menu).map((a) => `<button data-dact="${a.id}" class="${a.danger ? 'danger' : ''}">${icon(a.icon, 'sm')}${esc(a.label)}</button>`).join('')}</div></div>
      <span class="spacer"></span>
      ${acts.filter((a) => a.kind).map((a) => `<button class="btn sm ${a.kind}" data-dact="${a.id}">${icon(a.icon, 'sm')}${esc(a.label)}</button>`).join('')}
    </div>
  </div>
  <div class="detail-body">
    ${stale !== null && stale >= 7 ? `<div class="alert warn" style="margin:14px 0 0">${icon('clock', 'sm')}<span>Last checked in ${stale} days ago. Remote actions wait until it next comes online.</span></div>` : ''}
    ${d.complianceState === 'inGracePeriod' && d.complianceGracePeriodExpirationDateTime ? `<div class="alert warn" style="margin:14px 0 0">${icon('alert', 'sm')}<span>Becomes non-compliant on ${esc(fmtDate(d.complianceGracePeriodExpirationDateTime))} unless the issues below are fixed.</span></div>` : ''}
    <div class="section"><h4>Overview</h4>${kvGrid([
      ['Primary user', d.userId ? `<div class="person" data-user="${esc(d.userId)}">${avatar(d.userDisplayName, 'sm')}<div><b>${esc(d.userDisplayName)}</b><span>${esc(d.userPrincipalName)}</span></div></div>` : '<span class="hint">None</span>', true],
      ['Last check-in', when(d.lastSyncDateTime), true], ['Enrolled', when(d.enrolledDateTime), true],
      ['Ownership', OWNER[d.managedDeviceOwnerType] || d.managedDeviceOwnerType], ['Enrolment type', d.deviceEnrollmentType && d.deviceEnrollmentType !== 'unknown' ? ENROLMENT[d.deviceEnrollmentType] || friendlySetting(d.deviceEnrollmentType) : ''],
      ['Managed by', AGENT[d.managementAgent] || friendlySetting(d.managementAgent)], ['Entra registration', friendlySetting(d.deviceRegistrationState)],
      ['Storage', storage ? `${esc(storage)}${lowDisk ? ' <span class="chip warn">Low</span>' : ''}` : '', true],
      ['Supervised', os === 'ios' ? (d.isSupervised ? 'Yes' : 'No') : ''], ['Security patch level', d.androidSecurityPatchLevel],
      ['Phone number', d.phoneNumber], ['IMEI', d.imei], ['Wi-Fi MAC', d.wiFiMacAddress],
      ['Email access', d.exchangeAccessState && d.exchangeAccessState !== 'none' ? friendlySetting(d.exchangeAccessState) : ''],
      ['Intune device ID', `<span class="mono">${esc(d.id)}</span>`, true],
      ['Entra device ID', d.azureADDeviceId && !/^0{8}-/.test(d.azureADDeviceId) ? `<span class="mono">${esc(d.azureADDeviceId)}</span>` : '', true],
    ])}</div>
    <div class="section"><h4>${icon('shield', 'sm')}Compliance <span class="count">${applied?.length ?? 0}</span></h4>${deviceChecks(x.checks)}${policyList(applied, x.complianceNote)}</div>
    <div class="section"><h4>Configuration profiles <span class="count">${x.configuration?.length ?? 0}</span></h4>${policyList(x.configuration, x.configurationNote, { onlyProblems: true })}</div>
    ${os === 'windows' ? `
    <div class="section"><h4>${icon('lock', 'sm')}BitLocker recovery keys <span class="count">${x.bitlocker?.length ?? 0}</span></h4>
      ${x.bitlocker ? (x.bitlocker.length ? `<div class="method-list">${x.bitlocker.map((k) => `<div class="method-row" data-key-row="${esc(k.id)}">
          <div class="mi">${icon('key', 'sm')}</div>
          <div class="txt"><b>${esc(VOLUME[k.volumeType] || friendlySetting(k.volumeType) || 'Drive')}</b><div>Key ID <span class="mono">${esc(k.id)}</span>${fmtDate(k.created) ? ` · backed up ${esc(fmtDate(k.created))}` : ''}</div>
            <div class="secret hidden"></div></div>
          <button class="btn sm" data-bitlocker="${esc(k.id)}">${icon('eye', 'sm')}Show key</button></div>`).join('')}</div>
          <div class="hint" style="margin-top:8px">Viewing a key is recorded in the activity log.</div>`
        : '<span class="hint">No recovery keys have been backed up to Entra for this device.</span>')
      : `<span class="hint">Not available: ${esc(x.bitlockerNote || '')}</span>`}</div>
    <div class="section"><h4>${icon('key', 'sm')}Local admin password (LAPS)</h4>
      ${x.laps.available ? `<div class="method-row"><div class="mi">${icon('key', 'sm')}</div>
          <div class="txt"><b>Password backed up${fmtDate(x.laps.lastBackup) ? ' ' + esc(fmtDate(x.laps.lastBackup)) : ''}</b><div>${fmtDate(x.laps.nextRotation) ? `Next rotation ${esc(fmtDate(x.laps.nextRotation))}` : 'Rotates on your LAPS policy schedule'}</div>
            <div class="secret hidden" id="laps-secret"></div></div>
          <button class="btn sm" data-laps>${icon('eye', 'sm')}Show password</button></div>
          <div class="hint" style="margin-top:8px">Viewing the password is recorded in the activity log.</div>`
        : `<span class="hint">No LAPS password is backed up for this device${x.laps.note ? ': ' + esc(x.laps.note) : '. Windows LAPS may not be configured for it.'}</span>`}</div>` : ''}
    <div class="section" id="dev-groups"><h4>${icon('users', 'sm')}Groups</h4><div class="picker-msg"><span class="spinner sm"></span>Loading groups…</div></div>
    <div class="section" id="dev-apps"><h4>${icon('sparkle', 'sm')}Apps</h4><div class="picker-msg"><span class="spinner sm"></span>Loading app status…</div></div>
  </div>`;
}

async function loadDeviceGroups(d) {
  const el = () => (devState.activeId === d.id ? $('#dev-groups') : null);
  try {
    const r = await invoke('device_groups', { aadDeviceId: d.azureADDeviceId || '' });
    if (!el()) return;
    devState.objectId = r.objectId;
    el().innerHTML = `<h4>${icon('users', 'sm')}Groups <span class="count">${r.groups.length}</span><span class="spacer"></span>
      <button class="btn sm ghost" data-gadd>${icon('plus', 'sm')}Add to group</button></h4>${groupRows(r.groups, r.objectId)}`;
  } catch (e) {
    devState.objectId = null;
    if (el()) el().innerHTML = `<h4>${icon('users', 'sm')}Groups</h4><span class="hint">${esc(e)}</span>`;
  }
}

const appStateChip = (s) => {
  const t = String(s || '').toLowerCase();
  const c = /fail|error/.test(t) ? 'danger' : /pend|progress|wait|download/.test(t) ? 'info' : /not installed|uninstalled|not applicable/.test(t) ? '' : /install/.test(t) ? 'success' : '';
  return `<span class="chip ${c}">${esc(s || 'Unknown')}</span>`;
};
async function loadDeviceApps(d) {
  const el = () => (devState.activeId === d.id ? $('#dev-apps') : null);
  let r;
  try { r = await invoke('device_apps', { deviceId: d.id, userId: d.userId || null }); } catch (e) {
    if (el()) el().innerHTML = `<h4>${icon('sparkle', 'sm')}Apps</h4><span class="hint">${esc(e)}</span>`;
    return;
  }
  if (!el()) return;
  const managed = r.managed || [];
  const failed = managed.filter((a) => /fail|error/i.test(a.state));
  const order = (a) => (/fail|error/i.test(a.state) ? 0 : /pend|progress/i.test(a.state) ? 1 : 2);
  el().innerHTML = `<h4>${icon('sparkle', 'sm')}Intune apps <span class="count">${managed.length}</span>
      ${failed.length ? `<span class="chip danger">${failed.length} failed</span>` : ''}<span class="spacer"></span>
      <button class="btn sm ghost" data-dapp="install">${icon('download', 'sm')}Install an app</button></h4>
    ${r.managed === null ? `<span class="hint">Install status isn't available: ${esc(r.managedNote || '')}</span>`
      : managed.length ? `<div class="table-wrap app-table"><table><thead><tr><th>App</th><th>Assignment</th><th>Status</th><th>Details</th></tr></thead><tbody>
        ${[...managed].sort((a, b) => order(a) - order(b) || a.name.localeCompare(b.name)).map((a) => `<tr>
          <td><b>${esc(a.name)}</b>${a.version ? `<div class="sub">${esc(a.version)}</div>` : ''}</td>
          <td>${esc(a.intent || '—')}</td><td>${appStateChip(a.state)}</td>
          <td class="msg">${esc(a.detail)}${a.error && a.error !== '0' && a.error !== '0x0' ? `<div class="sub mono">Error ${esc(a.error)}</div>` : ''}${fmtDate(a.updated) ? `<div class="sub">${esc(ago(a.updated))}</div>` : ''}</td></tr>`).join('')}
        </tbody></table></div>
        ${failed.length ? `<div class="hint" style="margin-top:8px">Failed installs retry on their own. <b>Sync</b> the device to make it check in now; if an app keeps failing, search the error code in the Intune admin center.</div>` : ''}`
      : '<span class="hint">No Intune apps are targeted at this device or its user.</span>'}
    <details class="installed"><summary>Installed software <span class="count">${r.installed ? r.installed.length : 0}</span></summary>
      ${r.installed === null ? `<span class="hint">${esc(r.installedNote || 'Not available')}</span>`
        : r.installed.length ? `<input type="text" class="mini-filter" placeholder="Filter software…" data-sw-filter style="margin:10px 0" />
          <div class="sw-list">${r.installed.map((a) => `<div class="sw-row" data-sw="${esc((a.name + ' ' + a.publisher).toLowerCase())}"><span>${esc(a.name)}</span><span class="hint">${esc(a.version)}</span></div>`).join('')}</div>`
        : '<span class="hint">The device hasn\'t reported any software yet. Windows and macOS report it every 24 hours.</span>'}
    </details>`;
}

async function deviceAction(act) {
  const x = devState.detail;
  if (!x) return;
  const d = x.device;
  const a = DEV_ACTIONS.find((y) => y.id === act);
  const name = `<b>${esc(d.deviceName)}</b>`;
  let options = null;
  try {
    if (act === 'primaryUser') return primaryUserModal(d);
    if (act === 'remediation') return remediationModal(d);
    if (act === 'wipe') {
      options = await wipeModal(d);
      if (!options) return;
    } else if (act === 'freshStart') {
      const res = await openModal({
        title: `Fresh Start ${d.deviceName}?`,
        body: `<div class="stack"><span class="hint">Reinstalls Windows and removes apps the manufacturer added. The device stays enrolled in Intune.</span>
          <label class="switch"><input type="checkbox" id="fs-keep" checked /><span class="track"></span>Keep the user's files</label></div>`,
        actions: [{ label: 'Cancel', value: null }, { label: 'Fresh Start', kind: 'danger', value: (m) => ({ keepUserData: $('#fs-keep', m).checked }) }],
      });
      if (!res) return;
      options = res;
    } else if (act === 'retire') {
      if (!(await confirmModal({
        title: `Retire ${d.deviceName}?`,
        body: `Removes company email, apps, data and settings from ${name} and stops managing it. ${d.managedDeviceOwnerType === 'personal' ? 'Their personal photos, apps and files stay.' : 'This is a company-owned device; consider <b>Wipe</b> if it is being returned.'}`,
        confirm: 'Retire', danger: true,
      }))) return;
    } else if (act === 'delete') {
      if (!(await confirmModal({
        title: `Delete ${d.deviceName} from Intune?`,
        body: `Removes the device record only; nothing happens on the device. If it's still enrolled it will reappear when it checks in. Use this to tidy up devices that are gone.`,
        confirm: 'Delete record', danger: true,
      }))) return;
    } else if (a?.confirm) {
      if (!(await confirmModal({ title: `${a.label}: ${d.deviceName}?`, body: esc(a.confirm), confirm: a.label, danger: act === 'reboot' }))) return;
    }
    const msg = await invoke('device_action', { id: d.id, action: act, options });
    toast(msg, 'success');
    if (act === 'delete') {
      devState.activeId = null;
      devState.detail = null;
      devEmpty();
      $(`#dev-results [data-dev="${CSS.escape(d.id)}"]`)?.remove();
    }
  } catch (e) {
    toast(String(e), 'error');
  }
}

async function wipeModal(d) {
  const win = osOf(d) === 'windows';
  return openModal({
    title: `Wipe ${d.deviceName}?`,
    body: `<div class="stack">
      <div class="alert error" style="margin:0">${icon('alert', 'sm')}<div>Resets the device to factory settings${d.managedDeviceOwnerType === 'personal' ? '. <b>This is a personal device</b>; Retire removes only company data and is usually the right choice' : ''}. This can't be undone once the device receives it.</div></div>
      <label class="switch"><input type="checkbox" id="wp-enrol" /><span class="track"></span>Keep enrolment state and user account${win ? '' : ' (Windows only)'}</label>
      ${win ? '<label class="switch"><input type="checkbox" id="wp-user" /><span class="track"></span>Keep the user\'s files (Windows only)</label>' : ''}
      <label class="field">Type the device name to confirm<input type="text" id="wp-name" placeholder="${esc(d.deviceName)}" spellcheck="false" autocomplete="off" /></label>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Wipe device', kind: 'danger',
      value: (m) => {
        if ($('#wp-name', m).value.trim().toLowerCase() !== String(d.deviceName).toLowerCase()) { toast('The device name doesn\'t match', 'error'); return undefined; }
        return { keepEnrollmentData: $('#wp-enrol', m).checked, keepUserData: !!$('#wp-user', m)?.checked };
      },
    }],
    onMount: (m) => setTimeout(() => $('#wp-name', m).focus(), 50),
  });
}

async function primaryUserModal(d) {
  let pick;
  const res = await openModal({
    title: `Primary user of ${d.deviceName}`,
    body: `<div class="stack"><span class="hint">Currently ${d.userDisplayName ? `<b>${esc(d.userDisplayName)}</b> (${esc(d.userPrincipalName)})` : 'nobody'}. The primary user sees the device in Company Portal and is shown as its owner in Intune.</span>
      <div id="pu-pick"></div></div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Change primary user', kind: 'primary', value: () => pick.get() || (toast('Choose a user', 'error'), undefined) }],
    onMount: (m) => { pick = userPicker($('#pu-pick', m)); setTimeout(() => $('#pu-pick input', m)?.focus(), 50); },
  });
  if (!res) return;
  try {
    await invoke('set_primary_user', { id: d.id, userId: res.id });
    toast(`Primary user set to ${res.displayName}`, 'success');
    selectDevice(d.id, { keepScroll: true });
  } catch (e) {
    toast(String(e), 'error');
  }
}

function showSecret(el, rows) {
  el.innerHTML = rows.map(([label, value]) => `<div class="secret-row"><span class="hint">${esc(label)}</span><span class="mono selectable">${esc(value)}</span>
    <button class="btn sm ghost icon" data-copy="${esc(value)}" title="Copy">${icon('copy', 'sm')}</button></div>`).join('');
  el.classList.remove('hidden');
}

async function revealBitlocker(btn) {
  const d = devState.detail.device;
  btn.disabled = true;
  try {
    const key = await invoke('get_bitlocker_key', { deviceId: d.id, keyId: btn.dataset.bitlocker });
    showSecret(btn.closest('.method-row').querySelector('.secret'), [['Recovery key', key]]);
    btn.remove();
  } catch (e) {
    btn.disabled = false;
    toast(String(e), 'error');
  }
}

async function revealLaps(btn) {
  const d = devState.detail.device;
  btn.disabled = true;
  try {
    const c = await invoke('get_laps_password', { deviceId: d.id, aadDeviceId: d.azureADDeviceId });
    showSecret($('#laps-secret'), [['Account', c.account], ['Password', c.password]]);
    btn.remove();
  } catch (e) {
    btn.disabled = false;
    toast(String(e), 'error');
  }
}

/** Opens the Devices page on a specific device (from the user lookup). */
function openDevice(id) {
  showView('devices');
  selectDevice(id);
}

async function loadUserDevices(u) {
  const el = () => (lookup.activeId === u.id ? $('#devices-section') : null);
  if (!el()) return;
  try {
    const list = await invoke('user_devices', { id: u.id });
    if (!el()) return;
    el().innerHTML = `<h4>${icon('laptop', 'sm')}Devices <span class="count">${list.length}</span></h4>
      ${list.length ? `<div class="method-list">${list.map((d) => {
        const stale = daysSince(d.lastSyncDateTime);
        return `<div class="method-row clickable" data-device="${esc(d.id)}">
          <div class="dev-ico ${osOf(d)}">${icon(devIcon(d), 'sm')}</div>
          <div class="txt"><b>${esc(d.deviceName)}</b><div>${esc([d.manufacturer, d.model].filter(Boolean).join(' '))} · ${esc(d.operatingSystem)} ${esc(d.osVersion || '')} · ${esc(OWNER[d.managedDeviceOwnerType] || '')}${stale !== null ? ` · checked in ${esc(ago(d.lastSyncDateTime))}` : ''}</div></div>
          ${compChip(d.complianceState)}</div>`;
      }).join('')}</div>` : '<span class="hint">No Intune-managed devices</span>'}`;
  } catch (e) {
    if (el()) el().innerHTML = `<h4>${icon('laptop', 'sm')}Devices</h4><span class="hint">Couldn't load devices: ${esc(e)}</span>`;
  }
}

function initDevices() {
  devEmpty();
  const q = $('#dev-q');
  q.addEventListener('input', () => {
    clearTimeout(devState.timer);
    const v = q.value.trim();
    if (v.length === 1) return;
    devState.timer = setTimeout(() => runDeviceSearch(v), 400);
  });
  q.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') { clearTimeout(devState.timer); runDeviceSearch(q.value.trim()); }
  });
  $('#dev-results').addEventListener('click', (e) => {
    const r = e.target.closest('[data-dev]');
    if (r) selectDevice(r.dataset.dev);
  });
  const detail = $('#dev-detail');
  detail.addEventListener('click', (e) => {
    const more = e.target.closest('[data-more]');
    if (more) { e.stopPropagation(); more.nextElementSibling.classList.toggle('hidden'); return; }
    const t = e.target.closest('[data-dact],[data-copy],[data-open],[data-user],[data-bitlocker],[data-laps]');
    $$('.dropdown .menu', detail).forEach((m) => m.classList.add('hidden'));
    if (!t) return;
    if (t.dataset.dact) deviceAction(t.dataset.dact);
    else if (t.dataset.copy) copy(t.dataset.copy);
    else if (t.dataset.open) invoke('open_url', { url: t.dataset.open }).catch((err) => toast(String(err), 'error'));
    else if (t.dataset.user) { showView('lookup'); selectUser(t.dataset.user); }
    else if (t.dataset.bitlocker) revealBitlocker(t);
    else if (t.hasAttribute('data-laps')) revealLaps(t);
  });
  document.addEventListener('click', () => $$('#dev-detail .dropdown .menu').forEach((m) => m.classList.add('hidden')));
  detail.addEventListener('click', (e) => {
    const d = devState.detail?.device;
    if (!d) return;
    const refresh = () => loadDeviceGroups(d);
    const rm = e.target.closest('[data-gremove]');
    if (rm) return removeFromGroup(rm.dataset.gremove, rm.dataset.gname, rm.dataset.member, d.deviceName, refresh);
    if (e.target.closest('[data-gadd]')) {
      if (!devState.objectId) return toast('This device isn\'t in Entra ID, so it can\'t be added to groups', 'error');
      return addToGroupModal(devState.objectId, d.deviceName, refresh);
    }
    const g = e.target.closest('[data-group]');
    if (g) return groupModal(g.dataset.group, refresh);
    if (e.target.closest('[data-dapp=install]')) {
      if (!devState.objectId) return toast('This device isn\'t in Entra ID, so apps can\'t be assigned to it', 'error');
      return intuneInstallModal({ kind: 'device', id: devState.objectId, name: d.deviceName, refresh });
    }
  });
  detail.addEventListener('input', (e) => {
    if (!e.target.matches('[data-sw-filter]')) return;
    const f = e.target.value.trim().toLowerCase();
    $$('.sw-row', detail).forEach((r) => r.classList.toggle('hidden', f && !r.dataset.sw.includes(f)));
  });
  initAutopilot();
}

// ------------------------------------------------------------------ Autopilot
const apState = { rows: [], loaded: false };
const AP_STATE = { enrolled: ['success', 'Enrolled'], notContacted: ['', 'Not contacted'], failed: ['danger', 'Failed'], blocked: ['danger', 'Blocked'], pendingReset: ['info', 'Pending reset'], unknown: ['', 'Unknown'] };

async function loadAutopilot() {
  apState.loaded = true;
  $('#ap-table').innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    apState.rows = await invoke('list_autopilot');
    drawAutopilot();
  } catch (e) {
    apState.rows = [];
    $('#ap-table').innerHTML = emptyState('alert', "Couldn't load Autopilot devices", String(e));
  }
}

function drawAutopilot() {
  const f = $('#ap-filter').value.trim().toLowerCase();
  const rows = apState.rows.filter((d) => !f || [d.serialNumber, d.model, d.manufacturer, d.groupTag, d.userPrincipalName, d.displayName, d.orderId].some((v) => String(v || '').toLowerCase().includes(f)));
  $('#ap-count').textContent = apState.rows.length ? `${rows.length} of ${apState.rows.length}` : '';
  if (!apState.rows.length) {
    $('#ap-table').innerHTML = emptyState('zap', 'No Autopilot devices', 'Devices registered with Windows Autopilot appear here.');
    return;
  }
  $('#ap-table').innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table><thead><tr>
    <th>Serial number</th><th>Model</th><th>Group tag</th><th>Assigned user</th><th>State</th><th>Last contacted</th><th></th></tr></thead><tbody>
    ${rows.slice(0, 1000).map((d) => {
      const [c, l] = AP_STATE[d.enrollmentState] || ['', d.enrollmentState || 'Unknown'];
      return `<tr>
        <td class="mono">${esc(d.serialNumber)}${d.displayName ? `<div class="sub">${esc(d.displayName)}</div>` : ''}</td>
        <td>${esc(d.model)}<div class="sub">${esc(d.manufacturer)}</div></td>
        <td>${d.groupTag ? `<span class="chip accent">${esc(d.groupTag)}</span>` : '<span class="sub">—</span>'}</td>
        <td>${esc(d.userPrincipalName) || '<span class="sub">—</span>'}</td>
        <td><span class="chip ${c}">${esc(l)}</span></td>
        <td>${fmtDate(d.lastContacted) ? `${esc(ago(d.lastContacted))}` : '<span class="sub">Never</span>'}</td>
        <td style="white-space:nowrap;text-align:right">
          ${d.managedDeviceId && !/^0{8}-/.test(d.managedDeviceId) ? `<button class="btn sm ghost icon" title="Open the Intune device" data-ap-open="${esc(d.managedDeviceId)}">${icon('laptop', 'sm')}</button>` : ''}
          <button class="btn sm ghost icon" title="Edit group tag, user and name" data-ap-edit="${esc(d.id)}">${icon('edit', 'sm')}</button>
          <button class="btn sm ghost icon" title="Remove from Autopilot" data-ap-del="${esc(d.id)}">${icon('trash', 'sm')}</button></td></tr>`;
    }).join('')}</tbody></table></div>`;
}

async function editAutopilot(d) {
  let pick;
  const res = await openModal({
    title: `Autopilot device ${d.serialNumber}`,
    body: `<div class="stack">
      <label class="field">Group tag <span class="opt">used by dynamic groups to pick a deployment profile</span><input type="text" id="ap-tag" value="${esc(d.groupTag)}" spellcheck="false" /></label>
      <div class="field">Assigned user <span class="opt">pre-fills their name on the sign-in screen (user-driven mode)</span><div id="ap-user"></div></div>
      <label class="field">Device name <span class="opt">optional; supports %SERIAL% and %RAND:x%</span><input type="text" id="ap-name" value="${esc(d.displayName)}" spellcheck="false" /></label>
      <span class="hint">Changes reach the device next time it runs the out-of-box experience or syncs.</span>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (m) => ({ tag: $('#ap-tag', m).value, upn: pick.get()?.userPrincipalName || '', name: $('#ap-name', m).value }) }],
    onMount: (m) => {
      pick = userPicker($('#ap-user', m));
      if (d.userPrincipalName) pick.set({ id: '', displayName: d.userPrincipalName, userPrincipalName: d.userPrincipalName });
    },
  });
  if (!res) return;
  try {
    await invoke('update_autopilot', { id: d.id, groupTag: res.tag, userPrincipalName: res.upn, displayName: res.name });
    toast('Autopilot device updated', 'success');
    Object.assign(d, { groupTag: res.tag.trim(), userPrincipalName: res.upn, displayName: res.name.trim() });
    drawAutopilot();
  } catch (e) {
    toast(String(e), 'error');
  }
}

function initAutopilot() {
  initEntraDevices();
  $('#dev-tabs').addEventListener('click', (e) => {
    const b = e.target.closest('[data-t]');
    if (b) showDevTab(b.dataset.t);
  });
  $('#ap-filter').addEventListener('input', drawAutopilot);
  $('#ap-refresh').addEventListener('click', loadAutopilot);
  $('#ap-table').addEventListener('click', async (e) => {
    const ed = e.target.closest('[data-ap-edit]');
    const del = e.target.closest('[data-ap-del]');
    const op = e.target.closest('[data-ap-open]');
    if (op) {
      $('#dev-tabs [data-t=managed]').click();
      return selectDevice(op.dataset.apOpen);
    }
    const id = ed?.dataset.apEdit || del?.dataset.apDel;
    const d = id && apState.rows.find((x) => x.id === id);
    if (!d) return;
    if (ed) return editAutopilot(d);
    if (!(await confirmModal({
      title: `Remove ${d.serialNumber} from Autopilot?`,
      body: 'The device will no longer get your Autopilot profile when it is reset. Do this for devices that are sold, scrapped or returned. If it\'s still enrolled, delete it from Intune first.',
      confirm: 'Remove', danger: true,
    }))) return;
    try {
      await invoke('delete_autopilot', { id: d.id, serial: d.serialNumber });
      toast(`Removed ${d.serialNumber} from Autopilot`, 'success');
      apState.rows = apState.rows.filter((x) => x !== d);
      drawAutopilot();
    } catch (err) {
      toast(String(err), 'error');
    }
  });
}

// ------------------------------------------------------------------ Entra ID: stale device records
const ed = { rows: [], total: 0, loaded: false, days: 90, picked: new Set(), busy: false };
async function loadEntraDevices() {
  ed.loaded = true;
  ed.picked.clear();
  $('#ed-table').innerHTML = '<div class="empty"><div class="spinner"></div><p class="hint">Reading Entra ID device records…</p></div>';
  try {
    const r = await invoke('stale_entra_devices', { days: ed.days });
    ed.rows = r.rows;
    ed.total = r.total;
    drawEntraDevices();
  } catch (e) {
    ed.loaded = false;
    $('#ed-table').innerHTML = emptyState('alert', "Couldn't read device records", String(e));
  }
}
function edVisible() {
  const q = $('#ed-filter').value.trim().toLowerCase();
  const hide = $('#ed-hide-protected').checked;
  return ed.rows.filter((d) => (!hide || !d.protected) && (!q || `${d.displayName} ${d.os} ${d.join}`.toLowerCase().includes(q)));
}
function drawEntraDevices() {
  const rows = edVisible();
  const protectedCount = ed.rows.filter((d) => d.protected).length;
  $('#ed-count').textContent = `${ed.rows.length} of ${ed.total} records${protectedCount ? ` · ${protectedCount} to leave alone` : ''}`;
  const n = ed.picked.size;
  const can = rows.filter((d) => !d.protected);
  $('#ed-table').innerHTML = `<div class="results-head"><h3>${rows.length} device record${rows.length === 1 ? '' : 's'} not signed in for ${ed.days}+ days</h3><span class="spacer"></span>
      <span class="hint">${n ? `${n} selected` : ''}</span>
      <button class="btn sm" data-ed="export">${icon('download', 'sm')}Export</button>
      <button class="btn sm" data-ed="enable" ${n ? '' : 'disabled'}>Enable</button>
      <button class="btn sm" data-ed="disable" ${n ? '' : 'disabled'}>Disable</button>
      <span class="btn-sep"></span>
      <button class="btn sm danger-soft" data-ed="delete" ${n ? '' : 'disabled'} title="${n ? 'Delete the selected records' : 'Select records to delete. Disable them first and wait a few weeks'}">${icon('trash', 'sm')}Delete</button></div>
    ${rows.length ? `<div class="table-wrap" style="max-height:calc(100vh - 300px)"><table><thead><tr>
      <th><input type="checkbox" data-ed-all ${can.length && can.every((d) => ed.picked.has(d.id)) ? 'checked' : ''} title="Select all that can be changed" /></th>
      <th>Device</th><th>OS</th><th>Join type</th><th>Last sign-in</th><th>Registered</th><th>Status</th></tr></thead><tbody>
      ${rows.map((d) => `<tr>
        <td>${d.protected ? '' : `<input type="checkbox" data-ed-pick="${esc(d.id)}" ${ed.picked.has(d.id) ? 'checked' : ''} />`}</td>
        <td><b>${esc(d.displayName || '(no name)')}</b>${d.protected ? `<div class="sub">${esc(d.protected)}</div>` : ''}</td>
        <td>${esc(d.os)}</td><td>${esc(d.join)}</td>
        <td class="nowrap">${d.lastSignIn ? `${esc(fmtDay(d.lastSignIn))}<div class="sub">${esc(d.idleDays)} days ago</div>` : '<span class="hint">Never</span>'}</td>
        <td class="nowrap">${esc(fmtDay(d.registered))}</td>
        <td>${d.enabled ? '<span class="chip">Enabled</span>' : '<span class="chip warn">Disabled</span>'}${d.protected ? ' <span class="chip info">Leave alone</span>' : ''}</td>
      </tr>`).join('')}</tbody></table></div>`
    : emptyState('check', 'Nothing to clean up', `No device records match (out of ${ed.total}).`)}`;
}
async function runEntraAction(action) {
  const picked = ed.rows.filter((d) => ed.picked.has(d.id));
  if (!picked.length || ed.busy) return;
  const verb = { delete: 'Delete', disable: 'Disable', enable: 'Enable' }[action];
  const what = {
    delete: `They are removed from Entra ID. BitLocker recovery keys stored on these records are deleted too. A device that is still in use has to be joined or registered again.${picked.some((d) => d.enabled) ? ` <b>${picked.filter((d) => d.enabled).length} of them ${picked.filter((d) => d.enabled).length === 1 ? 'is' : 'are'} still enabled</b>: disabling first and waiting a few weeks is safer.` : ''}`,
    disable: 'They can no longer sign in or use device-based Conditional Access. You can enable them again.',
    enable: 'They can sign in again.',
  }[action];
  const ok = await openModal({
    title: `${verb} ${picked.length} device record${picked.length === 1 ? '' : 's'}?`,
    body: `<div class="stack"><span>${what}</span>
      <span class="hint">${picked.slice(0, 8).map((d) => esc(d.displayName)).join(', ')}${picked.length > 8 ? ` and ${picked.length - 8} more` : ''}</span>
      ${action === 'delete' ? `<span>Type <b>${picked.length}</b> to confirm.</span><input type="text" id="ed-confirm" autocomplete="off" />` : ''}</div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: verb, kind: action === 'enable' ? 'primary' : 'danger',
      value: (m) => (action !== 'delete' || $('#ed-confirm', m).value.trim() === String(picked.length) ? true : (toast(`Type ${picked.length} to confirm`, 'error'), undefined)),
    }],
  });
  if (!ok) return;
  ed.busy = true;
  setBusy(true);
  try {
    let res;
    try {
      res = await invoke('entra_device_action', { ids: picked.map((d) => d.id), action });
    } catch (e) {
      if (!String(e).startsWith('NEEDS_PERMISSION:')) throw e;
      const perm = String(e).split(':')[1];
      if (!(await approvePermission(perm))) return;
      res = await invoke('entra_device_action', { ids: picked.map((d) => d.id), action });
    }
    const done = res.filter((r) => r.ok);
    const failed = res.filter((r) => !r.ok);
    for (const r of done) {
      ed.picked.delete(r.id);
      if (action === 'delete') ed.rows = ed.rows.filter((d) => d.id !== r.id);
      else { const d = ed.rows.find((x) => x.id === r.id); if (d) d.enabled = action === 'enable'; }
    }
    drawEntraDevices();
    toast(`${verb}d ${done.length} of ${res.length}${failed.length ? `; ${failed.length} not changed: ${failed.slice(0, 3).map((r) => `${r.name || r.id}: ${r.message}`).join('; ')}` : ''}`, failed.length ? 'error' : 'success');
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    ed.busy = false;
    setBusy(false);
  }
}
function initEntraDevices() {
  $('#ed-filter').addEventListener('input', drawEntraDevices);
  $('#ed-hide-protected').addEventListener('change', drawEntraDevices);
  $('#ed-refresh').addEventListener('click', loadEntraDevices);
  $('#ed-days').addEventListener('click', (e) => {
    const b = e.target.closest('[data-d]');
    if (!b) return;
    ed.days = +b.dataset.d;
    $$('#ed-days button').forEach((x) => x.classList.toggle('active', x === b));
    loadEntraDevices();
  });
  $('#ed-table').addEventListener('click', (e) => {
    const pick = e.target.closest('[data-ed-pick]');
    if (pick) { pick.checked ? ed.picked.add(pick.dataset.edPick) : ed.picked.delete(pick.dataset.edPick); drawEntraDevices(); return; }
    const all = e.target.closest('[data-ed-all]');
    if (all) { edVisible().filter((d) => !d.protected).forEach((d) => (all.checked ? ed.picked.add(d.id) : ed.picked.delete(d.id))); drawEntraDevices(); return; }
    const act = e.target.closest('[data-ed]');
    if (!act) return;
    if (act.dataset.ed === 'export') {
      const rows = edVisible();
      saveReport({
        base: `${slug(app.session?.tenantName || 'tenant')}-stale-entra-devices-${stamp()}`, title: `Entra ID devices not signed in for ${ed.days}+ days`,
        summary: [['Device records', ed.total], [`Not signed in for ${ed.days}+ days`, ed.rows.length], ['To leave alone (AD, Autopilot or Intune)', ed.rows.filter((d) => d.protected).length]],
        sheets: [{ name: 'Devices', columns: ['Device', 'OS', 'Join type', 'Last sign-in', 'Days since', 'Registered', 'Enabled', 'Note'],
          rows: rows.map((d) => [d.displayName, d.os, d.join, reportDate(d.lastSignIn) || 'Never', d.idleDays, reportDate(d.registered), d.enabled ? 'Enabled' : 'Disabled', d.protected || '']) }],
      });
      return;
    }
    runEntraAction(act.dataset.ed);
  });
}

// ------------------------------------------------------------------ Intune: tabs
const DEV_TABS = ['managed', 'intuneapps', 'compliance', 'bulk', 'policies', 'scripts', 'autopilot', 'entra'];
function showDevTab(tab) {
  $$('#dev-tabs button').forEach((x) => x.classList.toggle('active', x.dataset.t === tab));
  DEV_TABS.forEach((k) => $(`#dev-${k}`).classList.toggle('hidden', k !== tab));
  if (tab === 'autopilot' && !apState.loaded) loadAutopilot();
  if (tab === 'compliance' && !dc.loaded) loadCompliance();
  if (tab === 'policies' && !pol.loaded) loadPolicies();
  if (tab === 'scripts' && !scr.loaded) loadScripts();
  if (tab === 'entra' && !ed.loaded) loadEntraDevices();
  if (tab === 'intuneapps' && !iapps.loaded) loadIntuneApps();
}
/** Opens a device found by name on the Devices tab. */
function findDevice(name) {
  showDevTab('managed');
  $('#dev-q').value = name;
  runDeviceSearch(name);
}

// ------------------------------------------------------------------ Intune: compliance dashboard
const dc = { rows: [], loaded: false, filter: 'attention', at: null };
const STALE_DAYS = 30;
const dcStale = (d) => { const n = daysSince(d.lastSyncDateTime); return n === null || n > STALE_DAYS; };
const DC_FILTERS = {
  attention: ['Needs attention', (d) => d.complianceState === 'noncompliant' || d.complianceState === 'error' || dcStale(d) || (d.isEncrypted === false && osOf(d) === 'windows')],
  noncompliant: ['Not compliant', (d) => ['noncompliant', 'error', 'conflict'].includes(d.complianceState)],
  grace: ['In grace period', (d) => d.complianceState === 'inGracePeriod'],
  stale: [`No check-in for ${STALE_DAYS}+ days`, dcStale],
  unencrypted: ['Windows, not encrypted', (d) => d.isEncrypted === false && osOf(d) === 'windows'],
  nouser: ['No primary user', (d) => !d.userPrincipalName],
  all: ['All devices', () => true],
};
async function loadCompliance() {
  dc.loaded = true;
  $('#dc-tiles').innerHTML = '';
  ['#dc-os', '#dc-reasons'].forEach((s) => ($(s).innerHTML = ''));
  $('#dc-table').innerHTML = '<div class="empty"><div class="spinner"></div><p>Loading every managed device…</p></div>';
  try {
    dc.rows = await invoke('intune_dashboard');
    dc.at = new Date();
    drawCompliance();
  } catch (e) {
    dc.loaded = false;
    $('#dc-table').innerHTML = emptyState('alert', "Couldn't load devices", String(e));
  }
}
function drawCompliance() {
  const rows = dc.rows;
  $('#dc-stamp').textContent = dc.at ? `${rows.length.toLocaleString()} managed devices · loaded ${dc.at.toLocaleTimeString()}` : '';
  if (!rows.length) { $('#dc-table').innerHTML = emptyState('laptop', 'No managed devices', 'Devices enrolled in Intune appear here.'); return; }
  const count = (f) => rows.filter(DC_FILTERS[f][1]).length;
  const compliant = rows.filter((d) => d.complianceState === 'compliant').length;
  const pct = Math.round((compliant / rows.length) * 100);
  const n = { noncompliant: count('noncompliant'), grace: count('grace'), stale: count('stale'), unencrypted: count('unencrypted'), nouser: count('nouser') };
  const tile = (f, label, value, sub, warn) => `<div class="card tile clickable ${warn ? 'warn' : ''} ${dc.filter === f ? 'active' : ''}" data-dcf="${f}"><span class="hint">${label}</span><b>${value}</b><span class="hint">${sub}</span></div>`;
  $('#dc-tiles').innerHTML = [
    tile('all', 'Compliant', `${pct}%`, `${compliant.toLocaleString()} of ${rows.length.toLocaleString()} devices`, pct < 80),
    tile('noncompliant', 'Not compliant', n.noncompliant, n.grace ? `${n.grace} more in grace period` : 'Blocked by Conditional Access if you require compliance', n.noncompliant > 0),
    tile('stale', `No check-in ${STALE_DAYS}+ days`, n.stale, 'Lost, retired or broken? Candidates to clean up', n.stale > 0),
    tile('unencrypted', 'Windows not encrypted', n.unencrypted, 'BitLocker off', n.unencrypted > 0),
    tile('nouser', 'No primary user', n.nouser, 'Shared, kiosk or not yet assigned', false),
  ].join('');

  // OS breakdown
  const byOs = {};
  rows.forEach((d) => {
    const k = d.operatingSystem || 'Unknown';
    const o = (byOs[k] ||= { total: 0, ok: 0, versions: {} });
    o.total++;
    if (d.complianceState === 'compliant') o.ok++;
    const v = String(d.osVersion || '').split('.').slice(0, osOf(d) === 'windows' ? 3 : 2).join('.');
    if (v) o.versions[v] = (o.versions[v] || 0) + 1;
  });
  $('#dc-os').innerHTML = `<div class="results-head"><h3>By platform</h3><span class="hint">Share of devices compliant</span></div>
    <div class="lic-list">${Object.entries(byOs).sort((a, b) => b[1].total - a[1].total).map(([os, o]) => {
      const p = Math.round((o.ok / o.total) * 100);
      const top = Object.entries(o.versions).sort((a, b) => b[1] - a[1]).slice(0, 3).map(([v, c]) => `${v} (${c})`).join(', ');
      return `<div class="lic-row"><div class="txt"><b>${esc(os)} <span class="count">${o.total}</span></b><div class="hint">${p}% compliant${top ? ` · most common: ${esc(top)}` : ''}</div>
        <span class="mini-bar ${p < 80 ? 'bad' : ''}"><i style="width:${p}%"></i></span></div></div>`;
    }).join('')}</div>`;

  // Ownership & enrolment
  const owner = { company: 0, personal: 0, unknown: 0 };
  rows.forEach((d) => (owner[d.managedDeviceOwnerType in owner ? d.managedDeviceOwnerType : 'unknown']++));
  const synced = (days) => rows.filter((d) => { const x = daysSince(d.lastSyncDateTime); return x !== null && x <= days; }).length;
  $('#dc-reasons').innerHTML = `<div class="results-head"><h3>Check-ins and ownership</h3></div>
    <div class="lic-list">
      ${[['Checked in within 1 day', synced(1)], ['Within 7 days', synced(7)], [`Within ${STALE_DAYS} days`, synced(STALE_DAYS)]].map(([l, c]) => `<div class="lic-row"><div class="txt"><b>${l} <span class="count">${c}</span></b>
        <span class="mini-bar"><i style="width:${Math.round((c / rows.length) * 100)}%"></i></span></div></div>`).join('')}
      <div class="lic-row"><div class="txt"><b>Ownership</b><div class="hint">${owner.company} company-owned · ${owner.personal} personal${owner.unknown ? ` · ${owner.unknown} unknown` : ''}</div></div></div>
      ${rows.some((d) => d.jailBroken === 'True') ? `<div class="lic-row"><div class="txt"><b>Jailbroken / rooted <span class="chip danger">${rows.filter((d) => d.jailBroken === 'True').length}</span></b></div></div>` : ''}
    </div>`;
  drawComplianceTable();
}
function dcFiltered() {
  const [, fn] = DC_FILTERS[dc.filter];
  const q = ($('#dc-q')?.value || '').trim().toLowerCase();
  return dc.rows.filter(fn).filter((d) => !q || [d.deviceName, d.userPrincipalName, d.userDisplayName, d.serialNumber, d.model, d.operatingSystem].some((v) => String(v || '').toLowerCase().includes(q)));
}
function drawComplianceTable() {
  const q = $('#dc-q')?.value || '';
  const list = dcFiltered();
  $$('#dc-tiles [data-dcf]').forEach((x) => x.classList.toggle('active', x.dataset.dcf === dc.filter));
  $('#dc-table').innerHTML = `<div class="results-head"><h3>${esc(DC_FILTERS[dc.filter][0])} <span class="count">${list.length}</span></h3><span class="spacer"></span>
      <select id="dc-filter" style="width:auto">${Object.entries(DC_FILTERS).map(([k, [l]]) => `<option value="${k}" ${k === dc.filter ? 'selected' : ''}>${esc(l)}</option>`).join('')}</select>
      <input type="text" id="dc-q" placeholder="Filter…" value="${esc(q)}" style="width:200px;height:32px" spellcheck="false" />
      <button class="btn sm" id="dc-to-bulk" ${list.length ? '' : 'disabled'}>${icon('list', 'sm')}Bulk action on these</button></div>
    ${list.length ? `<div class="table-wrap" style="max-height:520px"><table class="clickable"><thead><tr><th>Device</th><th>User</th><th>Platform</th><th>Compliance</th><th>Last check-in</th><th>Owner</th></tr></thead><tbody>
      ${list.slice(0, 1000).map((d) => {
        const days = daysSince(d.lastSyncDateTime);
        return `<tr data-dcdev="${esc(d.id)}"><td><b>${esc(d.deviceName)}</b><div class="sub">${esc([d.manufacturer, d.model].filter(Boolean).join(' '))}</div></td>
          <td>${esc(d.userDisplayName || d.userPrincipalName) || '<span class="sub">None</span>'}</td>
          <td>${esc(d.operatingSystem)}<div class="sub">${esc(d.osVersion)}</div></td>
          <td>${compChip(d.complianceState)}${d.isEncrypted === false && osOf(d) === 'windows' ? ' <span class="chip warn">Not encrypted</span>' : ''}</td>
          <td>${d.lastSyncDateTime ? `${esc(ago(d.lastSyncDateTime))}${days > STALE_DAYS ? ' <span class="chip warn">Stale</span>' : ''}` : '<span class="sub">Never</span>'}</td>
          <td>${esc(OWNER[d.managedDeviceOwnerType] || '')}</td></tr>`;
      }).join('')}</tbody></table></div>${list.length > 1000 ? '<div class="card-pad hint">Showing the first 1,000. Export to see them all.</div>' : ''}`
      : `<div class="si-note ok">${icon('check', 'sm')}<span>No devices match.</span></div>`}`;
}
function exportDevices() {
  if (!dc.rows.length) return toast('Load the devices first', 'error');
  const cols = ['deviceName', 'userPrincipalName', 'userDisplayName', 'operatingSystem', 'osVersion', 'complianceState', 'lastSyncDateTime', 'enrolledDateTime', 'managedDeviceOwnerType', 'manufacturer', 'model', 'serialNumber', 'isEncrypted', 'jailBroken', 'deviceEnrollmentType', 'managementAgent', 'totalStorageSpaceInBytes', 'freeStorageSpaceInBytes', 'azureADDeviceId', 'id'];
  saveCsv(`intune-devices-${stamp()}.csv`, cols, dc.rows.map((d) => cols.map((c) => csvCell(d[c]))));
}

// ------------------------------------------------------------------ Intune: device report for clients
const DEVICE_REPORT_COLS = [
  ['deviceName', 'Device name'], ['primaryUser', 'Primary user'], ['primaryUserUpn', 'Primary user UPN'], ['serialNumber', 'Serial number'],
  ['os', 'OS'], ['osVersion', 'OS version'], ['compliance', 'Compliance'], ['encryption', 'Encryption'],
  ['enrolled', 'Enrolment date', true], ['lastCheckIn', 'Last check-in', true], ['management', 'Enrolment type'],
  ['ownership', 'Ownership'], ['joinType', 'Join type'], ['enrolmentMethod', 'Enrolment method'], ['autopilot', 'Autopilot'],
  ['coManaged', 'Co-managed'], ['manufacturer', 'Manufacturer'], ['model', 'Model'], ['chassis', 'Chassis'],
];
async function deviceReportModal() {
  await openModal({
    page: 'devices',
    title: 'Device report',
    body: `<div class="stack">
      <span class="hint">A plain-language report of Intune devices for a client: name, primary user, serial, OS version, compliance, encryption, enrolment date, last check-in and enrolment type.</span>
      <label class="radio-row"><input type="radio" name="drs" value="computers" checked /><div><b>Windows and Mac computers</b><div class="hint">Laptops and desktops. Phones and tablets are left out.</div></div></label>
      <label class="radio-row"><input type="radio" name="drs" value="laptops" /><div><b>Laptops only</b><div class="hint">Where Intune knows the chassis type. It's often unknown for older or Mac devices, so check the count.</div></div></label>
      <label class="radio-row"><input type="radio" name="drs" value="all" /><div><b>All devices</b><div class="hint">Including phones and tablets.</div></div></label>
      <span class="hint"><b>Enrolment type</b>: <i>Fully managed</i> means company-owned and Entra or hybrid joined (or Apple Automated Device Enrolment). <i>Partially managed</i> means personal, Entra registered only, or BYOD user enrolment. The basis columns are included.</span>
      ${formatChooser()}
      <div id="dr-status"></div>
    </div>`,
    onMount: wireFormatChooser,
    actions: [
      { label: 'Cancel', value: null },
      { label: 'Export', kind: 'primary', value: (m) => { runDeviceReport(m); return undefined; } },
    ],
  });
}
async function runDeviceReport(m) {
  const status = $('#dr-status', m);
  const btn = $('.btn.primary', m);
  const scope = $('input[name=drs]:checked', m)?.value || 'computers';
  btn.disabled = true;
  status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading devices…</div>';
  try {
    const r = await invoke('device_report', { scope });
    const value = ([k, , date], d) => {
      const v = d[k];
      if (date) return reportDate(v);
      if (typeof v === 'boolean') return v ? 'Yes' : 'No';
      return v ?? '';
    };
    const tenant = slug(app.session?.tenantName || 'tenant');
    const n = (f) => r.rows.filter(f).length;
    const columns = DEVICE_REPORT_COLS.map((c) => c[1]);
    const toneCols = ['compliance', 'encryption'].map((k) => DEVICE_REPORT_COLS.findIndex((c) => c[0] === k));
    const saved = await saveReport({
      base: `${tenant}-${scope === 'all' ? 'devices' : scope}-${stamp()}`,
      title: scope === 'all' ? 'Device report' : scope === 'laptops' ? 'Laptop report' : 'Computer report',
      summary: [['Devices', r.rows.length], ['Compliant', `${n((d) => d.compliance === 'Compliant')} of ${r.rows.length}`],
        ['Encrypted', `${n((d) => d.encryption === 'Encrypted')} of ${r.rows.length}`],
        ['Fully managed', n((d) => d.management === 'Fully managed')], ['Partially managed', n((d) => d.management === 'Partially managed')]],
      sheets: [
        { name: 'Devices', columns, rows: r.rows.map((d) => DEVICE_REPORT_COLS.map((c) => value(c, d))), status: toneCols },
        { name: 'Not compliant', columns, rows: r.rows.filter((d) => d.compliance !== 'Compliant').map((d) => DEVICE_REPORT_COLS.map((c) => value(c, d))), status: toneCols },
      ],
    });
    const laptopNote = scope === 'laptops' && r.computersWithChassis === 0
      ? `<div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span>Intune doesn't know the chassis type for any computer here. Use "Windows and Mac computers" instead.</span></div>` : '';
    status.innerHTML = `${laptopNote}${scoreRow([[r.rows.length, 'Devices'], [n((d) => d.compliance === 'Compliant'), 'Compliant', 'success'],
      [n((d) => d.compliance !== 'Compliant'), 'Not compliant', n((d) => d.compliance !== 'Compliant') ? 'danger' : ''], [n((d) => d.encryption === 'Encrypted'), 'Encrypted'],
      [n((d) => d.management === 'Fully managed'), 'Fully managed']])}<div class="alert info">${icon(saved ? 'check' : 'info', 'sm')}<span>${r.rows.length} of ${r.total} devices · ${n((d) => d.compliance === 'Compliant')} compliant, ${n((d) => d.encryption === 'Encrypted')} encrypted, ${n((d) => d.management === 'Fully managed')} fully managed. ${saved ? savedLinks(saved) : 'Not saved; click Export to try again.'}</span></div>`;
  } catch (e) {
    status.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
  }
}

// ------------------------------------------------------------------ Intune: bulk device actions
const BULK_DEV_ACTIONS = [
  { id: 'sync', label: 'Sync', hint: 'Ask each device to check in now.' },
  { id: 'reboot', label: 'Restart', hint: 'Restarts straight away with no warning; unsaved work is lost. Windows, macOS and iOS.', danger: true },
  { id: 'defenderQuick', label: 'Quick antivirus scan', hint: 'Microsoft Defender quick scan. Windows only.' },
  { id: 'defenderSignatures', label: 'Update antivirus', hint: 'Update Defender definitions. Windows only.' },
  { id: 'rotateLaps', label: 'Rotate local admin password', hint: 'New Windows LAPS password at next check-in. Windows only.' },
  { id: 'retire', label: 'Retire', hint: 'Removes company data, apps and settings and stops managing the device.', danger: true },
  { id: 'delete', label: 'Delete from Intune', hint: 'Removes the device records only (nothing happens on the device). Use for stale devices that are gone.', danger: true },
];
/** One device per line (names can contain spaces, e.g. "Jo's iPhone"); commas and semicolons also separate. */
function parseDeviceList(text) {
  const seen = new Map();
  text.split(/[\n,;]+/)
    .map((s) => s.trim().replace(/^["']+|["']+$/g, ''))
    .filter((s) => s && !/^(device ?name|name|serial ?number|serial|id|device ?id)$/i.test(s))
    .forEach((s) => { if (!seen.has(s.toLowerCase())) seen.set(s.toLowerCase(), s); });
  return [...seen.values()];
}
function updateBulkDevCount() {
  $('#db-count').textContent = parseDeviceList($('#db-devices').value).length;
}
async function runBulkDevices(dry) {
  const inputs = parseDeviceList($('#db-devices').value);
  if (!inputs.length) return toast('Add at least one device', 'error');
  const act = BULK_DEV_ACTIONS.find((a) => a.id === $('input[name=db-act]:checked')?.value);
  if (!act) return toast('Choose an action', 'error');
  if (!dry) {
    const n = `<b>${inputs.length}</b> device${inputs.length === 1 ? '' : 's'}`;
    if (act.danger) {
      const ok = await openModal({
        title: `${act.label}: ${inputs.length} device${inputs.length === 1 ? '' : 's'}?`,
        body: `<div class="stack"><span>${esc(act.hint)}</span><span>Type <b>${inputs.length}</b> to confirm you want to ${esc(act.label.toLowerCase())} ${n}.</span><input type="text" id="db-confirm" autocomplete="off" /></div>`,
        actions: [{ label: 'Cancel', value: null }, { label: act.label, kind: 'danger', value: (m) => ($('#db-confirm', m).value.trim() === String(inputs.length) ? true : (toast(`Type ${inputs.length} to confirm`, 'error'), undefined)) }],
      });
      if (!ok) return;
    } else if (!(await confirmModal({ title: `${act.label}: ${inputs.length} device${inputs.length === 1 ? '' : 's'}?`, body: `${esc(act.hint)} Runs on ${n}.`, confirm: act.label }))) return;
  }
  setBusy(true);
  $('#db-results').innerHTML = '';
  startProgress('#db-progress', 'Starting');
  try {
    const rows = await invoke('bulk_device_action', { inputs, action: act.id, dryRun: dry });
    renderResults($('#db-results'), rows, {
      title: dry ? 'Validation' : act.label,
      fileName: `devices-${act.id}-${stamp()}.csv`,
      columns: [
        { key: 'input', label: 'Input', render: (r) => `<span class="mono">${esc(r.input)}</span>` },
        { key: 'displayName', label: 'Device', render: (r) => (r.displayName ? `${esc(r.displayName)}<div class="sub">${esc(r.userPrincipalName)}</div>` : '<span class="sub">—</span>') },
        { key: 'userPrincipalName', exportOnly: true },
        { key: 'objectId', exportOnly: true },
      ],
    });
    summarise(rows, dry ? 'ready' : 'sent');
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}

// ------------------------------------------------------------------ Intune: policies & profiles
const pol = { rows: [], notes: {}, loaded: false, kind: '' };
const POL_KIND = { compliance: ['success', 'Compliance'], configuration: ['info', 'Configuration'], settingsCatalog: ['accent', 'Settings catalog'] };
function polPlatform(p) {
  const t = String(p.type || '').toLowerCase();
  return t.includes('windows') ? 'Windows' : /ios|iphone/.test(t) ? 'iOS/iPadOS' : t.includes('macos') ? 'macOS' : t.includes('android') ? 'Android' : t.includes('linux') ? 'Linux' : friendlySetting(p.type);
}
function polAssign(p) {
  if (!p.assignments.length) return '<span class="chip warn">Not assigned</span>';
  return p.assignments.map((a) => a.kind === 'allDevices' ? '<span class="chip accent">All devices</span>' : a.kind === 'allUsers' ? '<span class="chip accent">All users</span>'
    : `<span class="chip ${a.kind === 'exclude' ? 'danger' : ''}" title="${a.kind === 'exclude' ? 'Excluded' : 'Included'}">${a.kind === 'exclude' ? 'Exclude: ' : ''}${esc(a.group)}</span>`).join(' ');
}
const polBad = (p) => p.status && (p.status.failed > 0 || p.status.conflict > 0);
async function loadPolicies() {
  pol.loaded = true;
  $('#pol-table').innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    const r = await invoke('intune_policies');
    pol.rows = r.policies;
    pol.notes = r.notes;
    drawPolicies();
  } catch (e) {
    pol.loaded = false;
    $('#pol-table').innerHTML = emptyState('alert', "Couldn't load policies", String(e));
  }
}
function drawPolicies() {
  const f = $('#pol-filter').value.trim().toLowerCase();
  const probs = $('#pol-problems').checked;
  const rows = pol.rows.filter((p) => (!pol.kind || p.kind === pol.kind) && (!probs || polBad(p))
    && (!f || [p.name, p.description, polPlatform(p), ...p.assignments.map((a) => a.group)].some((v) => String(v || '').toLowerCase().includes(f))));
  $('#pol-count').textContent = pol.rows.length ? `${rows.length} of ${pol.rows.length}` : '';
  const notes = Object.entries(pol.notes || {}).filter(([, v]) => v);
  $('#pol-table').innerHTML = `${notes.map(([k, v]) => `<div class="si-note warn">${icon('alert', 'sm')}<span>Couldn't load ${esc(POL_KIND[k]?.[1].toLowerCase() || k)} policies: ${esc(v)}</span></div>`).join('')}
    ${rows.length ? `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table class="clickable"><thead><tr><th>Name</th><th>Type</th><th>Platform</th><th>Assigned to</th><th>Devices</th></tr></thead><tbody>
    ${rows.map((p) => {
      const [c, l] = POL_KIND[p.kind];
      const s = p.status;
      return `<tr data-pol="${esc(p.id)}"><td><b>${esc(p.name)}</b>${p.description ? `<div class="sub">${esc(p.description.slice(0, 90))}</div>` : ''}</td>
        <td><span class="chip ${c}">${l}</span></td><td>${esc(polPlatform(p))}</td><td><div class="chip-row">${polAssign(p)}</div></td>
        <td>${s ? `<span class="chip success">${s.success} ok</span>${s.failed ? ` <span class="chip danger">${s.failed} ${p.kind === 'compliance' ? 'not compliant' : 'failed'}</span>` : ''}${s.conflict ? ` <span class="chip warn">${s.conflict} conflict</span>` : ''}${s.pending ? ` <span class="chip">${s.pending} pending</span>` : ''}` : '<span class="sub">—</span>'}</td></tr>`;
    }).join('')}</tbody></table></div>` : emptyState('shield', 'No policies', probs ? 'No policies have failing devices.' : 'No compliance policies or configuration profiles match.')}`;
}
async function policyModal(p) {
  const [c, l] = POL_KIND[p.kind];
  await openModal({
    title: p.name,
    wide: true,
    body: `<div class="stack">
      <div class="chip-row"><span class="chip ${c}">${l}</span><span class="chip">${esc(polPlatform(p))}</span>${p.settings ? `<span class="chip">${p.settings} settings</span>` : ''}${p.modified ? `<span class="hint">Changed ${esc(ago(p.modified))}</span>` : ''}</div>
      ${p.description ? `<span class="hint">${esc(p.description)}</span>` : ''}
      <div class="field">Assigned to<div class="chip-row">${polAssign(p)}</div></div>
      <div id="polm-body">${p.kind === 'settingsCatalog' ? '<span class="hint">Per-device results for settings catalog profiles are only shown in the Intune admin centre.</span>' : '<div class="picker-msg"><span class="spinner sm"></span>Loading device results…</div>'}</div></div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: async (m) => {
      m.addEventListener('click', (e) => {
        const r = e.target.closest('[data-find]');
        if (r) { m.querySelector('[data-a]').click(); findDevice(r.dataset.find); }
      });
      if (p.kind === 'settingsCatalog') return;
      try {
        const rows = await invoke('policy_device_statuses', { kind: p.kind, id: p.id });
        const bad = rows.filter((r) => ['error', 'nonCompliant', 'conflict'].includes(r.status)).length;
        $('#polm-body', m).innerHTML = rows.length ? `<div class="perm-head"><b>Devices</b> <span class="count">${rows.length}</span>${bad ? `<span class="chip danger">${bad} with problems</span>` : '<span class="chip success">No problems</span>'}</div>
          <div class="table-wrap" style="max-height:420px"><table class="clickable"><thead><tr><th>Device</th><th>User</th><th>Status</th><th>Last reported</th></tr></thead><tbody>
          ${rows.map((r) => { const [cc, ll] = POLICY_STATE[r.status] || ['', r.status]; return `<tr data-find="${esc(r.device)}"><td><b>${esc(r.device)}</b><div class="sub">${esc(r.model)}</div></td><td>${esc(r.user)}</td>
            <td><span class="chip ${cc}">${esc(ll)}</span></td><td>${esc(ago(r.reported))}</td></tr>`; }).join('')}</tbody></table></div>`
          : '<span class="hint">No devices have reported for this policy yet.</span>';
      } catch (e) {
        $('#polm-body', m).innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
      }
    },
  });
}

// ------------------------------------------------------------------ Intune: scripts & remediations
const scr = { rows: [], notes: {}, loaded: false, kind: '' };
const RUN_STATE = { success: ['success', 'Success'], fail: ['danger', 'Failed'], scriptError: ['danger', 'Script error'], pending: ['', 'Pending'], notApplicable: ['', 'Not applicable'], unknown: ['', 'Unknown'] };
const DETECT_STATE = { success: ['success', 'No issue'], fail: ['warn', 'Issue found'], scriptError: ['danger', 'Detection error'], pending: ['', 'Pending'], notApplicable: ['', 'Not applicable'], unknown: ['', 'Unknown'] };
const REMED_STATE = { success: ['success', 'Fixed'], remediationFailed: ['danger', 'Fix failed'], scriptError: ['danger', 'Fix script error'], skipped: ['', 'Not run'], unknown: ['', ''] };
const stChip = (map, v) => { const [c, l] = map[v] || ['', v]; return l ? `<span class="chip ${c}">${esc(l)}</span>` : ''; };
async function loadScripts() {
  scr.loaded = true;
  $('#scr-table').innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    const r = await invoke('intune_scripts');
    scr.rows = r.scripts;
    scr.notes = r.notes;
    drawScripts();
  } catch (e) {
    scr.loaded = false;
    $('#scr-table').innerHTML = emptyState('alert', "Couldn't load scripts", String(e));
  }
}
function scriptSummary(x) {
  const s = x.summary;
  if (x.kind === 'script') return `<span class="chip success">${s.success} ok</span>${s.failed ? ` <span class="chip danger">${s.failed} failed</span>` : ''}`;
  return [
    s.noIssue ? `<span class="chip success">${s.noIssue} no issue</span>` : '',
    s.remediated ? `<span class="chip success">${s.remediated} fixed</span>` : '',
    s.issue - s.remediated > 0 ? `<span class="chip warn">${s.issue - s.remediated} issue</span>` : '',
    s.reoccurred ? `<span class="chip warn">${s.reoccurred} recurred</span>` : '',
    s.failed ? `<span class="chip danger">${s.failed} error</span>` : '',
  ].filter(Boolean).join(' ') || '<span class="sub">Not run yet</span>';
}
function drawScripts() {
  const f = $('#scr-filter').value.trim().toLowerCase();
  const rows = scr.rows.filter((x) => (!scr.kind || x.kind === scr.kind) && (!f || [x.name, x.description, x.publisher, x.fileName].some((v) => String(v || '').toLowerCase().includes(f))));
  $('#scr-count').textContent = scr.rows.length ? `${rows.length} of ${scr.rows.length}` : '';
  const notes = Object.entries(scr.notes || {}).filter(([, v]) => v);
  $('#scr-table').innerHTML = `${notes.map(([k, v]) => `<div class="si-note warn">${icon('alert', 'sm')}<span>Couldn't load ${k === 'script' ? 'platform scripts' : 'remediations'}: ${esc(v)}</span></div>`).join('')}
    ${rows.length ? `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table class="clickable"><thead><tr><th>Name</th><th>Type</th><th>Runs as</th><th>Results</th><th>Changed</th></tr></thead><tbody>
    ${rows.map((x) => `<tr data-scr="${esc(x.id)}"><td><b>${esc(x.name)}</b>${x.description ? `<div class="sub">${esc(x.description.slice(0, 90))}</div>` : ''}</td>
      <td>${x.kind === 'remediation' ? `<span class="chip accent">Remediation</span>${x.global ? ' <span class="chip">Microsoft</span>' : ''}` : '<span class="chip info">Platform script</span>'}</td>
      <td>${esc(x.runAs === 'system' ? 'System' : x.runAs === 'user' ? 'Signed-in user' : x.runAs)}</td>
      <td><div class="chip-row">${scriptSummary(x)}</div></td><td>${esc(ago(x.modified))}</td></tr>`).join('')}</tbody></table></div>`
      : emptyState('file', 'No scripts', 'PowerShell platform scripts and remediations from Intune appear here.')}`;
}
async function scriptModal(x) {
  await openModal({
    title: x.name,
    wide: true,
    body: `<div class="stack">
      <div class="chip-row">${x.kind === 'remediation' ? '<span class="chip accent">Remediation</span>' : '<span class="chip info">Platform script</span>'}${x.fileName ? `<span class="chip">${esc(x.fileName)}</span>` : ''}${x.publisher ? `<span class="hint">by ${esc(x.publisher)}</span>` : ''}</div>
      ${x.description ? `<span class="hint">${esc(x.description)}</span>` : ''}
      <div class="chip-row">${scriptSummary(x)}${x.summary.lastRun ? `<span class="hint">Last ran ${esc(ago(x.summary.lastRun))}</span>` : ''}</div>
      ${x.kind === 'remediation' ? `<div class="arch-card"><div class="txt"><b>${icon('zap', 'sm')}Run on a device now</b><div class="hint">Runs detection${x.hasRemediation ? ' and, if needed, the fix' : ''} on one Windows device next time it checks in, even if it isn't assigned. Needs Windows Enterprise E3/E5.</div></div>
        <div class="acts" style="flex:1;min-width:260px"><div id="scr-dev" style="flex:1"></div><button class="btn sm primary" data-scr-run>${icon('zap', 'sm')}Run</button></div></div>` : ''}
      <div id="scrm-body"><div class="picker-msg"><span class="spinner sm"></span>Loading device results…</div></div></div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: async (m) => {
      let devPick;
      if (x.kind === 'remediation') devPick = devicePicker($('#scr-dev', m));
      m.addEventListener('click', async (e) => {
        const r = e.target.closest('[data-find]');
        if (r && !e.target.closest('details')) { m.querySelector('[data-a]').click(); return findDevice(r.dataset.find); }
        const run = e.target.closest('[data-scr-run]');
        if (!run) return;
        const d = devPick?.get();
        if (!d) return toast('Choose a device', 'error');
        run.disabled = true;
        try { toast(await invoke('run_remediation', { deviceId: d.id, scriptId: x.id, scriptName: x.name }), 'success'); } catch (err) { toast(String(err), 'error'); }
        run.disabled = false;
      });
      try {
        const rows = await invoke('script_device_states', { kind: x.kind, id: x.id });
        const probs = rows.filter((r) => r.problem).length;
        $('#scrm-body', m).innerHTML = rows.length ? `<div class="perm-head"><b>Devices</b> <span class="count">${rows.length}</span>${probs ? `<span class="chip danger">${probs} with problems</span>` : '<span class="chip success">No problems</span>'}</div>
          <div class="table-wrap" style="max-height:420px"><table class="clickable"><thead><tr><th>Device</th><th>Result</th><th>Output</th><th>Updated</th></tr></thead><tbody>
          ${rows.map((r) => `<tr data-find="${esc(r.device)}"><td><b>${esc(r.device)}</b><div class="sub">${esc(r.user)}</div></td>
            <td>${x.kind === 'script' ? stChip(RUN_STATE, r.state) : `${stChip(DETECT_STATE, r.state)} ${stChip(REMED_STATE, r.remediation)}`}</td>
            <td>${r.output || r.error ? `<details><summary class="hint" style="cursor:pointer">${esc((r.error || r.output).split('\n')[0].slice(0, 70))}</summary><pre class="q-pre mono">${esc([r.output, r.error].filter(Boolean).join('\n\n'))}</pre></details>` : '<span class="sub">—</span>'}</td>
            <td>${esc(ago(r.updated))}</td></tr>`).join('')}</tbody></table></div>`
          : '<span class="hint">No devices have run this yet.</span>';
      } catch (e) {
        $('#scrm-body', m).innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
      }
    },
  });
}
function devicePicker(root, opts = {}) {
  return picker(root, {
    placeholder: 'Search devices by name, serial or user…',
    search: (q) => invoke('search_devices', { query: q }),
    option: (d) => `<div class="dev-ico ${osOf(d)}">${icon(devIcon(d), 'sm')}</div><div class="name"><b>${esc(d.deviceName)}</b><span>${esc(d.userPrincipalName || d.operatingSystem)}</span></div>`,
    selected: (d) => `<div class="picked"><div class="dev-ico ${osOf(d)}">${icon(devIcon(d), 'sm')}</div><div class="name"><b>${esc(d.deviceName)}</b><span>${esc(d.userPrincipalName || d.operatingSystem)}</span></div>
      <button class="btn sm ghost icon" data-clear title="Choose another device">${icon('x', 'sm')}</button></div>`,
    ...opts,
  });
}
/** Device page: pick a remediation and run it on this device. */
async function remediationModal(d) {
  if (!scr.loaded) {
    try { const r = await invoke('intune_scripts'); scr.rows = r.scripts; scr.notes = r.notes; scr.loaded = true; } catch (e) { return toast(String(e), 'error'); }
  }
  const list = scr.rows.filter((x) => x.kind === 'remediation');
  if (!list.length) return toast(scr.notes?.remediation || 'No remediations are set up in this tenant', 'error');
  const id = await openModal({
    title: `Run a remediation on ${d.deviceName}`,
    body: `<div class="stack"><label class="field">Remediation<select id="rm-pick">${list.map((x) => `<option value="${esc(x.id)}">${esc(x.name)}${x.global ? ' (Microsoft)' : ''}</option>`).join('')}</select></label>
      <span class="hint">Runs next time the device checks in, usually within minutes if it's online. Results appear on the Scripts tab. Needs Windows Enterprise E3/E5.</span></div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Run', kind: 'primary', value: (m) => $('#rm-pick', m).value }],
  });
  if (!id) return;
  try {
    toast(await invoke('run_remediation', { deviceId: d.id, scriptId: id, scriptName: list.find((x) => x.id === id)?.name || '' }), 'success');
  } catch (e) {
    toast(String(e), 'error');
  }
}

// ------------------------------------------------------------------ Intune apps (Devices > Apps)
const iapps = { loaded: false, rows: [], plat: '', assigned: false };
const PLATFORM_LABEL = { android: 'Android', ios: 'iOS', windows: 'Windows', macos: 'macOS', web: 'Web link', other: 'Other' };
/** Runs a command; if it needs a Graph permission the session lacks, asks for it once and retries. */
async function invokeWithPermission(cmd, args) {
  try {
    return await invoke(cmd, args);
  } catch (e) {
    if (!String(e).startsWith('NEEDS_PERMISSION:')) throw e;
    if (!(await approvePermission(String(e).split(':')[1]))) throw new Error('Permission not approved');
    return await invoke(cmd, args);
  }
}
const errText = (e) => String(e?.message || e);
async function loadIntuneApps() {
  $('#ia2-table').innerHTML = '<div class="empty"><span class="spinner"></span>Loading apps…</div>';
  try {
    iapps.rows = await invoke('all_intune_apps');
    iapps.loaded = true;
    intuneAppCache = null;
    drawIntuneApps();
  } catch (e) {
    $('#ia2-table').innerHTML = `<div class="alert error">${icon('alert', 'sm')}<span>${esc(e)}</span></div>`;
  }
}
const targetChips = (a, max = 4) => (a.targets.length
  ? a.targets.slice(0, max).map((t) => `<span class="chip ${t.kind === 'exclude' ? '' : INTENT[t.intent]?.[0] || ''}" title="${esc(INTENT[t.intent]?.[1] || t.intent)}">${t.kind === 'exclude' ? 'Excluded: ' : `${esc(INTENT[t.intent]?.[1] || t.intent)}: `}${esc(t.name)}</span>`).join(' ')
    + (a.targets.length > max ? ` <span class="hint">+${a.targets.length - max} more</span>` : '')
  : '<span class="hint">Not assigned</span>');
function drawIntuneApps() {
  const q = $('#ia2-filter').value.trim().toLowerCase();
  const list = iapps.rows.filter((a) => (!iapps.plat || a.platform === iapps.plat) && (!iapps.assigned || a.targets.length)
    && (!q || [a.name, a.publisher, a.packageId, ...a.targets.map((t) => t.name)].join(' ').toLowerCase().includes(q)));
  $('#ia2-count').textContent = `${list.length} of ${iapps.rows.length}`;
  $('#ia2-table').innerHTML = list.length ? `<div class="table-wrap"><table><thead><tr><th>App</th><th>Platform</th><th>Assignments</th><th>Added</th></tr></thead><tbody>
    ${list.slice(0, 500).map((a) => `<tr class="clickable" data-iapp="${esc(a.id)}"><td><b>${esc(a.name)}</b><div class="sub">${esc(a.publisher || '')}${a.packageId ? ` · <span class="mono">${esc(a.packageId)}</span>` : ''}</div></td>
      <td><span class="chip">${esc(PLATFORM_LABEL[a.platform] || a.platform)}</span><div class="sub">${esc(a.kind)}</div></td>
      <td>${targetChips(a)}</td><td class="nowrap">${esc(fmtDay(a.created))}</td></tr>`).join('')}</tbody></table></div>`
    : emptyState('sparkle', 'No apps match', iapps.rows.length ? 'Try another filter.' : 'This tenant has no Intune apps yet.');
}

/** Name and description for a new security group. Resolves to the created group, or null. */
async function newGroupModal(defaultName = '') {
  let created = null;
  await openModal({
    title: 'New security group',
    body: `<div class="stack">
      <label class="field">Name<input type="text" id="ng-name" value="${esc(defaultName)}" placeholder="e.g. Intune - Teams - Android" /></label>
      <label class="field">Description <span class="hint">(optional)</span><input type="text" id="ng-desc" placeholder="What the group is for" /></label>
      <span class="hint">An assigned-membership security group: you choose its members. It isn't mail-enabled.</span></div>`,
    onMount: (m) => setTimeout(() => $('#ng-name', m).select(), 50),
    actions: [{ label: 'Cancel', value: null }, { label: 'Create group', kind: 'primary', value: (m) => {
      const b = $('[data-a="1"]', m);
      b.disabled = true;
      invoke('create_security_group', { name: $('#ng-name', m).value, description: $('#ng-desc', m).value })
        .then((g) => { created = g; toast(`Created ${g.displayName}`, 'success'); $('[data-a="0"]', m).click(); })
        .catch((e) => { b.disabled = false; toast(String(e), 'error'); });
      return undefined;
    } }],
  });
  return created;
}

/** Approves an app in Managed Google Play and waits for it to appear in Intune. */
async function addPlayApp(input, progress = () => {}) {
  progress('Approving the app in Managed Google Play…');
  const r = await invokeWithPermission('managed_play_add', { package: input });
  if (r.app) return { app: r.app, already: r.already, note: r.note };
  for (let i = 0; i < 24; i++) {
    progress(`Approved ${r.package}. Waiting for it to sync into Intune (this can take a few minutes)…`);
    await new Promise((res) => setTimeout(res, 15000));
    const found = await invoke('find_play_app', { package: r.package }).catch(() => null);
    if (found) return { app: found, already: false, note: r.note };
  }
  throw new Error(`${r.package} was approved but hasn't appeared in Intune yet. Try again in a few minutes; Intune also syncs Managed Google Play on its own.`);
}
async function playAddModal() {
  let added = null;
  await openModal({
    title: 'Add an Android app from Managed Google Play',
    body: `<div class="stack">
      <span class="hint">Paste the app's Google Play link (open the app on play.google.com and copy the address) or its package name. The app is approved for the organisation with the permissions it asks for, then synced into Intune.</span>
      <label class="field">Play Store link or package name<input type="text" id="pa-in" placeholder="https://play.google.com/store/apps/details?id=com.example.app" spellcheck="false" /></label>
      <div id="pa-status"></div></div>`,
    onMount: (m) => setTimeout(() => $('#pa-in', m).focus(), 50),
    actions: [{ label: 'Close', value: null }, { label: 'Add app', kind: 'primary', value: (m) => {
      const b = $('[data-a="1"]', m);
      const st = $('#pa-status', m);
      b.disabled = true;
      addPlayApp($('#pa-in', m).value, (t) => { st.innerHTML = `<div class="alert info"><span class="spinner sm"></span><span>${esc(t)}</span></div>`; })
        .then((r) => {
          added = r.app;
          st.innerHTML = `<div class="alert success">${icon('check', 'sm')}<span><b>${esc(r.app.name)}</b> ${r.already ? 'is already in Intune' : 'is now in Intune'}. ${esc(r.note || '')}</span></div>`;
          loadIntuneApps();
        })
        .catch((e) => { st.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<span>${esc(errText(e))}</span></div>`; })
        .finally(() => { b.disabled = false; });
      return undefined;
    } }],
  });
  return added;
}

const installBucket = (st) => {
  const t = String(st || '').toLowerCase();
  if (/fail|error/.test(t)) return 'failed';
  if (/not installed|uninstalled|not applicable/.test(t)) return 'notInstalled';
  if (/pend|progress|wait|download|unknown/.test(t) || !t) return 'pending';
  return /install/.test(t) ? 'installed' : 'pending';
};
function statusTable(rows, devices) {
  // devices: optional [{id, deviceName}] that should be listed even before they report.
  const byId = new Map(rows.map((r) => [r.deviceId, r]));
  const list = devices ? devices.map((d) => byId.get(d.id) || { deviceId: d.id, device: d.deviceName, user: d.userPrincipalName || '', state: '', waiting: true }) : rows;
  const order = { failed: 0, pending: 1, notInstalled: 2, installed: 3 };
  const sorted = [...list].sort((a, b) => order[installBucket(a.state)] - order[installBucket(b.state)] || a.device.localeCompare(b.device));
  return sorted.length ? `<div class="table-wrap" style="max-height:380px"><table><thead><tr><th>Device</th><th>Status</th><th>Details</th></tr></thead><tbody>
    ${sorted.map((r) => `<tr><td><b>${esc(r.device)}</b><div class="sub">${esc(r.user || '')}${r.platform ? ' · ' + esc(r.platform) : ''}</div></td>
      <td>${r.waiting ? '<span class="chip info">Waiting for check-in</span>' : appStateChip(r.state)}${r.version ? `<div class="sub">${esc(r.version)}</div>` : ''}</td>
      <td class="msg">${r.waiting ? '<span class="hint">The device hasn\'t reported on this app yet. Phones usually check in within minutes of a sync.</span>' : esc(r.detail || '')}${r.error && !/^(0|0x0)$/.test(r.error) ? `<div class="sub mono">Error ${esc(r.error)}</div>` : ''}${r.updated ? `<div class="sub">${esc(ago(r.updated))}</div>` : ''}</td></tr>`).join('')}
    </tbody></table></div>` : '<span class="hint">No devices have reported on this app yet.</span>';
}
const statusCounts = (rows) => rows.reduce((c, r) => { c[installBucket(r.state)]++; return c; }, { installed: 0, failed: 0, pending: 0, notInstalled: 0 });
async function syncDevices(ids) {
  let ok = 0;
  for (const id of ids) {
    try { await invoke('device_action', { id, action: 'sync' }); ok++; } catch { /* reported below */ }
  }
  return ok;
}

async function appDetailModal(a) {
  let status = null;
  const drawAssign = (m) => {
    $('#ad-assign', m).innerHTML = a.targets.length ? `<div class="method-list">${a.targets.map((t) => `<div class="method-row">
      <div class="mi">${icon(t.kind === 'group' || t.kind === 'exclude' ? 'users' : 'zap', 'sm')}</div>
      <div class="txt"><b>${esc(t.name)}</b><div>${t.kind === 'exclude' ? 'Excluded' : esc(INTENT[t.intent]?.[1] || t.intent)}</div></div>
      ${t.groupId ? `<button class="btn sm ghost" data-ad-open="${esc(t.groupId)}">Members</button>` : ''}
      ${t.id ? `<button class="btn sm ghost icon" title="Remove this assignment" data-ad-rm="${esc(t.id)}" data-gn="${esc(t.name)}">${icon('x', 'sm')}</button>` : ''}</div>`).join('')}</div>`
      : '<span class="hint">Not assigned to anyone yet.</span>';
  };
  const drawStatus = (m) => {
    const el = $('#ad-status', m);
    if (!status) return;
    const c = statusCounts(status);
    const stuck = status.filter((r) => ['failed', 'pending'].includes(installBucket(r.state)) && r.deviceId);
    el.innerHTML = `${scoreRow([[c.installed, 'Installed', 'success'], [c.failed, 'Failed', c.failed ? 'danger' : ''], [c.pending, 'Pending', c.pending ? 'warn' : ''], [c.notInstalled, 'Not installed']])}
      <div class="mt-row" style="margin:6px 0 10px"><span class="hint">Status as Intune last heard it from each device.</span><span class="spacer"></span>
        ${stuck.length ? `<button class="btn sm" data-ad-sync>${icon('refresh', 'sm')}Sync ${stuck.length} failed or pending device${stuck.length === 1 ? '' : 's'}</button>` : ''}
        <button class="btn sm ghost" data-ad-reload>${icon('refresh', 'sm')}Refresh</button></div>
      ${statusTable(status)}`;
  };
  const loadStatus = async (m) => {
    $('#ad-status', m).innerHTML = '<div class="hint"><span class="spinner sm"></span> Loading install status…</div>';
    try { status = await invoke('app_install_status', { appId: a.id }); drawStatus(m); } catch (e) { $('#ad-status', m).innerHTML = `<span class="hint">${esc(e)}</span>`; }
  };
  const refreshApp = async () => {
    await loadIntuneApps();
    a = iapps.rows.find((x) => x.id === a.id) || a;
  };
  let gp;
  const v = await openModal({
    title: a.name,
    wide: true,
    body: `<div class="stack">
      <div class="hint">${esc(PLATFORM_LABEL[a.platform] || '')} · ${esc(a.kind)}${a.publisher ? ' · ' + esc(a.publisher) : ''}${a.packageId ? ` · <span class="mono">${esc(a.packageId)}</span>` : ''}</div>
      <h4 class="sec-title">Assignments</h4><div id="ad-assign"></div>
      <div class="ad-add"><div id="ad-group" style="flex:1;min-width:260px"></div>
        <select id="ad-intent"><option value="required">Required (installs automatically)</option><option value="available">Available (Company Portal, users only)</option><option value="uninstall">Uninstall</option></select>
        <button class="btn" id="ad-assign-btn">${icon('plus', 'sm')}Assign</button><button class="btn ghost" id="ad-new-group">New group…</button></div>
      <h4 class="sec-title">Install status</h4><div id="ad-status"></div></div>`,
    onMount: (m) => {
      drawAssign(m);
      gp = groupPicker($('#ad-group', m));
      loadStatus(m);
      const assign = async (g) => {
        try {
          toast(await invokeWithPermission('app_assign', { appId: a.id, appName: a.name, groupId: g.id, groupName: g.displayName, intent: $('#ad-intent', m).value }), 'success');
          gp.clear();
          await refreshApp();
          drawAssign(m);
        } catch (e) { toast(errText(e), 'error'); }
      };
      $('#ad-assign-btn', m).addEventListener('click', () => { const g = gp.get(); if (!g) return toast('Pick a group first', 'error'); assign(g); });
      $('#ad-new-group', m).addEventListener('click', async () => { const g = await newGroupModal(`Intune - ${a.name}`); if (g) assign(g); });
      m.addEventListener('click', async (e) => {
        const rm = e.target.closest('[data-ad-rm]');
        if (rm) {
          if (!(await confirmModal({ title: 'Remove assignment?', body: `${esc(a.name)} will no longer be assigned to <b>${esc(rm.dataset.gn)}</b>. Already installed copies stay unless you assign it as Uninstall.`, confirm: 'Remove', danger: true }))) return;
          try {
            await invokeWithPermission('app_unassign', { appId: a.id, appName: a.name, assignmentId: rm.dataset.adRm, groupName: rm.dataset.gn });
            toast('Assignment removed', 'success');
            await refreshApp();
            drawAssign(m);
          } catch (err) { toast(errText(err), 'error'); }
          return;
        }
        const og = e.target.closest('[data-ad-open]');
        if (og) return groupModal(og.dataset.adOpen);
        if (e.target.closest('[data-ad-reload]')) return loadStatus(m);
        const sy = e.target.closest('[data-ad-sync]');
        if (sy) {
          sy.disabled = true;
          const ids = [...new Set(status.filter((r) => ['failed', 'pending'].includes(installBucket(r.state)) && r.deviceId).map((r) => r.deviceId))];
          const ok = await syncDevices(ids);
          toast(`Sync sent to ${ok} of ${ids.length} device${ids.length === 1 ? '' : 's'}`, ok === ids.length ? 'success' : 'error');
          sy.disabled = false;
        }
      });
    },
    actions: [{ label: 'Close', value: null }, { label: 'Deploy to devices…', kind: 'primary', value: 'deploy' }],
  });
  if (v === 'deploy') deployAppWizard(a);
}

/** The whole job in one go: app (existing, or approved from Google Play) → group → assign → add devices → sync → watch install. */
async function deployAppWizard(preApp = null) {
  if (!iapps.loaded) { try { iapps.rows = await invoke('all_intune_apps'); iapps.loaded = true; } catch (e) { return toast(String(e), 'error'); } }
  let appMode = preApp ? 'existing' : 'existing', groupMode = 'new', chosenApp = preApp, devices = [], nameTouched = false, ap, gp, dp, running = false;
  const appPicker = (root) => picker(root, {
    placeholder: 'Search Intune apps…',
    browse: true,
    search: async (q) => iapps.rows.filter((x) => !q || `${x.name} ${x.publisher} ${x.packageId}`.toLowerCase().includes(q.toLowerCase())).slice(0, 40),
    option: (x) => `<div class="avatar sm" style="background:var(--accent-soft);color:var(--accent)">${icon('sparkle', 'sm')}</div><div class="name"><b>${esc(x.name)}</b><span>${esc(PLATFORM_LABEL[x.platform] || '')} · ${esc(x.kind)}</span></div>`,
    selected: (x) => `<div class="picked"><div class="gi">${icon('sparkle')}</div><div class="name"><b>${esc(x.name)}</b><span>${esc(PLATFORM_LABEL[x.platform] || '')} · ${esc(x.kind)}${x.targets.length ? ' · assigned to ' + esc(x.targets.map((t) => t.name).join(', ')) : ''}</span></div>
      <button class="btn sm ghost icon" data-clear title="Choose another app">${icon('x', 'sm')}</button></div>`,
    onChange: (x) => { chosenApp = x; suggestName(); },
  });
  let m0;
  const suggestName = () => {
    if (!m0 || nameTouched) return;
    const n = appMode === 'play' ? ($('#dw-play', m0).value.match(/id=([\w.]+)/)?.[1] || $('#dw-play', m0).value.trim()) : chosenApp?.name;
    $('#dw-gname', m0).value = n ? `Intune - ${n} - Required` : '';
  };
  const drawDevices = () => {
    $('#dw-devs', m0).innerHTML = devices.length ? devices.map((d) => `<span class="chip lg">${icon(devIcon(d), 'sm')}${esc(d.deviceName)}<span class="hint">${esc(d.userPrincipalName || '')}</span>
      <button class="x" data-dw-rm="${esc(d.id)}" title="Remove">${icon('x', 'sm')}</button></span>`).join(' ') : '<span class="hint">No devices yet. Search above and pick each phone or computer.</span>';
  };
  const step = (k, st, text) => {
    const el = $(`[data-step="${k}"]`, m0);
    if (!el) return;
    el.className = `dw-step ${st}`;
    el.querySelector('.st').innerHTML = st === 'run' ? '<span class="spinner sm"></span>' : icon(st === 'ok' ? 'check' : st === 'err' ? 'alert' : st === 'skip' ? 'dot' : 'dot', 'sm');
    if (text !== undefined) el.querySelector('.tx').innerHTML = text;
  };
  const run = async () => {
    if (running) return;
    const intent = $('#dw-intent .active', m0).dataset.v;
    const sync = $('#dw-sync', m0).checked;
    if (appMode === 'existing' && !chosenApp) return toast('Choose the app', 'error');
    if (appMode === 'play' && !$('#dw-play', m0).value.trim()) return toast('Paste the Play Store link or package name', 'error');
    if (groupMode === 'existing' && !gp.get()) return toast('Choose the group', 'error');
    if (groupMode === 'new' && !$('#dw-gname', m0).value.trim()) return toast('Name the new group', 'error');
    if (!devices.length && !(await confirmModal({ title: 'No devices chosen', body: 'The app will be assigned to the group, but no devices will be added to it. Continue?', confirm: 'Continue' }))) return;
    running = true;
    m0.dataset.running = '1';
    $('[data-a="1"]', m0).disabled = true;
    $('#dw-form', m0).classList.add('locked');
    $('#dw-run', m0).classList.remove('hidden');
    const steps = [['app', 'App'], ['group', 'Group'], ['assign', 'Assignment'], ['members', 'Devices added to the group'], ['sync', 'Sync'], ['status', 'Install status']];
    $('#dw-steps', m0).innerHTML = steps.map(([k, l]) => `<div class="dw-step" data-step="${k}"><span class="st">${icon('dot', 'sm')}</span><div><b>${l}</b><div class="tx hint"></div></div></div>`).join('');
    const fail = (k, e) => { step(k, 'err', esc(errText(e))); running = false; delete m0.dataset.running; $('[data-a="1"]', m0).disabled = false; $('#dw-form', m0).classList.remove('locked'); };
    // 1. app
    let theApp = chosenApp;
    if (appMode === 'play') {
      step('app', 'run', 'Approving in Managed Google Play…');
      try {
        const r = await addPlayApp($('#dw-play', m0).value, (t) => step('app', 'run', esc(t)));
        theApp = { id: r.app.id, name: r.app.name };
        step('app', 'ok', `${esc(theApp.name)} ${r.already ? 'was already in Intune' : 'approved and synced into Intune'}`);
        loadIntuneApps();
      } catch (e) { return fail('app', e); }
    } else step('app', 'ok', esc(theApp.name));
    // 2. group
    let group = groupMode === 'existing' ? gp.get() : null;
    if (!group && appMode === 'play' && !nameTouched) $('#dw-gname', m0).value = `Intune - ${theApp.name} - Required`;
    if (!group) {
      step('group', 'run', 'Creating the security group…');
      try { group = await invoke('create_security_group', { name: $('#dw-gname', m0).value, description: `Devices that get ${theApp.name} from Intune` }); step('group', 'ok', `Created <b>${esc(group.displayName)}</b>`); } catch (e) { return fail('group', e); }
    } else step('group', 'ok', esc(group.displayName));
    // 3. assign
    step('assign', 'run', `Assigning ${esc(theApp.name)} as ${intent}…`);
    try { step('assign', 'ok', esc(await invokeWithPermission('app_assign', { appId: theApp.id, appName: theApp.name, groupId: group.id, groupName: group.displayName, intent }))); } catch (e) { return fail('assign', e); }
    // 4. members
    let added = [];
    if (devices.length) {
      step('members', 'run', `Adding ${devices.length} device${devices.length === 1 ? '' : 's'}…`);
      try {
        const res = await invoke('add_devices_to_group', { groupId: group.id, deviceIds: devices.map((d) => d.id) });
        added = devices.filter((d) => res.find((r) => r.id === d.id)?.ok);
        const bad = res.filter((r) => !r.ok);
        step('members', bad.length ? (added.length ? 'warn' : 'err') : 'ok', `${added.length} of ${devices.length} added${bad.length ? ': ' + bad.map((b) => esc(b.message)).join('; ') : ''}`);
      } catch (e) { step('members', 'err', esc(e)); }
    } else step('members', 'skip', 'No devices chosen');
    // 5. sync
    if (sync && added.length) {
      step('sync', 'run', 'Asking the devices to check in…');
      const ok = await syncDevices(added.map((d) => d.id));
      step('sync', ok === added.length ? 'ok' : 'warn', `Sync sent to ${ok} of ${added.length}`);
    } else step('sync', 'skip', sync ? 'Nothing to sync' : 'Skipped');
    // 6. watch
    running = false;
    delete m0.dataset.running;
    $('[data-a="1"]', m0).textContent = 'Done';
    if (!added.length) { step('status', 'skip', 'Open the app on the Apps tab to see its install status later.'); return; }
    const started = Date.now();
    const watch = async () => {
      if (!document.body.contains(m0)) return;
      step('status', 'run', 'Checking…');
      let rows = [];
      try { rows = await invoke('app_install_status', { appId: theApp.id }); } catch (e) { step('status', 'warn', esc(e)); }
      const mine = added.map((d) => rows.find((r) => r.deviceId === d.id)).filter(Boolean);
      const done = mine.filter((r) => installBucket(r.state) === 'installed').length;
      const failed = mine.filter((r) => installBucket(r.state) === 'failed').length;
      const finished = done + failed === added.length;
      step('status', finished ? (failed ? 'warn' : 'ok') : 'run', `${done} of ${added.length} installed${failed ? `, ${failed} failed` : ''}${finished ? '' : '. Checking again every 30 seconds while this is open (installs usually take 5 to 20 minutes).'} <button class="btn sm ghost" data-dw-check>Check now</button>`);
      $('#dw-table', m0).innerHTML = statusTable(rows, added);
      if (!finished && Date.now() - started < 30 * 60000) { clearTimeout(m0.watchTimer); m0.watchTimer = setTimeout(watch, 30000); }
    };
    m0.watch = watch;
    setTimeout(watch, 5000);
  };
  await openModal({
    title: 'Deploy an app to devices',
    wide: true,
    body: `<div class="stack" id="dw-form">
      <div class="step-head"><span class="step-num">1</span><h3>App</h3><span class="spacer"></span>
        <div class="seg sm" id="dw-appmode"><button data-v="existing" class="active">Already in Intune</button><button data-v="play">Add from Google Play</button></div></div>
      <div id="dw-app-existing"><div id="dw-app"></div></div>
      <div id="dw-app-play" class="hidden"><input type="text" id="dw-play" placeholder="Play Store link or package name, e.g. https://play.google.com/store/apps/details?id=com.example.app" spellcheck="false" />
        <span class="hint">It's approved in Managed Google Play with the permissions it asks for, then synced into Intune (a few minutes).</span></div>
      <div class="step-head"><span class="step-num">2</span><h3>Group</h3><span class="spacer"></span>
        <div class="seg sm" id="dw-groupmode"><button data-v="new" class="active">Create a new group</button><button data-v="existing">Use an existing group</button></div></div>
      <div id="dw-group-new"><input type="text" id="dw-gname" placeholder="Group name" /></div>
      <div id="dw-group-existing" class="hidden"><div id="dw-group"></div></div>
      <div class="step-head"><span class="step-num">3</span><h3>Devices</h3></div>
      <div id="dw-dev"></div><div id="dw-devs" class="dw-devs"></div>
      <div class="mt-row"><span class="hint">Assign as</span><div class="seg sm" id="dw-intent"><button data-v="required" class="active">Required</button><button data-v="available">Available</button></div>
        <label class="switch" style="margin-left:12px"><input type="checkbox" id="dw-sync" checked /><span class="track"></span>Sync the devices when done</label></div>
      <span class="hint">Required installs automatically. Available only shows the app in Company Portal and only works for groups of users, not devices.</span>
    </div>
    <div id="dw-run" class="hidden"><div id="dw-steps" class="dw-steps"></div><div id="dw-table" style="margin-top:12px"></div></div>`,
    onMount: (m) => {
      m0 = m;
      ap = appPicker($('#dw-app', m));
      if (preApp) ap.set(preApp);
      gp = groupPicker($('#dw-group', m));
      dp = devicePicker($('#dw-dev', m), { onChange: (d) => { if (!d) return; if (!devices.some((x) => x.id === d.id)) devices.push(d); drawDevices(); setTimeout(() => dp.clear(), 0); } });
      drawDevices();
      suggestName();
      const seg = (id, fn) => $(id, m).addEventListener('click', (e) => { const b = e.target.closest('[data-v]'); if (!b || running) return; $$(`${id} button`, m).forEach((x) => x.classList.toggle('active', x === b)); fn(b.dataset.v); });
      seg('#dw-appmode', (v) => { appMode = v; $('#dw-app-existing', m).classList.toggle('hidden', v !== 'existing'); $('#dw-app-play', m).classList.toggle('hidden', v !== 'play'); suggestName(); });
      seg('#dw-groupmode', (v) => { groupMode = v; $('#dw-group-new', m).classList.toggle('hidden', v !== 'new'); $('#dw-group-existing', m).classList.toggle('hidden', v !== 'existing'); });
      seg('#dw-intent', () => {});
      $('#dw-play', m).addEventListener('input', suggestName);
      $('#dw-gname', m).addEventListener('input', () => { nameTouched = true; });
      m.addEventListener('click', (e) => {
        const rm = e.target.closest('[data-dw-rm]');
        if (rm && !running) { devices = devices.filter((d) => d.id !== rm.dataset.dwRm); drawDevices(); }
        if (e.target.closest('[data-dw-check]')) { clearTimeout(m.watchTimer); m.watch?.(); }
      });
    },
    actions: [{ label: 'Close', value: (m) => { clearTimeout(m.watchTimer); return null; } }, { label: 'Deploy', kind: 'primary', value: (m) => { if ($('[data-a="1"]', m).textContent === 'Done') { clearTimeout(m.watchTimer); return null; } run(); return undefined; } }],
  });
  if (iapps.loaded && $('#dev-intuneapps') && !$('#dev-intuneapps').classList.contains('hidden')) loadIntuneApps();
}

/** Group membership view: open any group, or make a new security group. */
async function openGroupModal() {
  let gp;
  const g = await openModal({
    title: 'Open a group',
    body: '<div class="stack"><div id="og-pick"></div><span class="hint">See and change a group\'s members and owners.</span></div>',
    onMount: (m) => { gp = groupPicker($('#og-pick', m), { onChange: (x) => { if (x) { $('[data-a="0"]', m).click(); groupModal(x.id); } } }); },
    actions: [{ label: 'Close', value: null }],
  });
  return g;
}

function initIntuneApps() {
  $('#ia2-filter').addEventListener('input', drawIntuneApps);
  $('#ia2-assigned').addEventListener('change', (e) => { iapps.assigned = e.target.checked; drawIntuneApps(); });
  $('#ia2-plat').addEventListener('click', (e) => { const b = e.target.closest('[data-p]'); if (!b) return; $$('#ia2-plat button').forEach((x) => x.classList.toggle('active', x === b)); iapps.plat = b.dataset.p; drawIntuneApps(); });
  $('#ia2-refresh').addEventListener('click', loadIntuneApps);
  $('#ia2-deploy').addEventListener('click', () => deployAppWizard());
  $('#ia2-play').addEventListener('click', playAddModal);
  $('#ia2-group').addEventListener('click', async () => { const g = await newGroupModal(''); if (g) groupModal(g.id); });
  $('#ia2-table').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-iapp]'); const a = tr && iapps.rows.find((x) => x.id === tr.dataset.iapp); if (a) appDetailModal(a); });
  $('#grp-open').addEventListener('click', openGroupModal);
  $('#grp-new').addEventListener('click', async () => { const g = await newGroupModal(''); if (g) groupModal(g.id); });
}

function initIntune() {
  // compliance
  $('#dc-refresh').addEventListener('click', loadCompliance);
  $('#dc-export').addEventListener('click', exportDevices);
  $('#dc-report').addEventListener('click', deviceReportModal);
  $('#dc-tiles').addEventListener('click', (e) => { const t = e.target.closest('[data-dcf]'); if (t) { dc.filter = t.dataset.dcf; drawComplianceTable(); } });
  $('#dc-table').addEventListener('change', (e) => { if (e.target.id === 'dc-filter') { dc.filter = e.target.value; drawComplianceTable(); } });
  $('#dc-table').addEventListener('input', (e) => {
    if (e.target.id !== 'dc-q') return;
    clearTimeout(dc.timer);
    dc.timer = setTimeout(() => { drawComplianceTable(); const q = $('#dc-q'); q.focus(); q.setSelectionRange(q.value.length, q.value.length); }, 250);
  });
  $('#dc-table').addEventListener('click', (e) => {
    if (e.target.closest('#dc-to-bulk')) {
      const list = dcFiltered();
      $('#db-devices').value = list.map((d) => d.id).join('\n');
      updateBulkDevCount();
      showDevTab('bulk');
      return toast(`${list.length} device${list.length === 1 ? '' : 's'} added. Choose an action and Validate first.`, 'info');
    }
    const tr = e.target.closest('tr[data-dcdev]');
    if (tr) { showDevTab('managed'); selectDevice(tr.dataset.dcdev); }
  });
  // bulk
  $('#db-actions').innerHTML = BULK_DEV_ACTIONS.map((a, i) => `<label class="radio-row ${a.danger ? 'danger' : ''}"><input type="radio" name="db-act" value="${a.id}" ${i === 0 ? 'checked' : ''} />
    <div><b>${esc(a.label)}</b><div class="hint">${esc(a.hint)}</div></div></label>`).join('');
  $('#db-actions').addEventListener('change', () => {
    const act = BULK_DEV_ACTIONS.find((a) => a.id === $('input[name=db-act]:checked')?.value);
    $('#db-run span').textContent = act ? act.label : 'Run action';
    $('#db-run').classList.toggle('primary', !act?.danger);
    $('#db-run').classList.toggle('danger', !!act?.danger);
  });
  $('#db-run span').textContent = BULK_DEV_ACTIONS[0].label;
  $('#db-devices').addEventListener('input', updateBulkDevCount);
  $('#db-clear').addEventListener('click', () => { $('#db-devices').value = ''; updateBulkDevCount(); $('#db-results').innerHTML = ''; });
  $('#db-import').addEventListener('click', async () => {
    const f = await pickFile();
    if (!f) return;
    const { headers, items } = csvObjects(f.text);
    const key = headers.find((h) => /device ?name|serial|^name$|^id$|device ?id/i.test(h)) || headers[0];
    const vals = items.map((r) => r[key]).filter(Boolean);
    $('#db-devices').value = [$('#db-devices').value.trim(), ...vals].filter(Boolean).join('\n');
    updateBulkDevCount();
    toast(`Imported ${vals.length} from column "${key}"`, 'success');
  });
  $('#db-validate').addEventListener('click', () => runBulkDevices(true));
  $('#db-run').addEventListener('click', () => runBulkDevices(false));
  // policies
  $('#pol-filter').addEventListener('input', drawPolicies);
  $('#pol-problems').addEventListener('change', drawPolicies);
  $('#pol-refresh').addEventListener('click', loadPolicies);
  $('#pol-kind').addEventListener('click', (e) => { const b = e.target.closest('[data-k]'); if (!b) return; $$('#pol-kind button').forEach((x) => x.classList.toggle('active', x === b)); pol.kind = b.dataset.k; drawPolicies(); });
  $('#pol-table').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-pol]'); const p = tr && pol.rows.find((x) => x.id === tr.dataset.pol); if (p) policyModal(p); });
  // scripts
  $('#scr-filter').addEventListener('input', drawScripts);
  $('#scr-refresh').addEventListener('click', loadScripts);
  $('#scr-kind').addEventListener('click', (e) => { const b = e.target.closest('[data-k]'); if (!b) return; $$('#scr-kind button').forEach((x) => x.classList.toggle('active', x === b)); scr.kind = b.dataset.k; drawScripts(); });
  $('#scr-table').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-scr]'); const x = tr && scr.rows.find((y) => y.id === tr.dataset.scr); if (x) scriptModal(x); });
}

// ------------------------------------------------------------------ overview
const ov = { loaded: false, data: null };
const SVC_STATUS = {
  serviceOperational: ['success', 'Healthy'], investigating: ['warn', 'Investigating'], restoringService: ['warn', 'Restoring service'],
  verifyingService: ['info', 'Verifying fix'], serviceRestored: ['success', 'Restored'], postIncidentReviewPublished: ['success', 'Review published'],
  serviceDegradation: ['danger', 'Degraded'], serviceInterruption: ['danger', 'Interruption'], extendedRecovery: ['warn', 'Extended recovery'],
  falsePositive: ['success', 'False positive'], investigationSuspended: ['', 'Investigation suspended'], resolved: ['success', 'Resolved'],
  mitigated: ['info', 'Mitigated'], mitigatedExternal: ['info', 'Mitigated'], resolvedExternal: ['success', 'Resolved'], confirmed: ['warn', 'Confirmed'], reported: ['warn', 'Reported'],
};
const svcChip = (s) => { const [c, l] = SVC_STATUS[s] || ['', friendlySetting(s)]; return `<span class="chip ${c}"><span class="d"></span>${esc(l)}</span>`; };
/** Message center and incident posts are HTML; show them as plain text. */
function htmlToText(html) {
  const doc = new DOMParser().parseFromString(String(html || '').replace(/<br\s*\/?>/gi, '\n').replace(/<\/(p|div|li|h\d)>/gi, '\n'), 'text/html');
  return (doc.body.textContent || '').replace(/\n{3,}/g, '\n\n').trim();
}

async function loadOverview() {
  ov.loaded = true;
  $('#ov-title').textContent = app.session?.tenantName ? `${app.session.tenantName}` : 'Overview';
  const spin = '<div class="empty" style="padding:28px"><div class="spinner"></div></div>';
  ['#ov-health', '#ov-licences', '#ov-roles', '#ov-inactive', '#ov-messages'].forEach((s) => ($(s).innerHTML = spin));
  $('#ov-tiles').innerHTML = '';
  const [h, t] = await Promise.allSettled([invoke('service_health'), invoke('tenant_overview')]);
  renderHealth(h.status === 'fulfilled' ? h.value : null, h.reason);
  renderTenant(t.status === 'fulfilled' ? t.value : null, t.reason);
  renderMessages(h.status === 'fulfilled' ? h.value : null);
}

function renderHealth(h, err) {
  const el = $('#ov-health');
  if (!h) { el.innerHTML = `<div class="card card-pad" style="margin-bottom:18px">${emptyState('alert', "Couldn't load service health", String(err))}</div>`; return; }
  const bad = h.services.filter((s) => s.status !== 'serviceOperational');
  const incidents = h.issues.filter((i) => i.classification === 'incident');
  const sorted = [...bad, ...h.services.filter((s) => s.status === 'serviceOperational')];
  el.innerHTML = `<div class="card results" style="margin-bottom:18px">
    <div class="results-head"><h3>Microsoft 365 service health</h3>
      ${bad.length ? `<span class="chip danger"><span class="d"></span>${bad.length} service${bad.length > 1 ? 's' : ''} affected</span>` : '<span class="chip success"><span class="d"></span>All services healthy</span>'}
      ${incidents.length ? `<span class="chip warn">${incidents.length} open incident${incidents.length > 1 ? 's' : ''}</span>` : ''}
      <span class="spacer"></span><button class="btn sm ghost" data-open="https://admin.microsoft.com/#/servicehealth">${icon('external', 'sm')}Admin center</button></div>
    <div class="svc-grid">${sorted.map((s) => `<div class="svc ${s.status === 'serviceOperational' ? '' : 'bad'}"><span>${esc(s.service)}</span>${svcChip(s.status)}</div>`).join('')}</div>
    ${h.issues.length ? `<div class="issue-list">${h.issues.map((i) => `<div class="issue" data-issue="${esc(i.id)}">
        <span class="chip ${i.classification === 'incident' ? 'danger' : 'info'}">${i.classification === 'incident' ? 'Incident' : 'Advisory'}</span>
        <div class="txt"><b>${esc(i.title)}</b><div class="hint">${esc(i.service)}${i.feature ? ' · ' + esc(i.feature) : ''} · ${esc(i.id)} · updated ${esc(ago(i.updated))}</div></div>
        ${svcChip(i.status)}</div>`).join('')}</div>`
      : '<div class="si-note ok">' + icon('check', 'sm') + '<span>No open incidents or advisories.</span></div>'}
  </div>`;
}

async function issueModal(id) {
  try {
    const i = await invoke('service_issue', { id });
    await openModal({
      title: i.title,
      wide: true,
      body: `<div class="stack">
        <div class="chip-row"><span class="chip ${i.classification === 'incident' ? 'danger' : 'info'}">${i.classification === 'incident' ? 'Incident' : 'Advisory'}</span>${svcChip(i.status)}<span class="chip">${esc(i.service)}</span><span class="chip mono">${esc(i.id)}</span></div>
        ${i.impact ? `<p style="margin:0">${esc(i.impact)}</p>` : ''}
        <div class="hint">Started ${esc(fmtDate(i.start))}${i.end ? ` · ended ${esc(fmtDate(i.end))}` : ''}</div>
        <div class="posts">${i.posts.map((p) => `<div class="post"><div class="hint">${esc(fmtDate(p.time))}</div><div class="post-body">${esc(htmlToText(p.content))}</div></div>`).join('')}</div>
      </div>`,
      actions: [{ label: 'Copy for client', value: () => { copy(`${i.title} (${i.id})\nService: ${i.service}\nStatus: ${SVC_STATUS[i.status]?.[1] || i.status}\n\n${i.impact}\n\nLatest update:\n${htmlToText(i.posts[0]?.content)}`); return undefined; } }, { label: 'Close', kind: 'primary', value: null }],
    });
  } catch (e) {
    toast(String(e), 'error');
  }
}

function renderTenant(t, err) {
  if (!t) {
    ['#ov-licences', '#ov-roles', '#ov-inactive'].forEach((s) => ($(s).innerHTML = ''));
    $('#ov-licences').innerHTML = emptyState('alert', "Couldn't load the tenant overview", String(err));
    return;
  }
  ov.data = t;
  const unused = t.licences.reduce((n, l) => n + l.unused, 0);
  const licensedInactive = t.inactive.filter((u) => u.licences && u.enabled !== false).length;
  const ga = t.roles.find((r) => r.name === 'Global Administrator');
  const gaCount = ga ? ga.members.length : 0;
  const sc = t.secureScore;
  const pct = sc && sc.max ? Math.round((sc.current / sc.max) * 100) : null;
  const avgPct = sc && sc.max && sc.average != null ? Math.round((sc.average / sc.max) * 100) : null;
  const tile = (label, value, sub, cls = '') => `<div class="card tile ${cls}"><span class="hint">${label}</span><b>${value}</b><span class="hint">${sub}</span></div>`;
  $('#ov-tiles').innerHTML = [
    tile('Users', t.users ?? '—', t.guests != null ? `${t.guests} guest${t.guests === 1 ? '' : 's'}` : ''),
    tile('Secure Score', pct != null ? `${pct}%` : '—', sc ? `${Math.round(sc.current)} of ${Math.round(sc.max)}${avgPct != null ? ` · average ${avgPct}%` : ''}` : esc(t.secureScoreNote ? 'Not available' : ''), pct != null && pct < 40 ? 'warn' : ''),
    tile('Unused licences', unused, unused ? 'Seats paid for but not assigned' : 'Every seat is in use', unused ? 'warn' : ''),
    tile('Inactive 90+ days', t.inactive.length, licensedInactive ? `${licensedInactive} still licensed` : 'None still licensed', licensedInactive ? 'warn' : ''),
    tile('Global admins', gaCount, gaCount > 4 ? 'Microsoft recommends fewer than 5' : gaCount < 2 ? 'Have at least 2 (break-glass)' : 'Within recommended range', gaCount > 4 || gaCount < 2 ? 'warn' : ''),
  ].join('');

  $('#ov-licences').innerHTML = `<div class="results-head"><h3>Licences</h3><span class="spacer"></span><button class="btn sm ghost" data-goto="licenses">Manage</button></div>
    ${t.licences.length ? `<div class="lic-list">${[...t.licences].sort((a, b) => b.unused - a.unused).map((l) => {
      const pctUsed = l.enabled ? Math.min(100, (l.consumed / l.enabled) * 100) : 100;
      return `<div class="lic-row"><div class="txt"><b>${esc(skuName(l.skuPartNumber))}</b><div class="hint">${l.consumed} of ${l.enabled} assigned${l.status && l.status !== 'Enabled' ? ` · <span class="chip warn">${esc(l.status)}</span>` : ''}</div>
        <span class="mini-bar"><i style="width:${pctUsed}%"></i></span></div>
        ${l.unused ? `<span class="chip warn">${l.unused} unused</span>` : '<span class="chip success">Fully used</span>'}</div>`;
    }).join('')}</div>` : `<div class="card-pad hint">${esc(t.licencesNote || 'No licences')}</div>`}`;

  $('#ov-roles').innerHTML = `<div class="results-head"><h3>Admin roles</h3><span class="hint">Active assignments; PIM-eligible admins aren't shown</span></div>
    ${t.roles.length ? `<div class="lic-list">${t.roles.map((r) => `<div class="role-row"><b>${esc(r.name)} <span class="count">${r.members.length}</span></b>
      <div class="chip-row">${r.members.map((m) => `<span class="chip ${m.userPrincipalName ? 'clickable' : ''}" ${m.userPrincipalName ? `data-user="${esc(m.id)}"` : ''}>${esc(m.displayName)}</span>`).join('')}</div></div>`).join('')}</div>`
      : `<div class="card-pad hint">${esc(t.rolesNote || 'No admin roles assigned')}</div>`}`;

  $('#ov-inactive').innerHTML = `<div class="results-head"><h3>Accounts inactive for 90+ days</h3>
      <span class="hint">Candidates to block, offboard or unlicense. Accounts that have never signed in aren't included.</span></div>
    ${t.inactiveNote ? `<div class="card-pad hint">Not available: ${esc(t.inactiveNote)} (needs Entra ID P1)</div>`
      : t.inactive.length ? `<div class="table-wrap" style="max-height:420px"><table><thead><tr><th>User</th><th>Last sign-in</th><th>Status</th><th>Licences</th></tr></thead><tbody>
        ${t.inactive.map((u) => `<tr class="clickable" data-user="${esc(u.id)}"><td>${esc(u.displayName)}<div class="sub">${esc(u.userPrincipalName)}</div></td>
          <td class="nowrap">${esc(fmtDay(u.lastSignIn))}<div class="sub">${esc(ago(u.lastSignIn))}</div></td>
          <td>${u.enabled === false ? '<span class="chip danger">Blocked</span>' : '<span class="chip">Enabled</span>'}${u.guest ? ' <span class="chip accent">Guest</span>' : ''}</td>
          <td>${u.licences ? `<span class="chip ${u.enabled !== false ? 'warn' : ''}">${u.licences}</span>` : '<span class="sub">None</span>'}</td></tr>`).join('')}
        </tbody></table></div>` : '<div class="si-note ok">' + icon('check', 'sm') + '<span>Everyone has signed in within the last 90 days.</span></div>'}`;
}

function renderMessages(h) {
  const el = $('#ov-messages');
  if (!h) { el.innerHTML = ''; return; }
  el.innerHTML = `<div class="results-head"><h3>Message center</h3><span class="hint">Upcoming changes from Microsoft</span></div>
    ${h.messagesNote ? `<div class="card-pad hint">Not available: ${esc(h.messagesNote)}</div>`
      : h.messages.length ? `<div class="msg-list">${h.messages.map((m) => `<details class="msg-item"><summary>
          <div class="txt"><b>${esc(m.title)}</b><div class="hint">${esc(m.id)} · ${esc((m.services || []).join(', '))} · ${esc(ago(m.updated))}</div></div>
          ${m.major ? '<span class="chip warn">Major change</span>' : ''}${m.actionBy ? `<span class="chip danger">Act by ${esc(fmtDay(m.actionBy))}</span>` : ''}
          <span class="chip">${esc(friendlySetting(m.category))}</span></summary>
          <div class="post-body">${esc(htmlToText(m.body))}</div></details>`).join('')}</div>`
      : '<div class="card-pad hint">No recent messages.</div>'}`;
}

// Users report (access reviews). key: field in the report row; header: CSV column name.
const REPORT_COLUMNS = [
  { key: 'userPrincipalName', header: 'UserPrincipalName', label: 'Username (UPN)', on: true },
  { key: 'status', header: 'Status', label: 'Active, Blocked (sign-in disabled) or Deleted', on: true },
  { key: 'deleted', header: 'DeletedDate', label: 'When it was deleted (deleted accounts only)', date: true },
  { key: 'lastSignIn', header: 'LastSignInDate', label: 'Last sign-in (interactive)', on: true, date: true },
  { key: 'mailboxType', header: 'MailboxType', label: 'Mailbox type (UserMailbox, SharedMailbox…)', on: true, exchange: true },
  { key: 'displayName', header: 'DisplayName', label: 'Display name' },
  { key: 'enabled', header: 'Enabled', label: 'Sign-in enabled' },
  { key: 'userType', header: 'AccountType', label: 'Member or guest' },
  { key: 'licensed', header: 'Licensed', label: 'Has a licence' },
  { key: 'created', header: 'WhenCreated', label: 'Created', date: true },
  { key: 'lastAnySignIn', header: 'LastActivityDate', label: 'Last sign-in incl. background apps', date: true },
  { key: 'synced', header: 'SyncedFromAD', label: 'Synced from Active Directory' },
  { key: 'samAccountName', header: 'SamAccountName', label: 'AD username (synced accounts)' },
];
/** "2026-11-20 14:05" in local time; blank when there's no date. */
function reportDate(v) {
  const d = new Date(v);
  if (!v || isNaN(d) || d.getFullYear() < 1990) return '';
  const p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

async function exportUsersModal() {
  await openModal({
    page: 'users',
    title: 'Users report',
    body: `<div class="stack">
      <span class="hint">Every account in <b>${esc(app.session?.tenantName || 'this tenant')}</b> for access reviews. Only names, dates and status are included.</span>
      <div class="checklist report-cols">${REPORT_COLUMNS.map((c, i) => `<label class="check-row compact">
        <span class="switch"><input type="checkbox" data-col="${i}" ${c.on ? 'checked' : ''} /><span class="track"></span></span>
        <span class="txt"><b>${esc(c.header)}</b><span>${esc(c.label)}${c.exchange ? ' · needs an Exchange admin role' : ''}</span></span></label>`).join('')}</div>
      <label class="switch"><input type="checkbox" id="ur-guests" checked /><span class="track"></span>Include guest accounts</label>
      <label class="switch"><input type="checkbox" id="ur-deleted" /><span class="track"></span>Include deleted accounts (recycle bin, last 30 days)</label>
      <span class="hint">Dates are in your local time. Last sign-in needs Entra ID P1 or P2 and is blank for accounts that have never signed in. Large tenants can take a minute.</span>
      ${formatChooser()}
      <div id="ur-status"></div>
    </div>`,
    onMount: (m) => {
      wireFormatChooser(m);
      const del = $(`[data-col="${REPORT_COLUMNS.findIndex((c) => c.key === 'deleted')}"]`, m);
      $('#ur-deleted', m).addEventListener('change', (e) => { if (e.target.checked) del.checked = true; });
    },
    actions: [
      { label: 'Cancel', value: null },
      {
        label: 'Export', kind: 'primary',
        value: (m) => {
          const cols = $$('[data-col]', m).filter((c) => c.checked).map((c) => REPORT_COLUMNS[+c.dataset.col]);
          if (!cols.length) { toast('Choose at least one column', 'error'); return undefined; }
          runUsersReport(m, cols, $('#ur-guests', m).checked, $('#ur-deleted', m).checked);
          return undefined;
        },
      },
    ],
  });
}

async function runUsersReport(m, cols, guests, deleted = false) {
  const status = $('#ur-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  status.innerHTML = `<div class="picker-msg"><span class="spinner sm"></span>${cols.some((c) => c.exchange) ? 'Reading accounts and mailboxes (Exchange Online may ask you to sign in)…' : 'Reading accounts…'}</div>`;
  try {
    const r = await invoke('users_report', { includeMailboxes: cols.some((c) => c.exchange), includeDeleted: deleted });
    const rows = r.rows.filter((u) => guests || u.userType !== 'Guest');
    const notes = [r.signInNote, r.mailboxNote, r.deletedNote].filter(Boolean);
    const value = (c, u) => {
      const v = u[c.key];
      if (c.date) return reportDate(v);
      if (typeof v === 'boolean') return v ? 'True' : 'False';
      return v ?? '';
    };
    const tenant = slug(app.session?.tenantName || 'tenant');
    const by = (st) => rows.filter((u) => u.status === st).length;
    const saved = await saveReport({
      base: `${tenant}-m365-users-${stamp()}`, title: 'Microsoft 365 users',
      summary: [['Accounts', rows.length], ['Active', by('Active')], ['Blocked', by('Blocked')], ...(deleted ? [['Deleted (recycle bin)', by('Deleted')]] : []),
        ['Guests', rows.filter((u) => u.userType === 'Guest').length]],
      notes,
      sheets: [{ name: 'Users', columns: cols.map((c) => c.header), rows: rows.map((u) => cols.map((c) => value(c, u))), status: cols.map((c, i) => (c.key === 'status' ? i : -1)).filter((i) => i >= 0) }],
    });
    const counts = cols.some((c) => c.exchange) && !r.mailboxNote
      ? ` · ${rows.filter((u) => u.mailboxType === 'UserMailbox').length} user mailboxes, ${rows.filter((u) => u.mailboxType === 'SharedMailbox').length} shared`
      : '';
    status.innerHTML = `${notes.map((n) => `<div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      ${scoreRow([[rows.length, 'Accounts'], [by('Active'), 'Active', 'success'], [by('Blocked'), 'Blocked', by('Blocked') ? 'warn' : ''],
        deleted && [by('Deleted'), 'Deleted'], [rows.filter((u) => u.userType === 'Guest').length, 'Guests']])}
      <div class="alert info">${icon(saved ? 'check' : 'info', 'sm')}<span>${rows.length} accounts${counts}${deleted ? ` · ${rows.filter((u) => u.status === 'Blocked').length} blocked, ${rows.filter((u) => u.status === 'Deleted').length} deleted` : ''}. ${saved ? savedLinks(saved) : 'Not saved; click Export to try again.'}</span></div>`;
  } catch (e) {
    status.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
  }
}

// ------------------------------------------------------------------ app access report
async function appAccessModal() {
  let apps = [];
  const picked = new Set();
  await openModal({
    page: 'apps',
    title: 'App access',
    body: `<div class="stack">
      <span class="hint">Apps that sign in with Entra ID (single sign-on) and who can use them, as a CSV. Choose the apps to include.</span>
      <div class="mt-row"><input type="text" id="aa-filter" placeholder="Filter apps…" spellcheck="false" style="flex:1" />
        <button class="btn sm ghost" id="aa-all">Select shown</button><button class="btn sm ghost" id="aa-none">Clear</button></div>
      <label class="switch"><input type="checkbox" id="aa-ms" /><span class="track"></span>Show Microsoft's own apps</label>
      <div class="checklist" id="aa-list" style="max-height:260px;overflow:auto"><div class="picker-msg"><span class="spinner sm"></span>Reading apps…</div></div>
      <label class="switch"><input type="checkbox" id="aa-expand" checked /><span class="track"></span>List the members of assigned groups</label>
      <label class="switch"><input type="checkbox" id="aa-signins" checked /><span class="track"></span>Add each person's last sign-in (last 30 days; needs Entra ID P1)</label>
      <span class="hint">Apps marked <b>Open to everyone</b> don't require assignment: anyone in the tenant can sign in, so the sign-ins show who actually uses them.</span>
      <div id="aa-status"></div>
    </div>`,
    onMount: (m) => {
      const draw = () => {
        const f = $('#aa-filter', m).value.trim().toLowerCase();
        const ms = $('#aa-ms', m).checked;
        const checked = picked;
        const shown = apps.filter((a) => (ms || !a.microsoft) && (!f || a.displayName.toLowerCase().includes(f)));
        $('#aa-list', m).innerHTML = shown.length ? shown.map((a) => `<label class="check-row compact">
          <span class="switch"><input type="checkbox" data-app="${esc(a.id)}" ${checked.has(a.id) ? 'checked' : ''} /><span class="track"></span></span>
          <span class="txt"><b>${esc(a.displayName)}</b><span>${esc(a.sso)} · ${a.assignmentRequired ? 'Assigned people only' : 'Open to everyone'}${a.enabled ? '' : ' · Sign-in disabled'}</span></span></label>`).join('')
          : '<div class="picker-msg">No apps match.</div>';
      };
      $('#aa-filter', m).addEventListener('input', draw);
      $('#aa-ms', m).addEventListener('change', draw);
      $('#aa-list', m).addEventListener('change', (e) => {
        const c = e.target.closest('[data-app]');
        if (!c) return;
        if (c.checked) picked.add(c.dataset.app);
        else picked.delete(c.dataset.app);
      });
      $('#aa-all', m).addEventListener('click', () => $$('[data-app]', m).forEach((c) => { c.checked = true; picked.add(c.dataset.app); }));
      $('#aa-none', m).addEventListener('click', () => { picked.clear(); $$('[data-app]', m).forEach((c) => { c.checked = false; }); });
      invoke('list_entra_apps').then((list) => { apps = list; draw(); })
        .catch((e) => { $('#aa-list', m).innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`; });
    },
    actions: [
      cancelReport,
      {
        label: 'Export CSV', kind: 'primary',
        value: (m) => {
          const ids = [...picked];
          if (!ids.length) { toast('Choose at least one app', 'error'); return undefined; }
          runAppAccess(m, ids);
          return undefined;
        },
      },
    ],
  });
}
async function runAppAccess(m, ids) {
  const status = $('#aa-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  m.dataset.running = '1';
  const stop = await trackReport('app-access', status, `Reading ${ids.length} app${ids.length === 1 ? '' : 's'}…`);
  try {
    const r = await invoke('app_access_report', { appIds: ids, expandGroups: $('#aa-expand', m).checked, signInDays: $('#aa-signins', m).checked ? 30 : null });
    stop();
    const header = ['App', 'SingleSignOn', 'AssignmentRequired', 'Type', 'Name', 'UserPrincipalName', 'Access', 'Role', 'LastSignIn'];
    const lines = r.rows.map((x) => [x.app, x.sso, x.assignmentRequired ? 'True' : 'False', x.kind, x.name, x.userPrincipalName, x.access, x.role, reportDate(x.lastSignIn)].map(csvCell));
    const tenant = slug(app.session?.tenantName || 'tenant');
    const saved = await saveCsv(`${tenant}-app-access-${stamp()}.csv`, header, lines);
    status.innerHTML = `${(r.notes || []).map((n) => `<div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      <div class="alert info">${icon(saved ? 'check' : 'info', 'sm')}<span>${r.rows.length} rows. ${saved ? savedLinks(saved) : 'Not saved; click Export CSV to try again.'}</span></div>`;
  } catch (e) {
    stop();
    status.innerHTML = String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
    delete m.dataset.running;
  }
}

// ------------------------------------------------------------------ long reports: progress and stop
/** Shows "report-progress" events for `report` in `el` (with a Stop button) until the returned function is called. */
async function trackReport(report, el, first) {
  el.innerHTML = `<div class="picker-msg"><span class="spinner sm"></span><span class="rp-progress">${esc(first)}</span>
    <button class="btn sm ghost" data-stop style="margin-left:auto">Stop</button></div>`;
  $('[data-stop]', el).addEventListener('click', (e) => { e.target.disabled = true; e.target.textContent = 'Stopping…'; invoke('cancel_report'); });
  const stop = await listen('report-progress', (e) => {
    if (e.payload?.report !== report) return;
    const t = $('.rp-progress', el);
    if (t) t.textContent = e.payload.text;
  });
  return stop;
}
/** Modal "Cancel" that also stops a report still running in it. */
const cancelReport = { label: 'Cancel', value: (m) => { if (m.dataset.running) invoke('cancel_report'); return null; } };

// ------------------------------------------------------------------ compliance checks report
const CHECK_COLS = [
  ['deviceName', 'Device name'], ['primaryUser', 'Primary user'], ['primaryUserUpn', 'Primary user UPN'], ['serialNumber', 'Serial number'],
  ['model', 'Model'], ['ownership', 'Ownership'], ['os', 'OS'], ['osVersion', 'OS version'], ['patchLevel', 'Android security patch'], ['compliance', 'Overall compliance'],
  ['updates', 'OS updates'], ['encryption', 'Encryption (BitLocker / FileVault)'], ['protection', 'Endpoint protection'],
  ['password', 'Password complexity'], ['screenlock', 'Screen lock after inactivity'], ['integrity', 'Not jailbroken or rooted'],
  ['encryptedNow', 'Encrypted (reported by device)'],
  ['issues', 'Why not compliant'], ['policies', 'Compliance policies applied (result)'], ['lastCheckIn', 'Last check-in', true],
];
const CHECK_NAMES = { updates: 'OS updates', encryption: 'Encryption', protection: 'Endpoint protection', password: 'Password complexity', screenlock: 'Screen lock', integrity: 'Not jailbroken or rooted' };
const CHECK_SCOPES = {
  byod: ['byod', 'BYOD compliance checks', 'personal computers', 'BYOD computers'],
  personal: ['personal', 'Personal device compliance checks', 'personal devices', 'Personal devices'],
  computers: ['computers', 'Computer compliance checks', 'computers', 'Computers'],
  'corporate-mobile': ['corporate-mobile', 'Corporate phone and tablet compliance checks', 'corporate phones or tablets', 'Corporate phones and tablets'],
  'corporate-android': ['corporate-android', 'Corporate Android compliance checks', 'corporate Android devices', 'Corporate Android devices'],
  'corporate-ios': ['corporate-ios', 'Corporate iPhone and iPad compliance checks', 'corporate iPhones or iPads', 'Corporate iPhones and iPads'],
};
/** The simple report's reason: why it isn't compliant, or what state it's in if Intune gave none. */
function simpleReason(d) {
  const why = d.issues || (d.compliance === 'Not evaluated' ? "Intune hasn't evaluated this device yet" : 'Intune gave no reason');
  return ['Not compliant', 'Not evaluated'].includes(d.compliance) ? why : `${d.compliance}: ${why}`;
}
async function checksReportModal() {
  await openModal({
    page: 'checks',
    title: 'Compliance checks report',
    body: `<div class="stack">
      <span class="hint">Which devices pass or fail each check: <b>OS updates</b>, <b>encryption</b> (BitLocker or FileVault), <b>endpoint protection</b> (Defender, antivirus, firewall), <b>password complexity</b> and <b>screen lock</b>, plus <b>jailbroken or rooted</b> for phones and tablets. Results come from the settings in each device's Intune compliance policies.</span>
      <label class="radio-row"><input type="radio" name="crs" value="byod" checked /><div><b>BYOD computers</b><div class="hint">Personal Windows and Mac devices enrolled in Intune.</div></div></label>
      <label class="radio-row"><input type="radio" name="crs" value="personal" /><div><b>All personal devices</b><div class="hint">Including personal phones and tablets.</div></div></label>
      <label class="radio-row"><input type="radio" name="crs" value="computers" /><div><b>All computers</b><div class="hint">Corporate and personal Windows and Mac devices.</div></div></label>
      <label class="radio-row"><input type="radio" name="crs" value="corporate-mobile" /><div><b>Corporate phones and tablets</b><div class="hint">Company-owned Android, iPhone and iPad devices enrolled in Intune.</div>
        <div class="seg sm" id="cr-os" style="margin-top:8px" hidden><button type="button" data-s="corporate-mobile" class="active">All</button><button type="button" data-s="corporate-android">Android</button><button type="button" data-s="corporate-ios">iPhone and iPad</button></div></div></label>
      <span class="hint">Each check reads <i>Compliant</i>, <i>Not compliant</i> with the reason, <i>Not evaluated yet</i>, or <i>Not checked by policy</i> when the compliance policy that applies to the device doesn't include that setting. OS updates are measured against the policy's minimum OS version (and Android security patch). When Intune doesn't say which setting failed, the device's own OS version and encryption status are used, and anything still unclear reads <i>Unknown</i>.</span>
      <div class="mt-row"><span class="hint">Report</span><div class="seg sm" id="cr-detail"><button data-v="full" class="active">Full</button><button data-v="simple">Simple</button></div>
        <span class="hint" id="cr-detail-hint" hidden>Only the devices that aren't compliant: device, user and why.</span></div>
      ${formatChooser()}
      <div id="cr-status"></div>
    </div>`,
    onMount: (m) => {
      wireFormatChooser(m);
      $('#cr-detail', m).addEventListener('click', (e) => {
        const b = e.target.closest('[data-v]');
        if (!b) return;
        $$('#cr-detail button', m).forEach((x) => x.classList.toggle('active', x === b));
        $('#cr-detail-hint', m).hidden = b.dataset.v !== 'simple';
      });
      const seg = $('#cr-os', m);
      m.addEventListener('change', (e) => { if (e.target.name === 'crs') seg.hidden = e.target.value !== 'corporate-mobile'; });
      seg.addEventListener('click', (e) => {
        const b = e.target.closest('[data-s]');
        if (b) $$('button', seg).forEach((x) => x.classList.toggle('active', x === b));
      });
    },
    actions: [cancelReport, { label: 'Export', kind: 'primary', value: (m) => { runChecksReport(m); return undefined; } }],
  });
}
async function runChecksReport(m) {
  const status = $('#cr-status', m);
  const btn = $('.btn.primary', m);
  const picked = $('input[name=crs]:checked', m)?.value || 'byod';
  const scope = picked === 'corporate-mobile' ? $('#cr-os .active', m)?.dataset.s || picked : picked;
  const simple = $('#cr-detail .active', m)?.dataset.v === 'simple';
  const [scopeFile, scopeTitle, scopeNoun, scopePlural] = CHECK_SCOPES[scope];
  btn.disabled = true;
  m.dataset.running = '1';
  const stop = await trackReport('checks', status, 'Reading devices…');
  try {
    const r = await invoke('compliance_checks_report', { scope });
    stop();
    if (!r.rows.length) {
      status.innerHTML = `<div class="alert warn">${icon('alert', 'sm')}<span>No ${scopeNoun} are enrolled in Intune (${r.total} devices in total). Devices that are only registered with Entra ID, without Intune enrolment, can't be reported on.${scope.startsWith('corporate-') ? (r.notes || []).map((n) => ' ' + esc(n)).join('') : ''}</span></div>`;
      return;
    }
    const value = ([k, , date], d) => (date ? reportDate(d[k]) : d[k] ?? '');
    const tenant = slug(app.session?.tenantName || 'tenant');
    // Phone-only columns are left out when there are no phones, and the other way round.
    const phones = r.rows.filter((d) => d.mobile);
    const onlyPhones = phones.length === r.rows.length;
    const cols = CHECK_COLS.filter(([k]) => (k === 'integrity' ? phones.length : k === 'patchLevel' ? r.rows.some((d) => d.patchLevel) : true))
      .map((c) => (c[0] === 'encryption' && onlyPhones ? ['encryption', 'Encryption'] : c));
    const checkNames = Object.entries(CHECK_NAMES).filter(([k]) => k !== 'integrity' || phones.length);
    const columns = cols.map((c) => c[1]);
    const toneCols = ['compliance', 'updates', 'encryption', 'protection', 'password', 'screenlock', 'integrity', 'encryptedNow'].map((k) => cols.findIndex((c) => c[0] === k)).filter((i) => i >= 0);
    const asRow = (d) => cols.map((c) => value(c, d));
    const tally = (k) => {
      const rows = k === 'integrity' ? phones : r.rows;
      const count = (w) => rows.filter((d) => String(d[k]).startsWith(w)).length;
      const [ok, bad, builtIn] = [count('Compliant'), count('Not compliant'), count('Built in')];
      return { ok, bad, builtIn, other: rows.length - ok - bad - builtIn };
    };
    const passCount = (k) => {
      const t = tally(k);
      return `${t.ok} compliant · ${t.bad} not compliant${t.builtIn ? ` · ${t.builtIn} built in (iPhone and iPad)` : ''} · ${t.other} other`;
    };
    const failing = r.rows.filter((d) => d.compliance !== 'Compliant');
    const compliant = r.rows.length - failing.length;
    // Gaps in what the policies check are for the full report; the simple one is only about what failed.
    const notes = (r.notes || []).filter((n) => !simple || !n.includes("isn't checked"));
    // Compliant only because nothing checks them: no policy for their platform has reported a result.
    const unchecked = r.rows.filter((d) => d.compliance === 'Compliant' && d.noPolicy);
    const names = r.rows.map((d) => d.deviceName);
    const label = (d) => (d.serialNumber && names.filter((n) => n === d.deviceName).length > 1 ? `${d.deviceName} (${d.serialNumber})` : d.deviceName);
    const oldRecords = { name: 'Old records to clean up',
      columns: ['Device', 'Serial number', 'User', 'Old record enrolled', 'Old record last check-in', 'Old record device ID', 'Current record', 'Current user', 'Current record enrolled', 'Current record last check-in', 'Current device ID (keep)'],
      rows: (r.duplicates || []).map((d) => [d.deviceName, d.serialNumber, d.primaryUser || d.primaryUserUpn, reportDate(d.enrolled), reportDate(d.lastCheckIn), d.id, d.currentName, d.currentUser, reportDate(d.currentEnrolled), reportDate(d.currentLastCheckIn), d.currentId]) };
    const saved = await saveReport(simple ? {
      base: `${tenant}-${scopeFile}-not-compliant-${stamp()}`,
      title: `${scopePlural} that aren't compliant`,
      summary: [['Devices checked', r.rows.length], ['Compliant', compliant],
        ...(unchecked.length ? [['Compliant, but with no policy checking them', unchecked.length]] : []), ['Not compliant', failing.length]],
      notes,
      sheets: [{ name: 'Not compliant', columns: ['Device', 'User', "Why it isn't compliant"], rows: failing.map((d) => [label(d), d.primaryUser || d.primaryUserUpn, simpleReason(d)]) },
        { name: 'No policy checking them', columns: ['Device', 'User', 'OS', 'Last check-in'], rows: unchecked.map((d) => [label(d), d.primaryUser || d.primaryUserUpn, d.os, reportDate(d.lastCheckIn)]) }, oldRecords],
    } : {
      base: `${tenant}-${scopeFile}-compliance-checks-${stamp()}`,
      title: scopeTitle,
      summary: [['Devices', r.rows.length], ['Compliant overall', `${compliant} of ${r.rows.length}`],
        ...checkNames.map(([k, label]) => [label, passCount(k)])],
      notes,
      sheets: [
        { name: 'Devices', columns, rows: r.rows.map(asRow), status: toneCols },
        { name: 'Needs attention', columns, rows: failing.map(asRow), status: toneCols },
        oldRecords,
      ],
    });
    const summary = checkNames.map(([k, label]) => {
      const t = tally(k);
      return `<tr><td>${esc(label)}</td><td>${t.ok}</td><td>${t.bad ? `<b class="bad">${t.bad}</b>` : 0}</td><td>${t.other + t.builtIn}${t.builtIn ? ` <span class="sub">(${t.builtIn} built in)</span>` : ''}</td></tr>`;
    }).join('');
    status.innerHTML = `${notes.map((n) => `<div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      ${scoreRow([[r.rows.length, 'Devices'], [r.rows.filter((d) => d.compliance === 'Compliant').length, 'Compliant overall', 'success'],
        [r.rows.filter((d) => d.compliance !== 'Compliant').length, 'Need attention', r.rows.some((d) => d.compliance !== 'Compliant') ? 'danger' : '']])}
      ${simple ? (failing.length ? `<div class="table-wrap" style="max-height:460px;margin-bottom:12px"><table><thead><tr><th>Device</th><th>User</th><th>Why it isn't compliant</th></tr></thead><tbody>
        ${failing.map((d) => `<tr><td><b>${esc(label(d))}</b></td><td>${esc(d.primaryUser || d.primaryUserUpn)}</td><td>${esc(simpleReason(d))}</td></tr>`).join('')}</tbody></table></div>`
        : `<div class="alert info" style="margin-bottom:12px">${icon('check', 'sm')}<span>Every device is compliant.</span></div>`)
      : `<table class="check-summary"><thead><tr><th>Check</th><th>Compliant</th><th>Not compliant</th><th>Other</th></tr></thead><tbody>${summary}</tbody></table>`}
      <div class="alert info">${icon(saved ? 'check' : 'info', 'sm')}<span>${r.rows.length} of ${r.total} devices · ${r.rows.filter((d) => d.compliance === 'Compliant').length} compliant overall. ${saved ? savedLinks(saved) : 'Not saved; click Export to try again.'}</span></div>`;
    if (r.diagnostics) {
      status.insertAdjacentHTML('beforeend', `<div class="mt-row" style="margin-top:8px"><span class="hint">A result looks wrong? Save the raw Intune data behind this report and send it to whoever supports Tenant Toolkit. It has no user names or serial numbers.</span>
        <button class="btn sm ghost" data-diag>${icon('download', 'sm')}Save diagnostics</button></div>`);
      $('[data-diag]', status).addEventListener('click', async () => {
        try {
          const path = await invoke('save_text_file', { fileName: `${tenant}-compliance-diagnostics-${stamp()}.json`, content: JSON.stringify(r.diagnostics, null, 2) });
          if (path) savedToast(path);
        } catch (e) { toast(String(e), 'error'); }
      });
    }
    $('.row', m)?.scrollIntoView({ block: 'end', behavior: 'smooth' });
  } catch (e) {
    stop();
    status.innerHTML = String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
    delete m.dataset.running;
  }
}

// ------------------------------------------------------------------ security posture
const PERMISSION_WHY = {
  'Policy.Read.All': 'read security defaults, Conditional Access policies and partner settings',
  'Policy.ReadWrite.ConditionalAccess': 'create and change Conditional Access policies and security defaults, only when you confirm it',
  'Directory.AccessAsUser.All': 'disable and delete Entra device records as you (your admin role still decides what you can change)',
  'Reports.Read.All': 'read Microsoft 365 usage reports (mailbox and OneDrive sizes)',
  'DeviceManagementApps.ReadWrite.All': 'assign Intune apps to groups (your Intune role still decides what you can change)',
  'DeviceManagementConfiguration.ReadWrite.All': 'approve apps in Managed Google Play for your organisation',
};
/** Asks for an extra Graph permission once, through a browser sign-in. True when approved. */
async function approvePermission(permission) {
  if (!(await confirmModal({
    title: `Approve ${permission}?`,
    body: `Tenant Toolkit needs the <b>${esc(permission)}</b> permission to ${esc(PERMISSION_WHY[permission] || 'do this')}. Your browser opens so you can approve it; an admin only approves it once per tenant.`,
    confirm: 'Open browser',
  }))) return false;
  try {
    toast(await invoke('grant_graph_permission', { permission }), 'success');
    return true;
  } catch (e) {
    toast(String(e), 'error');
    return false;
  }
}
const toneClass = (st) => ({ Good: 'success', Review: 'warn', 'At risk': 'danger' }[st] || '');
async function securityReportModal() {
  await openModal({
    page: 'security',
    title: 'Security posture report',
    body: `<div class="stack">
      <span class="hint">A client-ready summary of <b>${esc(app.session?.tenantName || 'this tenant')}</b>'s identity security: MFA registration and enforcement, admins, legacy authentication, inactive accounts and Secure Score. Sign-in based checks need Entra ID P1 or P2.</span>
      ${formatChooser()}
      <div id="sec-status"></div>
    </div>`,
    onMount: wireFormatChooser,
    actions: [{ label: 'Close', value: null }, { label: 'Create report', kind: 'primary', value: (m) => { runSecurityReport(m); return undefined; } }],
  });
}
async function runSecurityReport(m) {
  const status = $('#sec-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading users, MFA registration, admin roles, policies and 30 days of legacy sign-ins…</div>';
  try {
    const r = await invoke('security_report');
    const tenant = slug(app.session?.tenantName || 'tenant');
    const d = (v) => reportDate(v);
    const saved = await saveReport({
      base: `${tenant}-security-posture-${stamp()}`,
      title: 'Security posture',
      summary: [['Overall', ['At risk', 'Review', 'Good'].map((st) => `${r.findings.filter((f) => f.status === st).length} ${st === 'Review' ? 'to review' : st.toLowerCase()}`).join(' · ')],
        ...r.findings.map((f) => [f.area, `${f.status}: ${f.detail}`])],
      notes: r.notes,
      sheets: [
        { name: 'Findings', columns: ['Area', 'Result', 'Detail'], rows: r.findings.map((f) => [f.area, f.status, f.detail]), status: [1] },
        { name: 'Admins', columns: ['Name', 'UPN', 'Roles', 'MFA', 'Sign-in'], rows: r.admins.map((a) => [a.displayName, a.userPrincipalName, a.roles, a.mfa, a.enabled ? 'Enabled' : 'Blocked']), status: [3] },
        { name: 'MFA not registered', columns: ['Name', 'UPN', 'Methods registered', 'Last sign-in'], rows: r.notRegistered.map((u) => [u.displayName, u.userPrincipalName, u.methods || 'None', d(u.lastSignIn)]) },
        { name: 'Legacy sign-ins', columns: ['UPN', 'Client', 'Succeeded', 'Failed', 'Last seen'], rows: r.legacy.map((x) => [x.userPrincipalName, x.client, x.succeeded, x.failed, d(x.lastSeen)]) },
        { name: 'Conditional Access', columns: ['Policy', 'State', 'What it does'], rows: r.conditionalAccess.map((p) => [p.name, p.state, p.summary]) },
        { name: 'Inactive guests', columns: ['Name', 'UPN', 'Last sign-in', 'Created'], rows: r.inactiveGuests.map((u) => [u.displayName, u.userPrincipalName, d(u.lastSignIn) || 'Never', d(u.created)]) },
        { name: 'Inactive licensed users', columns: ['Name', 'UPN', 'Last sign-in', 'Created'], rows: r.inactiveMembers.map((u) => [u.displayName, u.userPrincipalName, d(u.lastSignIn) || 'Never', d(u.created)]) },
      ],
    });
    const otherNotes = r.notes.filter((n) => !n.includes('Policy.Read.All'));
    const cnt = (st) => r.findings.filter((f) => f.status === st).length;
    const unchecked = r.findings.length - cnt('At risk') - cnt('Review') - cnt('Good');
    status.innerHTML = `${scoreRow([[cnt('At risk'), 'At risk', cnt('At risk') ? 'danger' : ''], [cnt('Review'), 'To review', cnt('Review') ? 'warn' : ''],
        [cnt('Good'), 'Good', 'success'], unchecked && [unchecked, "Couldn't check", '']])}${(r.needs || []).map((p) => `<div class="alert warn" style="margin:0 0 8px">${icon('shield', 'sm')}<span>Security defaults and Conditional Access weren't checked: they need the <b>${esc(p)}</b> permission.</span>
        <button class="btn sm" data-grant="${esc(p)}">Approve and run again</button></div>`).join('')}
      ${otherNotes.map((n) => `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      <table class="check-summary"><thead><tr><th>Area</th><th>Result</th><th>Detail</th></tr></thead><tbody>
      ${r.findings.map((f) => `<tr><td><b>${esc(f.area)}</b></td><td><span class="chip ${toneClass(f.status)}">${esc(f.status)}</span></td><td>${esc(f.detail)}</td></tr>`).join('')}</tbody></table>
      <div class="alert info">${icon(saved ? 'check' : 'info', 'sm')}<span>${saved ? savedLinks(saved) : 'Not saved; click Create report to try again.'}</span></div>`;
    $$('[data-grant]', status).forEach((b) => b.addEventListener('click', async () => {
      if (await approvePermission(b.dataset.grant)) runSecurityReport(m);
    }));
  } catch (e) {
    status.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
  }
}

// ------------------------------------------------------------------ external forwarding
const fwd = { r: null };
async function forwardingReportModal() {
  await openModal({
    page: 'forwarding',
    title: 'External forwarding',
    body: `<div class="stack">
      <span class="hint">Mailboxes in <b>${esc(app.session?.tenantName || 'this tenant')}</b> that forward email outside the organisation, and inbox rules that forward, redirect or hide mail. Forwarding to an outside address is one of the most common signs that an account has been taken over. Needs an Exchange admin role.</span>
      <label class="switch"><input type="checkbox" id="fw-rules" checked /><span class="track"></span>Check every mailbox's inbox rules (about a minute per 100 mailboxes)</label>
      <label class="switch"><input type="checkbox" id="fw-internal" /><span class="track"></span>Also list forwarding inside the organisation</label>
      ${formatChooser()}
      <div id="fw-status"></div>
    </div>`,
    onMount: (m) => {
      wireFormatChooser(m);
      $('#fw-status', m).addEventListener('click', (e) => {
        const b = e.target.closest('[data-fw]');
        if (b) fwdAction(m, +b.dataset.fw);
        if (e.target.closest('[data-fw-save]')) saveForwarding();
      });
    },
    actions: [{ label: 'Run check', kind: 'primary', value: (m) => { runForwarding(m); return undefined; } }],
  });
}
async function runForwarding(m) {
  const status = $('#fw-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  m.dataset.running = '1';
  const stop = await trackReport('forwarding', status, 'Reading mailboxes (Exchange Online may ask you to sign in)…');
  try {
    fwd.r = await invoke('forwarding_report', { rules: $('#fw-rules', m).checked, internal: $('#fw-internal', m).checked });
    stop();
    drawForwarding(m);
    await saveForwarding();
  } catch (e) {
    stop();
    status.innerHTML = String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
    delete m.dataset.running;
  }
}
const fwdWhat = (x) => (x.kind === 'Inbox rule' ? `Inbox rule "${x.rule}"` : x.keepCopy ? 'Mailbox forwarding (keeps a copy)' : 'Mailbox forwarding (no copy kept)');
function drawForwarding(m) {
  const r = fwd.r;
  const live = r.rows.filter((x) => !x.off && x.enabled !== false);
  const mbxOut = live.filter((x) => x.external && x.kind !== 'Inbox rule').length;
  const rulesOut = live.filter((x) => x.external && x.kind === 'Inbox rule').length;
  const suspicious = live.filter((x) => !x.external && x.flags.length).length;
  const policy = r.externalAllowed
    ? `<div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span><b>External forwarding is allowed</b> by the outbound spam policy, so forwards to outside addresses are being delivered.</span></div>`
    : `<div class="alert info" style="margin:0 0 8px">${icon('shield', 'sm')}<span>The outbound spam policy <b>blocks automatic forwarding</b> to outside addresses, so these forwards are probably failing. Each one still means someone set it up, which is worth checking.</span></div>`;
  const row = (x, i) => {
    const action = x.off ? '<span class="chip success">Turned off</span>'
      : x.enabled === false ? '<span class="chip">Rule off</span>'
        : `<button class="btn sm danger-soft" data-fw="${i}">${x.kind === 'Inbox rule' ? 'Turn off rule' : 'Turn off'}</button>`;
    return `<tr><td><b>${esc(x.mailbox)}</b><div class="sub">${esc(x.address || x.upn)}${x.type === 'Shared' ? ' · shared' : ''}</div></td>
      <td>${esc(fwdWhat(x))}</td>
      <td>${esc(x.to) || '<span class="sub">—</span>'}${x.external ? ' <span class="chip danger">Outside</span>' : ''}</td>
      <td>${x.flags.map((f) => `<span class="chip ${/outside|deletes|marks/i.test(f) ? 'danger' : 'warn'}">${esc(f)}</span>`).join(' ')}</td>
      <td class="nowrap" style="text-align:right">${action}</td></tr>`;
  };
  $('#fw-status', m).innerHTML = `${policy}${r.notes.filter((n) => !/spam polic/i.test(n) || !r.externalAllowed).map((n) => `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>${esc(n)}</span></div>`).join('')}
    ${scoreRow([[r.mailboxes, 'Mailboxes checked'], [mbxOut, 'Forward outside', mbxOut ? 'danger' : 'success'], r.rulesChecked && [rulesOut, 'Rules sending outside', rulesOut ? 'danger' : 'success'],
      r.rulesChecked && [suspicious, 'Other suspicious rules', suspicious ? 'warn' : '']])}
    ${r.rows.length ? `<div class="table-wrap"><table><thead><tr><th>Mailbox</th><th>What</th><th>Sends to</th><th>Warnings</th><th></th></tr></thead>
      <tbody>${r.rows.map(row).join('')}</tbody></table></div>`
      : `<div class="alert info">${icon('check', 'sm')}<span>Nothing forwards mail outside the organisation${r.rulesChecked ? ', and no inbox rules look suspicious' : ''}.</span></div>`}
    <div class="mt-row" style="margin-top:12px"><span class="hint fw-saved"></span><span class="spacer"></span><button class="btn sm" data-fw-save>${icon('download', 'sm')}Export</button></div>`;
}
async function fwdAction(m, i) {
  const x = fwd.r.rows[i];
  const rule = x.kind === 'Inbox rule';
  if (!(await confirmModal({
    title: rule ? `Turn off the rule "${x.rule}"?` : `Turn off forwarding for ${x.mailbox}?`,
    body: rule ? `The rule stays in ${esc(x.mailbox)}'s mailbox but stops running. You can turn it back on from their mailbox page.`
      : `Mail to ${esc(x.mailbox)} stops going to ${esc(x.to)}${x.keepCopy ? '' : ' and is delivered to their own mailbox instead'}. If this looks like a compromised account, also reset their password and sign them out everywhere.`,
    confirm: 'Turn off',
  }))) return;
  try {
    if (rule) {
      await invoke('inbox_rule_action', { identity: x.upn, ruleId: x.ruleId, action: 'disable', name: x.rule });
      x.enabled = false;
    } else {
      await invoke('set_forwarding', { identity: x.upn, to: '', keepCopy: false });
      x.off = true;
    }
    toast(rule ? `Turned off "${x.rule}"` : `Forwarding turned off for ${x.mailbox}`, 'success');
    drawForwarding(m);
  } catch (e) {
    toast(String(e), 'error');
  }
}
async function saveForwarding() {
  const r = fwd.r;
  if (!r) return;
  const tenant = slug(app.session?.tenantName || 'tenant');
  const out = r.rows.filter((x) => x.external);
  const saved = await saveReport({
    base: `${tenant}-external-forwarding-${stamp()}`,
    title: 'External forwarding',
    summary: [['Mailboxes checked', r.mailboxes], ['Mailboxes forwarding outside', out.filter((x) => x.kind !== 'Inbox rule').length],
      ...(r.rulesChecked ? [['Inbox rules sending outside', out.filter((x) => x.kind === 'Inbox rule').length], ['Other suspicious rules', r.rows.filter((x) => !x.external && x.flags.length).length]] : [['Inbox rules', 'Not checked']]),
      ['Outbound policy', r.externalAllowed ? 'External forwarding allowed' : 'Good: external forwarding blocked']],
    notes: r.notes,
    sheets: [{
      name: 'Findings',
      columns: ['Mailbox', 'Address', 'Type', 'What', 'Sends to', 'Destination', 'Warnings', 'State'],
      rows: r.rows.map((x) => [x.mailbox, x.address || x.upn, x.type, fwdWhat(x), x.to, x.external ? 'External' : 'Internal', x.flags.join('; '),
        x.off ? 'Turned off' : x.enabled === false ? 'Rule turned off' : 'Active']),
      status: [5],
    }],
  });
  const el = $('.report-page .fw-saved');
  if (saved && el) el.innerHTML = savedLinks(saved);
}

// ------------------------------------------------------------------ device lifecycle
const LC_COLS = [
  ['deviceName', 'Device name'], ['primaryUser', 'Primary user'], ['serialNumber', 'Serial number'], ['manufacturer', 'Manufacturer'], ['model', 'Model'],
  ['os', 'OS'], ['edition', 'Edition'], ['support', 'OS support'], ['detail', 'Detail'], ['supportEnds', 'Support ends'], ['action', 'What to do'],
  ['enrolled', 'Enrolled', true], ['ageYears', 'Age in years (from enrolment)'], ['age', 'Hardware age'], ['lastCheckIn', 'Last check-in', true], ['ownership', 'Ownership'],
];
const lcTone = (st) => ({ 'Not supported': 'danger', 'Ends soon': 'warn', 'Update needed': 'warn', Supported: 'success', Replace: 'danger', 'Plan replacement': 'warn', OK: 'success' }[st] || '');
async function lifecycleReportModal() {
  await openModal({
    page: 'lifecycle',
    title: 'Device lifecycle',
    body: `<div class="stack">
      <span class="hint">Every Windows and Mac computer in Intune against its support dates, to plan upgrades and replacements with the client:
        <b>Windows 10</b> (support ended 14 Oct 2025), Windows 11 versions past or near their end of support (Enterprise and Education get a year longer than Home and Pro),
        Macs behind the latest macOS, <b>Intel Macs</b> (macOS 26 is the last version they can run), and <b>hardware age</b> from the enrolment date (4+ years: plan a replacement; 5+: replace).</span>
      <span class="hint">Age is counted from when the device was enrolled in Intune, which is usually close to when it was bought. A device that was reset and enrolled again looks younger than it is.</span>
      ${formatChooser()}
      <div id="lc-status"></div>
    </div>`,
    onMount: wireFormatChooser,
    actions: [{ label: 'Create report', kind: 'primary', value: (m) => { runLifecycle(m); return undefined; } }],
  });
}
async function runLifecycle(m) {
  const status = $('#lc-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading devices…</div>';
  try {
    const r = await invoke('device_lifecycle_report');
    const n = (f) => r.rows.filter(f).length;
    const by = (st) => n((d) => d.support === st);
    const value = ([k, , date], d) => (date ? reportDate(d[k]) : d[k] ?? '');
    const asRow = (d) => LC_COLS.map((c) => value(c, d));
    const columns = LC_COLS.map((c) => c[1]);
    const toneCols = ['support', 'age'].map((k) => LC_COLS.findIndex((c) => c[0] === k));
    const needs = (d) => d.support !== 'Supported' || (d.age && d.age !== 'OK');
    const tenant = slug(app.session?.tenantName || 'tenant');
    const saved = await saveReport({
      base: `${tenant}-device-lifecycle-${stamp()}`,
      title: 'Device lifecycle',
      summary: [['Computers', r.rows.length], ['OS not supported', by('Not supported')], ['OS support ends within 6 months', by('Ends soon')], ['OS update needed', by('Update needed')],
        ['OS supported', by('Supported')], ['Hardware 5+ years old (replace)', n((d) => d.age === 'Replace')], ['Hardware 4-5 years old (plan replacement)', n((d) => d.age === 'Plan replacement')],
        ['Latest versions', `Windows 11 ${r.latestWindows}, macOS ${r.latestMacos}`]],
      notes: ['Hardware age is counted from the Intune enrolment date, which is usually close to the purchase date.'],
      sheets: [
        { name: 'Needs action', columns, rows: r.rows.filter(needs).map(asRow), status: toneCols },
        { name: 'All computers', columns, rows: r.rows.map(asRow), status: toneCols },
      ],
    });
    const shown = r.rows.filter(needs);
    status.innerHTML = `${scoreRow([[r.rows.length, 'Computers'], [by('Not supported'), 'OS not supported', by('Not supported') ? 'danger' : 'success'], [by('Ends soon'), 'Support ends soon', by('Ends soon') ? 'warn' : ''],
      [by('Update needed'), 'Update needed', by('Update needed') ? 'warn' : ''], [n((d) => d.age === 'Replace' || d.age === 'Plan replacement'), '4+ years old', n((d) => d.age === 'Replace') ? 'danger' : '']])}
      ${shown.length ? `<div class="table-wrap" style="max-height:520px"><table><thead><tr><th>Device</th><th>OS</th><th>Support</th><th>What to do</th><th>Age</th></tr></thead><tbody>
        ${shown.slice(0, 300).map((d) => `<tr><td><b>${esc(d.deviceName)}</b><div class="sub">${esc(d.primaryUser || 'No primary user')}${d.model ? ` · ${esc(d.model)}` : ''}</div></td>
          <td>${esc(d.os)}${d.edition ? `<div class="sub">${esc(d.edition)}</div>` : ''}</td>
          <td><span class="chip ${lcTone(d.support)}">${esc(d.support)}</span><div class="sub">${esc(d.detail)}</div></td>
          <td>${esc(d.action) || '<span class="sub">—</span>'}</td>
          <td class="nowrap">${d.ageYears != null ? `${d.ageYears} yrs` : '<span class="sub">—</span>'}${d.age && d.age !== 'OK' ? `<div><span class="chip ${lcTone(d.age)}">${esc(d.age)}</span></div>` : ''}</td></tr>`).join('')}
      </tbody></table></div>${shown.length > 300 ? `<div class="hint" style="margin-top:6px">Showing 300 of ${shown.length}; the export has them all.</div>` : ''}`
      : `<div class="alert info">${icon('check', 'sm')}<span>Every computer is on a supported version and under 4 years old.</span></div>`}
      <div class="alert info" style="margin-top:12px">${icon(saved ? 'check' : 'info', 'sm')}<span>${r.rows.length} computers of ${r.total} devices. ${saved ? savedLinks(saved) : 'Not saved; click Create report to try again.'}</span></div>`;
  } catch (e) {
    status.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
  }
}

// ------------------------------------------------------------------ storage
const stg = { r: null };
async function storageReportModal() {
  await openModal({
    page: 'storage',
    title: 'Mailbox and OneDrive storage',
    body: `<div class="stack">
      <span class="hint">The largest mailboxes and OneDrives in <b>${esc(app.session?.tenantName || 'this tenant')}</b>: which are nearly full (90%+) or filling up (75%+), and big mailboxes without an online archive. From Microsoft 365's usage reports, which need the <b>Reports.Read.All</b> permission and a role such as Reports Reader or Global Reader.</span>
      ${formatChooser()}
      <div id="st-status2"></div>
    </div>`,
    onMount: (m) => {
      wireFormatChooser(m);
      $('#st-status2', m).addEventListener('click', (e) => {
        const b = e.target.closest('[data-archive]');
        if (b) enableArchiveFrom(m, +b.dataset.archive);
        if (e.target.closest('[data-st-save]')) saveStorage();
      });
    },
    actions: [{ label: 'Create report', kind: 'primary', value: (m) => { runStorage(m); return undefined; } }],
  });
}
async function runStorage(m) {
  const status = $('#st-status2', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading mailbox and OneDrive usage…</div>';
  try {
    try {
      stg.r = await invoke('storage_report');
    } catch (e) {
      if (!String(e).startsWith('NEEDS_PERMISSION:')) throw e;
      status.innerHTML = '';
      if (!(await approvePermission(String(e).split(':')[1]))) return;
      status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Reading mailbox and OneDrive usage…</div>';
      stg.r = await invoke('storage_report');
    }
    drawStorage(m);
    await saveStorage();
  } catch (e) {
    status.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
  }
}
const pctText = (p) => (p == null ? '' : `${p}%`);
const stTone = (st) => ({ 'Nearly full': 'danger', 'Filling up': 'warn' }[st] || '');
function drawStorage(m) {
  const r = stg.r;
  const mAttn = r.mailboxes.filter((x) => x.status !== 'OK' || x.advice);
  const oAttn = r.onedrives.filter((x) => x.status !== 'OK');
  const n = (list, st) => list.filter((x) => x.status === st).length;
  const bar = (p) => (p == null ? '' : `<div class="mini-bar ${p >= 90 ? 'bad' : p >= 75 ? 'warn' : ''}"><i style="width:${Math.min(100, p)}%"></i></div>`);
  const mRow = (x) => `<tr><td><b>${esc(x.name)}</b><div class="sub">${esc(x.upn)}${x.type && x.type !== 'User' ? ` · ${esc(x.type)}` : ''}</div></td>
    <td class="nowrap">${esc(gb(x.usedBytes))}${x.quotaBytes ? ` of ${esc(gb(x.quotaBytes))}` : ''}${bar(x.percent)}</td>
    <td>${x.status !== 'OK' ? `<span class="chip ${stTone(x.status)}">${esc(x.status)}</span>` : ''} ${x.hasArchive ? '<span class="chip">Archive on</span>' : '<span class="chip warn">No archive</span>'}</td>
    <td>${esc(x.advice)}</td>
    <td class="nowrap" style="text-align:right">${x.archiveDone ? '<span class="chip success">Archive turned on</span>' : !x.hasArchive && x.advice ? `<button class="btn sm" data-archive="${r.mailboxes.indexOf(x)}">Turn on archive</button>` : ''}</td></tr>`;
  const oRow = (x) => `<tr><td><b>${esc(x.name)}</b><div class="sub">${esc(x.upn)}</div></td>
    <td class="nowrap">${esc(gb(x.usedBytes))}${x.allocatedBytes ? ` of ${esc(gb(x.allocatedBytes))}` : ''}${bar(x.percent)}</td>
    <td><span class="chip ${stTone(x.status)}">${esc(x.status)}</span></td><td class="nowrap">${esc(Number(x.files || 0).toLocaleString())} files</td></tr>`;
  $('#st-status2', m).innerHTML = `${r.notes.map((t) => `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>${esc(t)}</span></div>`).join('')}
    ${scoreRow([[r.mailboxes.length, 'Mailboxes'], [n(r.mailboxes, 'Nearly full'), 'Mailboxes nearly full', n(r.mailboxes, 'Nearly full') ? 'danger' : 'success'],
      [n(r.mailboxes, 'Filling up'), 'Filling up', n(r.mailboxes, 'Filling up') ? 'warn' : ''], [r.mailboxes.filter((x) => x.advice === 'Turn on the online archive').length, 'Need an archive', ''],
      [n(r.onedrives, 'Nearly full') + n(r.onedrives, 'Filling up'), 'OneDrives 75%+ full', n(r.onedrives, 'Nearly full') ? 'danger' : '']])}
    <h4 class="sec-title">Mailboxes needing attention</h4>
    ${mAttn.length ? `<div class="table-wrap" style="max-height:420px"><table><thead><tr><th>Mailbox</th><th>Used</th><th>State</th><th>Suggestion</th><th></th></tr></thead><tbody>${mAttn.map(mRow).join('')}</tbody></table></div>`
      : `<div class="hint">None: every mailbox is under 75% of its quota, and the ones over half full have an archive.</div>`}
    <h4 class="sec-title">OneDrives 75% or more full</h4>
    ${oAttn.length ? `<div class="table-wrap" style="max-height:320px"><table><thead><tr><th>Owner</th><th>Used</th><th>State</th><th>Files</th></tr></thead><tbody>${oAttn.map(oRow).join('')}</tbody></table></div>`
      : '<div class="hint">None.</div>'}
    <h4 class="sec-title">Largest mailboxes</h4>
    <div class="table-wrap" style="max-height:320px"><table><thead><tr><th>Mailbox</th><th>Used</th><th>State</th><th>Suggestion</th><th></th></tr></thead><tbody>
      ${[...r.mailboxes].sort((a, b) => b.usedBytes - a.usedBytes).slice(0, 10).map(mRow).join('')}</tbody></table></div>
    <div class="mt-row" style="margin-top:12px"><span class="hint st-saved"></span><span class="spacer"></span><button class="btn sm" data-st-save>${icon('download', 'sm')}Export</button></div>`;
}
async function enableArchiveFrom(m, i) {
  const x = stg.r.mailboxes[i];
  if (!(await confirmModal({ title: `Turn on the archive for ${x.name}?`, body: 'The online archive is created now, and the retention policy starts moving older mail into it over the next few days. Outlook shows it as "Online Archive".', confirm: 'Turn on archive' }))) return;
  try {
    toast(await invoke('mailbox_storage_action', { identity: x.upn, action: 'enableArchive', quotaGb: null }), 'success');
    x.archiveDone = true;
    drawStorage(m);
  } catch (e) {
    toast(String(e), 'error');
  }
}
async function saveStorage() {
  const r = stg.r;
  if (!r) return;
  const tenant = slug(app.session?.tenantName || 'tenant');
  const gbN = (b) => (b ? Math.round((b / 1073741824) * 100) / 100 : null);
  const saved = await saveReport({
    base: `${tenant}-storage-${stamp()}`,
    title: 'Mailbox and OneDrive storage',
    summary: [['Mailboxes', r.mailboxes.length], ['Mailboxes nearly full (90%+)', r.mailboxes.filter((x) => x.status === 'Nearly full').length],
      ['Mailboxes filling up (75%+)', r.mailboxes.filter((x) => x.status === 'Filling up').length],
      ['Over half full without an archive', r.mailboxes.filter((x) => x.advice === 'Turn on the online archive').length],
      ['OneDrives', r.onedrives.length], ['OneDrives 75%+ full', r.onedrives.filter((x) => x.status !== 'OK').length]],
    notes: r.notes,
    sheets: [
      { name: 'Mailboxes', columns: ['Name', 'UPN', 'Type', 'Used (GB)', 'Quota (GB)', '% of quota', 'State', 'Archive', 'Items', 'Last activity', 'Suggestion'],
        rows: r.mailboxes.map((x) => [x.name, x.upn, x.type, gbN(x.usedBytes), gbN(x.quotaBytes), x.percent, x.status, x.hasArchive || x.archiveDone ? 'Yes' : 'No', x.items, x.lastActivity, x.advice]), status: [6] },
      { name: 'OneDrive', columns: ['Owner', 'UPN', 'Used (GB)', 'Allocated (GB)', '% used', 'State', 'Files', 'Last activity', 'URL'],
        rows: r.onedrives.map((x) => [x.name, x.upn, gbN(x.usedBytes), gbN(x.allocatedBytes), x.percent, x.status, x.files, x.lastActivity, x.url]), status: [5] },
    ],
  });
  const el = $('.report-page .st-saved');
  if (saved && el) el.innerHTML = savedLinks(saved);
}

// ------------------------------------------------------------------ Defender vulnerabilities
const sevTone = (s) => ({ Critical: 'danger', High: 'danger', Medium: 'warn', Low: '' }[s] || '');
async function defenderReportModal() {
  await openModal({
    page: 'defender',
    title: 'Defender vulnerabilities',
    body: `<div class="stack">
      <span class="hint">Vulnerabilities that Microsoft Defender for Business (or Defender for Endpoint) has found on <b>${esc(app.session?.tenantName || 'this tenant')}</b>'s onboarded devices: each one's severity, CVSS score, whether an exploit is known, the affected software and devices, when it was first seen, and the update that fixes it. Fixes from the last 14 days are listed too.</span>
      <span class="hint">It uses the Defender for Endpoint API, so the first run opens a browser sign-in for it. Your account needs a role that can see vulnerability data, such as Security Reader, Security Administrator or Global Reader.</span>
      <div class="mt-row"><span class="hint">Count as new if first seen in the last</span><div class="seg sm" id="dv-days">
        <button data-d="30">30 days</button><button data-d="90" class="active">3 months</button><button data-d="180">6 months</button></div></div>
      ${formatChooser()}
      <div id="dv-status"></div>
    </div>`,
    onMount: (m) => {
      wireFormatChooser(m);
      $('#dv-days', m).addEventListener('click', (e) => {
        const b = e.target.closest('[data-d]');
        if (b) $$('#dv-days button', m).forEach((x) => x.classList.toggle('active', x === b));
      });
      $('#dv-status', m).addEventListener('click', (e) => {
        const c = e.target.closest('[data-cve]');
        if (c) e.preventDefault();
        if (c) invoke('open_url', { url: `https://nvd.nist.gov/vuln/detail/${encodeURIComponent(c.dataset.cve)}` }).catch((err) => toast(String(err), 'error'));
      });
    },
    actions: [{ label: 'Create report', kind: 'primary', value: (m) => { runDefenderReport(m); return undefined; } }],
  });
}
async function runDefenderReport(m) {
  const status = $('#dv-status', m);
  const btn = $('.btn.primary', m);
  const days = +($('#dv-days .active', m)?.dataset.d || 90);
  btn.disabled = true;
  m.dataset.running = '1';
  const stop = await trackReport('defender', status, 'Signing in to the Defender API…');
  try {
    const r = await invoke('defender_vulnerability_report', { days });
    stop();
    const period = days === 90 ? '3 months' : days === 180 ? '6 months' : `${days} days`;
    const cv = (sev) => r.cves.filter((c) => c.severity === sev);
    const serious = r.cves.filter((c) => c.severity === 'Critical' || c.severity === 'High');
    const exploited = r.cves.filter((c) => c.exploit !== 'No known exploit' && c.exploit !== 'Unknown');
    const devSerious = r.devices.filter((d) => d.critical + d.high > 0);
    const newSerious = serious.filter((c) => c.new);
    const oldSerious = serious.filter((c) => c.firstSeen && !c.new);
    const actions = r.actions || [];
    const seriousActions = actions.filter((a) => a.critical + a.high > 0);
    const actRow = (a) => [a.software, a.fix, a.critical, a.high, a.medium, a.low, a.cves, a.exploitable, a.cvss || '', a.deviceCount, a.devices, d(a.oldest)];
    const tenant = slug(app.session?.tenantName || 'tenant');
    const d = (v) => reportDate(v);
    const cveRow = (c) => [c.cveId, c.severity, c.cvss || '', c.exploit, c.software, c.deviceCount, c.devices, d(c.firstSeen), c.new ? 'Yes' : 'No', c.update];
    const cveCols = ['CVE', 'Severity', 'CVSS', 'Exploit', 'Software', 'Devices affected', 'Device names', 'First seen', `New (last ${period})`, 'Fix'];
    // What a client should take from it, ahead of the notes on how to read it.
    const biggest = [...seriousActions].sort((a, b) => (b.critical + b.high) - (a.critical + a.high)).slice(0, 6);
    const inBiggest = serious.filter((c) => c.software.split(', ').some((s) => biggest.some((a) => a.software === s))).length;
    const seriousExploited = serious.filter((c) => exploited.includes(c));
    const key = serious.length ? [
      `Where to start: ${biggest.map((a) => a.software).join(', ')} account for ${inBiggest} of the ${serious.length} critical and high vulnerabilities (${Math.round((inBiggest / serious.length) * 100)}%). The What to fix sheet lists the action for each product.`,
      ...(seriousExploited.length ? [`${seriousExploited.length} critical or high ${seriousExploited.length === 1 ? 'vulnerability has' : 'vulnerabilities have'} a known exploit, so fix those first.`] : []),
      `Devices with the most critical and high findings: ${[...devSerious].sort((a, b) => (b.critical + b.high) - (a.critical + a.high)).slice(0, 4).map((x) => x.device).join(', ')}.`,
    ] : [];
    const unrated = cv('Not rated').length;
    const noData = r.devices.filter((x) => x.status === 'No recent data').length;
    const saved = await saveReport({
      base: `${tenant}-defender-vulnerabilities-${stamp()}`,
      title: `Defender vulnerability report: last ${period}`,
      summary: [['Devices onboarded to Defender', r.devices.length], ['Devices with critical or high vulnerabilities', devSerious.length],
        ...(noData ? [['Devices with no recent data', noData]] : []),
        ['Critical vulnerabilities', cv('Critical').length], ['High', cv('High').length], ['Medium', cv('Medium').length], ['Low', cv('Low').length], ...(unrated ? [['Not rated', unrated]] : []),
        ['Critical or high with a known exploit', seriousExploited.length], [`Critical or high first seen in the last ${period}`, newSerious.length],
        [`Critical or high open for longer than ${period}`, oldSerious.length], ['Products with critical or high vulnerabilities', seriousActions.length],
        ['Fixes in the last 14 days (counted per device)', r.fixed.length]],
      notes: [...key, ...r.notes],
      sheets: [
        { name: 'What to fix', columns: ['Software', 'Fix', 'Critical', 'High', 'Medium', 'Low', 'Total vulnerabilities', 'With known exploit', 'Highest CVSS', 'Devices', 'Device names', 'Oldest finding'],
          rows: actions.map(actRow) },
        { name: 'By device', columns: ['Device', 'OS', 'Status', 'Exposure level', 'Critical', 'High', 'Medium', 'Low', 'Total', `New (last ${period})`, 'With known exploit', 'Last seen'],
          rows: r.devices.map((x) => (x.status === 'No recent data' ? [x.device, x.os, x.status, '', '', '', '', '', '', '', '', d(x.lastSeen)] : [x.device, x.os, x.status, x.exposure, x.critical, x.high, x.medium, x.low, x.total, x.new, x.exploitable, d(x.lastSeen)])), status: [2] },
        { name: 'Critical and high', columns: cveCols, rows: serious.map(cveRow), status: [1] },
        { name: 'All vulnerabilities', columns: cveCols, rows: r.cves.map(cveRow), status: [1] },
        { name: 'Every finding', columns: ['Device', 'OS', 'CVE', 'Severity', 'CVSS', 'Exploit', 'Software', 'Version', 'Fix', 'First seen', 'Last seen', 'File location'],
          rows: r.findings.map((x) => [x.device, x.os, x.cveId, x.severity, x.cvss || '', x.exploit, x.software, x.version, x.update, d(x.firstSeen), d(x.lastSeen), x.path || '']), status: [3] },
        { name: 'Fixed (last 14 days)', columns: ['Device', 'CVE', 'Severity', 'Software', 'Fixed'], rows: r.fixed.map((x) => [x.device, x.cveId, x.severity, x.software, d(x.fixed)]), status: [2] },
      ],
    });
    const top = serious.slice(0, 100);
    const topActions = seriousActions.slice(0, 30);
    status.innerHTML = `${r.notes.map((n) => `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      ${scoreRow([[r.devices.length, 'Devices onboarded'], [cv('Critical').length, 'Critical', cv('Critical').length ? 'danger' : 'success'], [cv('High').length, 'High', cv('High').length ? 'danger' : 'success'],
        [exploited.length, 'Known exploit', exploited.length ? 'warn' : ''], [newSerious.length, `New critical/high (${period})`, newSerious.length ? 'warn' : ''], [oldSerious.length, `Critical/high open > ${period}`, oldSerious.length ? 'danger' : 'success'], [r.fixed.length, 'Fixed (14 days)', r.fixed.length ? 'success' : '']])}
      ${!r.findings.length ? `<div class="alert info">${icon('check', 'sm')}<span>${r.devices.length ? `Defender has no open vulnerabilities on the ${r.devices.length} onboarded devices.` : 'No devices are onboarded to Defender, so there is nothing to report.'}</span></div>`
        : `${topActions.length ? `<h4 class="sec-title">What to fix: ${serious.length} critical and high vulnerabilities in ${seriousActions.length} product${seriousActions.length === 1 ? '' : 's'}</h4>
      <div class="table-wrap" style="max-height:420px"><table><thead><tr><th>Software</th><th>Fix</th><th>Critical</th><th>High</th><th>Devices</th><th>Oldest</th></tr></thead><tbody>
        ${topActions.map((a) => `<tr><td><b>${esc(a.software)}</b>${a.exploitable ? `<div><span class="chip warn">${a.exploitable} with known exploit</span></div>` : ''}</td><td>${esc(a.fix)}</td>
          <td>${a.critical ? `<b class="txt-danger">${a.critical}</b>` : 0}</td><td>${a.high ? `<b class="txt-danger">${a.high}</b>` : 0}</td>
          <td><b>${a.deviceCount}</b><div class="sub">${esc(a.devices.length > 80 ? a.devices.slice(0, 80) + '…' : a.devices)}</div></td>
          <td class="nowrap">${esc(fmtDay(a.oldest))}${a.old ? '<div><span class="chip danger">Over ' + esc(period) + '</span></div>' : ''}</td></tr>`).join('')}</tbody></table></div>` : ''}
      <h4 class="sec-title">Critical and high vulnerabilities${serious.length > 100 ? ` (top 100 of ${serious.length})` : ''}</h4>
      ${top.length ? `<div class="table-wrap" style="max-height:460px"><table><thead><tr><th>Vulnerability</th><th>Severity</th><th>Software</th><th>Devices</th><th>First seen</th><th>Fix</th></tr></thead><tbody>
        ${top.map((c) => `<tr><td class="nowrap"><a href="#" class="link" data-cve="${esc(c.cveId)}" title="Open in the National Vulnerability Database">${esc(c.cveId)}</a>${c.exploit !== 'No known exploit' ? `<div><span class="chip warn">${esc(c.exploit)}</span></div>` : ''}</td>
          <td><span class="chip ${sevTone(c.severity)}">${esc(c.severity)}</span>${c.cvss ? `<div class="sub">CVSS ${esc(c.cvss)}</div>` : ''}</td>
          <td>${esc(c.software)}</td>
          <td><b>${c.deviceCount}</b><div class="sub">${esc(c.devices.length > 80 ? c.devices.slice(0, 80) + '…' : c.devices)}</div></td>
          <td class="nowrap">${esc(fmtDay(c.firstSeen))}${c.new ? '<div><span class="chip accent">New</span></div>' : ''}</td>
          <td>${esc(c.update) || '<span class="sub">Update the software</span>'}</td></tr>`).join('')}</tbody></table></div>`
        : '<div class="hint">None: only medium and low severity findings.</div>'}
      <h4 class="sec-title">Devices with the most findings</h4>
      <div class="table-wrap" style="max-height:360px"><table><thead><tr><th>Device</th><th>Exposure</th><th>Critical</th><th>High</th><th>Medium</th><th>Low</th></tr></thead><tbody>
        ${r.devices.filter((x) => x.total).slice(0, 50).map((x) => `<tr><td><b>${esc(x.device)}</b><div class="sub">${esc(x.os)}</div></td>
          <td>${x.exposure ? `<span class="chip ${x.exposure === 'High' ? 'danger' : x.exposure === 'Medium' ? 'warn' : ''}">${esc(x.exposure)}</span>` : ''}</td>
          <td>${x.critical ? `<b class="txt-danger">${x.critical}</b>` : 0}</td><td>${x.high ? `<b class="txt-danger">${x.high}</b>` : 0}</td><td>${x.medium}</td><td>${x.low}</td></tr>`).join('')}</tbody></table></div>`}
      <div class="alert info" style="margin-top:12px">${icon(saved ? 'check' : 'info', 'sm')}<span>${r.findings.length} findings, ${r.cves.length} distinct vulnerabilities. ${saved ? savedLinks(saved) : 'Not saved; click Create report to try again.'}</span></div>`;
  } catch (e) {
    stop();
    status.innerHTML = String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
    delete m.dataset.running;
  }
}

// ------------------------------------------------------------------ Billing snapshot
const money = (cur, v) => (typeof v === 'number' ? `${cur ? cur + ' ' : ''}${v.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}` : '');
async function billingReportModal() {
  await openModal({
    page: 'billing',
    title: 'Billing snapshot',
    body: `<div class="stack">
      <span class="hint">What <b>${esc(app.session?.tenantName || 'this tenant')}</b> buys from Microsoft and how it's paid for: Microsoft 365 and Azure subscriptions, ones with nothing assigned or nothing in them, renewal dates, billing accounts, payment methods, Azure credits and the last 12 months of invoices. It only reads, and never changes anything.</span>
      <span class="hint">The first run opens a separate browser sign-in for Azure. Payment methods and credits are only available for clients on a Microsoft Customer Agreement, and clients who buy through a partner have no Microsoft invoices of their own. Anything that can't be read is listed with the reason.</span>
      ${formatChooser()}
      <div id="bl-status"></div>
    </div>`,
    onMount: (m) => wireFormatChooser(m),
    actions: [{ label: 'Create report', kind: 'primary', value: (m) => { runBillingReport(m); return undefined; } }],
  });
}
async function runBillingReport(m) {
  const status = $('#bl-status', m);
  const btn = $('.btn.primary', m);
  btn.disabled = true;
  m.dataset.running = '1';
  const stop = await trackReport('billing', status, 'Reading Microsoft 365 subscriptions…');
  try {
    const r = await invoke('billing_snapshot');
    stop();
    const day = (v) => reportDate(v).slice(0, 10);
    const active = r.m365.filter((x) => x.active);
    const azActive = r.azure.filter((x) => x.active);
    // Licences are pooled by product, so count products rather than subscriptions.
    const unused = active.filter((x) => x.usage === 'Nothing assigned');
    const empty = azActive.filter((x) => x.contents === 'Nothing in it');
    const unchecked = azActive.filter((x) => x.contents.startsWith("Couldn't check"));
    const spare = active.filter((x) => x.usage.endsWith(' spare'));
    const spareProducts = new Set(spare.map((x) => x.sku)).size;
    const soon = active.filter((x) => x.soon);
    const overdue = r.invoices.filter((x) => x.status === 'Overdue');
    // A zero must mean none, so anything that couldn't be read says so instead.
    const unread = (re) => r.gaps.some((g) => re.test(g.area));
    const noM365 = unread(/^Microsoft 365/);
    const noUse = noM365 || unread(/^Licence use/);
    const noAzure = unread(/^Azure (and|subscriptions)/) && !r.azure.length;
    const noInvoices = unread(/invoices|Azure and billing/i) && !r.invoices.length;
    const noCredits = unread(/credits|Azure and billing/i) && !r.credits.length;
    const na = (missing, v) => (missing ? 'Not available' : v);
    const badCards = r.payments.filter((x) => x.expired);
    const credit = r.creditTotals.map((c) => money(c.currency, c.left)).join(', ');
    const payText = (p) => `${p.method}${p.lastFour ? ` ending ${p.lastFour}` : ''}`;
    const uniq = (a) => [...new Set(a.filter(Boolean))];
    const list = (a, none) => uniq(a).join('; ') || none;
    const notes = [
      ...(unused.length ? [`No licences are assigned for: ${list(unused.map((x) => skuName(x.sku)))}.`] : []),
      ...(empty.length ? [`Azure subscriptions with nothing in them: ${list(empty.map((x) => x.name))}.`] : []),
      ...(unchecked.length ? [`Couldn't check what's in ${unchecked.length} Azure subscription${unchecked.length === 1 ? '' : 's'}, so ${unchecked.length === 1 ? "it isn't" : "they aren't"} counted as empty.`] : []),
      ...(badCards.length ? [`Expired payment method: ${list(badCards.map(payText))}.`] : []),
      ...r.notes,
      ...(r.gaps.length ? ['Some billing details could not be read. The Not available sheet says what and why.'] : []),
    ];
    const sheets = [
      { name: 'Microsoft 365', columns: ['Product', 'Status', 'Licence use', 'Licences in this subscription', 'Assigned (all of this product)', 'Owned (all of this product)', 'Trial', 'Renews or ends', 'Auto-renew', 'Term', 'Billed by', 'Billing profile', 'Started', 'Product code', 'Subscription ID'],
        rows: r.m365.map((x) => [skuName(x.sku), x.status, x.usage, x.quantity, x.assigned, x.owned, x.trial ? 'Yes' : 'No', day(x.next), x.autoRenew, x.term, x.billedBy, x.profile, day(x.created), x.sku, x.id]), status: [1, 2] },
      { name: 'Azure', columns: ['Subscription', 'Status', 'What\'s in it', 'Offer', 'Billing account', 'Billing profile', 'Agreement', 'Currency', 'Last month', 'This month so far', 'Spending limit', 'Subscription ID'],
        rows: r.azure.map((x) => [x.name, x.status, x.contents, x.offer, x.account || (x.partner ? 'Partner' : ''), x.profile, x.agreement, x.currency, x.lastMonth, x.monthToDate, x.spendingLimit, x.id]), status: [1, 2] },
      { name: 'Billing accounts', columns: ['Billing account', 'Agreement', 'Status', 'Type', 'Sold to', 'Address', 'Email', 'Set up in another tenant', 'Account ID'],
        rows: r.accounts.map((x) => [x.name, x.agreement, x.status, x.type, x.soldTo, x.address, x.email, x.elsewhere ? `Yes: ${x.billingTenant}` : 'No', x.id]) },
      { name: 'Billing profiles', columns: ['Billing account', 'Billing profile', 'Status', 'Bill to', 'Address', 'Email', 'Invoices sent to', 'Currency', 'Invoice day', 'PO number'],
        rows: r.profiles.map((x) => [x.account, x.name, x.status, x.billTo, x.address, x.email, x.recipients, x.currency, x.invoiceDay, x.poNumber]), status: [2] },
      { name: 'Payment methods', columns: ['Billing account', 'Billing profile', 'Method', 'Last four digits', 'Expires', 'Name on card', 'Status'],
        rows: r.payments.map((x) => [x.account, x.profile, x.method, x.lastFour, x.expiration, x.holder, x.status]), status: [6] },
      { name: 'Azure credits', columns: ['Billing account', 'Billing profile', 'Type', 'Status', 'Currency', 'Original amount', 'Left at last invoice', 'Starts', 'Expires'],
        rows: r.credits.map((x) => [x.account, x.profile, x.source, x.status, x.currency, x.original, x.left, day(x.starts), day(x.expires)]), status: [3] },
      { name: 'Invoices', columns: ['Billing account', 'Billing profile', 'Invoice', 'Type', 'Date', 'Period from', 'Period to', 'Due', 'Currency', 'Amount', 'Still owing', 'Credit used', 'Status', 'Paid by'],
        rows: r.invoices.map((x) => [x.account, x.profile, x.number, x.type, day(x.date), day(x.from), day(x.to), day(x.due), x.currency, x.amount, x.owing, x.credit, x.status, x.paidBy]), status: [12] },
      { name: 'On the billing account', columns: ['Billing account', 'Billing profile', 'Customer', 'Subscription', 'Product', 'Category', 'Status', 'Quantity', 'Term', 'Billed', 'Auto-renew', 'Purchased', 'Term starts', 'Term ends', 'Subscription ID'],
        rows: r.billed.map((x) => [x.account, x.profile, x.customer, x.name, x.product, x.category, x.status, x.quantity, x.term, x.frequency, x.autoRenew, day(x.purchased), day(x.starts), day(x.ends), x.id]), status: [6] },
      { name: 'Not available', columns: ['Area', 'For', 'Why'], rows: r.gaps.map((x) => [x.area, x.what, x.reason]) },
    ].filter((x) => x.rows.length);
    const saved = await saveReport({
      base: `${slug(app.session?.tenantName || 'tenant')}-billing-${stamp()}`,
      title: 'Billing snapshot',
      summary: [['Active Microsoft 365 subscriptions', na(noM365, active.length)], ['Microsoft 365 subscriptions with nothing assigned', na(noUse, unused.length)], ['Microsoft 365 products with spare licences', na(noUse, spareProducts)],
        [`Microsoft 365 renewing or ending in ${r.soonDays} days`, na(noM365, soon.length)],
        ['Active Azure subscriptions', na(noAzure, azActive.length)], ['Azure subscriptions with nothing in them', na(noAzure, empty.length)],
        ['Billing accounts', list(r.accounts.map((x) => x.name), 'None visible')], ['Agreement', list(r.accounts.map((x) => x.agreement), 'Not available')],
        ['Billed to', list(r.profiles.map((x) => x.billTo), 'Not available')], ['Payment method', list(r.payments.map(payText), 'Not available')],
        ['Azure credit left', na(noCredits, credit || 'None')], ['Invoices in the last 12 months', na(noInvoices, r.invoices.length)], ['Overdue invoices', na(noInvoices, overdue.length)]],
      notes,
      sheets,
    });
    const chip = (t, tone) => `<span class="chip ${tone}">${esc(t)}</span>`;
    const useTone = (u) => (u === 'Nothing assigned' || u === 'Nothing in it' || u.startsWith("Couldn't") || u.startsWith('Over by') ? 'warn' : '');
    const table = (title, heads, rows, h = 360) => (rows.length ? `<h4 class="sec-title">${esc(title)}</h4><div class="table-wrap" style="max-height:${h}px"><table><thead><tr>${heads.map((x) => `<th>${esc(x)}</th>`).join('')}</tr></thead><tbody>${rows.map((c) => `<tr>${c.map((x) => `<td>${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>` : '');
    const sub = (t) => (t ? `<div class="sub">${esc(t)}</div>` : '');
    status.innerHTML = `${notes.map((n) => `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>${esc(n)}</span></div>`).join('')}
      ${scoreRow([!noM365 && [active.length, 'Microsoft 365 active'], !noUse && [unused.length, 'Nothing assigned', unused.length ? 'warn' : 'success'], !noAzure && [azActive.length, 'Azure active'], !noAzure && [empty.length, 'Azure with nothing in it', empty.length ? 'warn' : ''],
        !noM365 && [soon.length, `Renewing or ending in ${r.soonDays} days`, soon.length ? 'warn' : ''], !noInvoices && [overdue.length, 'Overdue invoices', overdue.length ? 'danger' : ''], !noCredits && [credit || '0', 'Azure credit left']])}
      ${table('Microsoft 365 subscriptions', ['Product', 'Status', 'Licence use', 'Licences', 'Renews or ends', 'Billed by'], r.m365.map((x) => [`<b>${esc(skuName(x.sku))}</b>${x.trial ? ` ${chip('Trial', '')}` : ''}`, esc(x.status), chip(x.usage, useTone(x.usage)), esc(x.quantity ?? ''), `${esc(fmtDay(x.next))}${x.soon ? ` ${chip('Soon', 'warn')}` : ''}${sub(x.autoRenew ? `Auto-renew ${x.autoRenew.toLowerCase()}` : '')}`, esc(x.billedBy)]), 420)}
      ${table('Azure subscriptions', ['Subscription', 'Status', "What's in it", 'Billed to', 'Last month'], r.azure.map((x) => [`<b>${esc(x.name)}</b>${sub(x.offer)}`, esc(x.status), chip(x.contents, useTone(x.contents)), `${esc(x.account || (x.partner ? 'Partner' : 'Unknown'))}${sub(x.profile)}`, esc(money(x.currency, x.lastMonth))]))}
      ${table('Who is billed', ['Billing account', 'Billing profile', 'Bill to', 'Invoices sent to'], r.profiles.length ? r.profiles.map((x) => [`<b>${esc(x.account)}</b>`, esc(x.name), `${esc(x.billTo)}${sub(x.address)}`, esc(x.recipients || x.email)]) : r.accounts.map((x) => [`<b>${esc(x.name)}</b>${sub(x.agreement)}`, '', `${esc(x.soldTo)}${sub(x.address)}`, esc(x.email)]))}
      ${table('Payment methods', ['Billing profile', 'Method', 'Expires', 'Name on card', 'Status'], r.payments.map((x) => [esc(x.profile), `<b>${esc(payText(x))}</b>`, esc(x.expiration), esc(x.holder), chip(x.status, x.expired ? 'danger' : '')]))}
      ${table('Azure credits', ['Type', 'Status', 'Left at last invoice', 'Original', 'Expires'], r.credits.map((x) => [esc(x.source), chip(x.status, x.status === 'Expired' ? 'danger' : ''), `<b>${esc(money(x.currency, x.left))}</b>`, esc(money(x.currency, x.original)), `${esc(fmtDay(x.expires))}${x.soon ? ` ${chip('Soon', 'warn')}` : ''}`]))}
      ${table(`Invoices${r.invoices.length > 50 ? ` (latest 50 of ${r.invoices.length})` : ''}`, ['Invoice', 'Date', 'Amount', 'Due', 'Status', 'Paid by'], r.invoices.slice(0, 50).map((x) => [`<b>${esc(x.number)}</b>${sub(x.account)}`, esc(fmtDay(x.date)), esc(money(x.currency, x.amount)), esc(fmtDay(x.due)), chip(x.status, x.status === 'Overdue' ? 'danger' : ''), esc(x.paidBy)]))}
      ${table('Not available', ['Area', 'For', 'Why'], r.gaps.map((x) => [`<b>${esc(x.area)}</b>`, esc(x.what), esc(x.reason)]))}
      <div class="alert info" style="margin-top:12px">${icon(saved ? 'check' : 'info', 'sm')}<span>${saved ? savedLinks(saved) : 'Not saved; click Create report to try again.'}</span></div>`;
  } catch (e) {
    stop();
    status.innerHTML = String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    btn.disabled = false;
    delete m.dataset.running;
  }
}

// ------------------------------------------------------------------ Reports view
// ------------------------------------------------------------------ supplier breach check
const breach = { r: null, saved: '' };
const breachTone = (st) => ({ Suspicious: 'danger', 'Not blocked by a policy': 'danger', Urgent: 'danger', 'To do': 'warn', Review: 'warn', High: 'warn', "Couldn't check": 'warn', 'Partly checked': 'warn', 'Not checked': 'warn', Done: 'success', Checked: 'success' }[st] || '');
/** A workbook cell with its own colour, for wording that would be coloured wrongly. */
const breachCell = (text, st = text) => ({ text: String(text || ''), tone: { danger: 'bad', warn: 'warn', success: 'good' }[breachTone(st)] || 'plain' });
/** Tenants to run for: one entry each, however many accounts are saved for it. */
const breachTenants = () => [...new Map((app.profiles || []).map((p) => [p.tenantId.toLowerCase(), p])).values()].sort((a, b) => a.tenantName.localeCompare(b.tenantName));

async function breachReportModal() {
  try { app.profiles = await invoke('list_profiles'); } catch { /* the list from sign-in will do */ }
  await openModal({
    page: 'breach',
    title: 'Supplier breach check',
    body: `<div class="stack">
      <div class="alert warn">${icon('alert', 'sm')}<span><b>Internal: do not send to client.</b> For the December 2026 Synnex Australia incident.</span></div>
      <span class="hint">Shows what access Synnex Australia has to <b>${esc(app.session?.tenantName || 'this tenant')}</b>, any sign of misuse, what has changed since 27 December 2026, and what to do. It only reads, and never changes anything. A large tenant can take several minutes, because it reads the whole sign-in log.</span>
      <label class="switch"><input type="checkbox" id="br-azure" checked /><span class="track"></span>Include Azure (opens a separate browser sign-in the first time)</label>
      <details class="card card-pad"><summary><b>Run for several tenants</b></summary><div class="stack" style="margin-top:10px">
        <span class="hint">Saves a separate workbook for each tenant in one folder. Azure needs its own sign-in, so it's marked "Couldn't check" here: open the tenant and run it on its own for that.</span>
        <div class="stack" style="gap:6px;max-height:260px;overflow:auto">${breachTenants().map((p) => `<label class="check-row"><input type="checkbox" data-br-tenant="${esc(p.tenantId)}" /> ${esc(p.tenantName || p.tenantId)}</label>`).join('')}</div>
        <label class="switch"><input type="checkbox" id="br-many-evidence" checked /><span class="track"></span>Also save the evidence for each tenant</label>
        <div class="mt-row"><button class="btn sm" data-br-all>Tick all</button><button class="btn sm" data-br-many>Choose folder and run</button></div>
      </div></details>
      <div id="br-status"></div>
    </div>`,
    onMount: (m) => m.addEventListener('click', (e) => {
      if (e.target.closest('[data-br-all]')) $$('[data-br-tenant]', m).forEach((x) => { x.checked = true; });
      if (e.target.closest('[data-br-many]')) runBreachMany(m);
      if (e.target.closest('[data-br-save]')) saveBreachReport(m);
      if (e.target.closest('[data-br-evidence]')) saveBreachEvidence(m);
      if (e.target.closest('[data-br-respond]')) showView('respond');
      if (e.target.closest('[data-br-grant]')) approvePermission('Policy.Read.All').then((ok) => ok && runBreachReport(m));
    }),
    actions: [{ label: 'Run check', kind: 'primary', value: (m) => { runBreachReport(m); return undefined; } }],
  });
}
const breachError = (e) => (String(e) === 'Cancelled' ? `<div class="alert info">${icon('info', 'sm')}<span>Stopped.</span></div>` : `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`);
/** Turns the page's buttons off while it runs. */
function breachBusy(m, on) {
  [$('.btn.primary', m), ...$$('[data-br-many],[data-br-all]', m)].filter(Boolean).forEach((b) => { b.disabled = on; });
  if (on) m.dataset.running = '1'; else delete m.dataset.running;
}

async function runBreachReport(m) {
  if (m.dataset.running) return;
  const status = $('#br-status', m);
  const skipAzure = !$('#br-azure', m).checked;
  breachBusy(m, true);
  let stop = () => {};
  try {
    // Ask before the first run. Saying no still runs the rest.
    if (!m.dataset.asked && !(await invoke('breach_ready')).policy) {
      m.dataset.asked = '1';
      await approvePermission('Policy.Read.All');
    }
    stop = await trackReport('breach', status, 'Starting…');
    breach.r = await invoke('breach_report', { skipAzure });
    breach.saved = '';
    drawBreach(m);
  } catch (e) {
    status.innerHTML = breachError(e);
  } finally {
    stop();
    breachBusy(m, false);
  }
}

/** What an empty section says: nothing found, or not (fully) checked. */
function breachEmpty(status, nothing, how = 'See the Coverage sheet for why and how to check by hand.') {
  if (status === 'Checked') return nothing;
  return status === 'Partly checked' ? `Partly checked: ${nothing.charAt(0).toLowerCase()}${nothing.slice(1)} in what could be read. ${how}` : `Couldn't check. ${how}`;
}
const breachArea = (r, re) => {
  const c = r.checks.filter((x) => re.test(x.name));
  if (!c.length || c.every((x) => x.status === "Couldn't check")) return "Couldn't check";
  return c.every((x) => x.status === 'Checked') ? 'Checked' : 'Partly checked';
};

/** The workbook for one tenant. */
function breachBook(r) {
  const { short: who, zone } = r;
  const n = (p) => r.actions.filter((a) => a.priority === p).length;
  const label = (x) => breachCell(x);
  // Every sheet is kept: an empty one says whether nothing was found or it couldn't be checked.
  const sheet = (name, columns, rows, status, nothing) => ({ name, columns, status: [0, 1], rows: rows.length ? rows : [columns.map((_, i) => (i === 0 ? breachCell(status === 'Checked' ? 'Nothing found' : status, status === 'Checked' ? '' : status) : i === 1 ? { text: breachEmpty(status, nothing), tone: 'plain' } : ''))] });
  const state = [
    ...r.accounts.map((u) => [label('Review'), `New ${u.kind.toLowerCase()}`, u.name, u.account, u.admin ? 'Holds an admin role' : '', u.local, 'Created since the incident.']),
    ...r.apps.map((a) => [label(a.label), a.kind, a.name, a.appId, '', a.local, a.why]),
    ...r.admins.map((a) => [label(a.label), `Admin (${a.kind.toLowerCase()})`, a.name, a.account || a.id, `${a.role}: ${a.how}${a.scope ? `, only for ${a.scope}` : ''}`, '', a.why]),
    ...r.policies.map((p) => ['', 'Conditional Access policy', p.name, '', `${p.state}: ${p.summary}`, '', '']),
  ];
  return {
    base: `${slug(r.tenant || r.tenantId)}-supplier-breach-check-${stamp()}`,
    title: 'Supplier breach check',
    tenant: r.tenant || r.tenantId,
    internal: true,
    keepEmpty: true,
    xlsxOnly: true,
    summary: [
      ['Who this is for', { text: 'Internal: do not send to client', tone: 'bad' }],
      ['Tenant', { text: `${r.tenant} (${r.tenantId})`, tone: 'plain' }], ['Supplier', { text: `${r.supplier} (${r.supplierTenant})`, tone: 'plain' }],
      ['Collected', { text: `${r.collectedLocal} ${zone} (${r.collectedUtc} UTC)`, tone: 'plain' }], ['Licence', { text: r.tier, tone: 'plain' }],
      ['Evidence of access', breachCell(r.evidence)], ['What that means', { text: r.evidenceWhy, tone: 'plain' }],
      [`Is ${who} blocked?`, r.blocked], ['Actions', { text: `${n('Urgent')} urgent, ${n('High')} high, ${n('Normal')} normal`, tone: 'plain' }],
      ["Checks that couldn't be done", { text: `${r.uncheckedCount}, and ${r.partlyCount} only partly`, tone: r.uncheckedCount + r.partlyCount ? 'warn' : 'plain' }],
      ...r.steps.map((s, i) => [`${i + 1}. ${s.name}`, breachCell(`${s.status}: ${s.why}`, s.status)]),
      ...r.posture.map((p) => [p.area, { text: `${p.status}: ${p.detail}`, tone: { Good: 'good', 'At risk': 'bad' }[p.status] || 'warn' }]),
    ],
    notes: [...r.notes, `Confirming that access happened is a person's decision: this report never does it.`, `Incident details: ${r.source}`],
    sheets: [
      { name: 'What needs doing', columns: ['Priority', 'Step', 'What to do', 'Why', 'Where'], rows: r.actions.map((a) => [breachCell(a.priority), a.step, a.what, a.why, a.where]), status: [0] },
      sheet(`${who} sign-ins`, ['Label', 'Why', `Time (${zone})`, 'Time (UTC)', 'Type', 'User', 'App', 'App ID', 'Resource', 'IP address', 'Location', 'User agent', 'Result', 'Error code', 'Error'],
        r.signins.map((x) => [label(x.label), { text: x.why, tone: 'plain' }, x.local, x.utc, x.kind, x.user, x.app, x.appId, x.resource, x.ip, x.location, x.agent, x.result, x.code || '', x.error]), r.signinsStatus, `No sign-ins by ${who} or from the attack's addresses were found`),
      sheet('Partner access', ['Partner', 'Found in', 'Tenant ID', 'Detail', 'Note'],
        [...r.partners.map((p) => [p.supplier ? { text: p.partner, tone: 'warn' } : { text: p.partner, tone: 'plain' }, { text: p.source, tone: 'plain' }, p.tenantId, p.detail, p.why]),
          ...r.nearPolicies.map((p) => [{ text: p.name, tone: 'plain' }, { text: 'Conditional Access policy that isn\'t a block', tone: 'warn' }, '', p.why, '']),
          [breachCell("Couldn't check"), { text: 'GDAP partners, roles and expiry dates', tone: 'plain' }, '', "Microsoft has no way for an app to read this from the customer's side.", 'Check Microsoft 365 admin center > Settings > Partner relationships.']], 'Checked', ''),
      sheet('Changes', ['Label', 'Kind', `Time (${zone})`, 'Time (UTC)', 'What happened', 'Who', 'IP address', 'Target', 'Result', 'Why'],
        r.changes.map((x) => [label(x.label), { text: x.kind, tone: 'plain' }, x.local, x.utc, x.activity, x.by, x.ip, x.target, x.result, x.why]), r.changesStatus, 'No changes of these kinds were found'),
      sheet('Admins and apps', ['Label', 'Kind', 'Name', 'Account or app ID', 'Role or detail', `Created (${zone})`, 'Why'], state.map((x) => [x[0], { text: x[1], tone: 'plain' }, ...x.slice(2)]), breachArea(r, /admin|accounts|apps|app reg/i), 'Nothing was found'),
      sheet('Azure', ['Label', 'Kind', 'Subscription', `Time (${zone})`, 'Time (UTC)', 'What', 'Detail', 'Who', 'IP address', 'Target', 'Result', 'Why'],
        r.azure.map((x) => [label(x.label), { text: x.section, tone: 'plain' }, x.subscription, x.local, x.utc, x.what, x.detail, x.who, x.ip, x.target, x.result, x.why]), breachArea(r, /^Azure|^Key Vault/), 'Nothing was found'),
      { name: 'Coverage', columns: ['Check', 'Status', 'Reason', 'Records', 'Oldest record (UTC)', 'Newest record (UTC)', 'How to check by hand'], rows: r.checks.map((c) => [c.name, breachCell(c.status), c.reason, c.records, c.oldest, c.newest, c.manual]), status: [1] },
    ],
  };
}
async function saveBreachReport(m) {
  const path = await saveReport(breachBook(breach.r));
  if (path) { breach.saved = path; drawBreach(m); }
}
async function saveBreachEvidence(m) {
  const b = $('[data-br-evidence]', m);
  b.disabled = true;
  try {
    const folder = await invoke('pick_folder');
    if (!folder) return;
    const v = await invoke('breach_save_evidence', { runId: breach.r.runId, folder });
    breach.r = v.report;
    breach.evidence = v.path;
    toast(`Saved ${v.files} files and a manifest`, 'success');
    drawBreach(m);
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    b.disabled = false;
  }
}

function drawBreach(m) {
  const r = breach.r;
  const chip = (t, tone = breachTone(t)) => (t ? `<span class="chip ${tone}">${esc(t)}</span>` : '');
  const sub = (t) => (t ? `<div class="sub">${esc(t)}</div>` : '');
  const LIMIT = 200;
  const table = (heads, rows, empty, h = 380) => (rows.length ? `<div class="table-wrap" style="max-height:${h}px"><table><thead><tr>${heads.map((x) => `<th>${esc(x)}</th>`).join('')}</tr></thead><tbody>${rows.slice(0, LIMIT).map((c) => `<tr>${c.map((x) => `<td>${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>${rows.length > LIMIT ? `<div class="sub">The first ${LIMIT} of ${rows.length}. All of them are in the saved report.</div>` : ''}` : `<p class="hint">${esc(empty)}</p>`);
  const head = (t) => `<h4 class="sec-title">${esc(t)}</h4>`;
  const how = 'Coverage below says why, and how to check by hand.';
  const flaggedFirst = [...r.accounts.map((u) => [chip('Review'), esc(`New ${u.kind.toLowerCase()}`), `<b>${esc(u.name)}</b>${sub(u.account)}`, esc(u.admin ? 'Holds an admin role' : ''), 'Created since the incident.']),
    ...r.apps.map((a) => [chip(a.label), esc(a.kind), `<b>${esc(a.name)}</b>${sub(a.appId)}`, esc(a.local), esc(a.why)]),
    ...r.admins.map((a) => [chip(a.label), esc(`Admin (${a.kind.toLowerCase()})`), `<b>${esc(a.name)}</b>${sub(a.account)}`, `${esc(a.role)}${sub(a.how)}`, esc(a.why)])];
  $('#br-status', m).innerHTML = `
    <div class="alert warn" style="margin:0 0 8px">${icon('alert', 'sm')}<span><b>Internal: do not send to client.</b> ${esc(r.tenant)}, collected ${esc(r.collectedLocal)} ${esc(r.zone)}.</span></div>
    ${r.needs.length ? `<div class="alert warn" style="margin:0 0 8px">${icon('shield', 'sm')}<span>Conditional Access, security defaults and partner entries need the <b>${esc(r.needs[0])}</b> permission.</span><button class="btn sm" data-br-grant>Approve and run again</button></div>` : ''}
    ${scoreRow([[r.evidence, 'Evidence of access', breachTone(r.evidence)], [r.blocked.tone === 'good' ? 'Yes' : r.blocked.tone === 'bad' ? 'No' : "Couldn't check", `${r.short} blocked`, { good: 'success', bad: 'danger', warn: 'warn' }[r.blocked.tone]],
      [r.actions.length, `Actions (${r.actions.filter((a) => a.priority === 'Urgent').length} urgent)`, 'warn'], [r.uncheckedCount, "Checks that couldn't be done", r.uncheckedCount ? 'warn' : '']])}
    <p class="hint">${esc(r.evidenceWhy)}</p>
    <div class="mt-row"><button class="btn sm primary" data-br-save>Save report</button><button class="btn sm" data-br-evidence>Save evidence</button><button class="btn sm" data-br-respond>Open response page</button></div>
    ${breach.saved ? `<div class="alert info">${icon('check', 'sm')}<span>${savedLinks(breach.saved)}</span></div>` : ''}
    ${r.saved && breach.evidence ? `<div class="alert info">${icon('check', 'sm')}<span>${savedLinks(breach.evidence)}</span></div>` : ''}
    ${head('What needs to be done')}
    ${table(['Step', 'Status', 'Why'], r.steps.map((s, i) => [`<b>${i + 1}. ${esc(s.name)}</b>`, chip(s.status), esc(s.why)]), '', 600)}
    ${table(['Priority', 'What to do', 'Why', 'Where', 'Step'], r.actions.map((a) => [chip(a.priority), esc(a.what), esc(a.why), esc(a.where), esc(a.step)]), '', 700)}
    ${head("What's there")}
    ${head(`${r.short} sign-ins`)}${table([`Time (${r.zone})`, 'Label', 'User', 'App and resource', 'From', 'Result'], r.signins.map((x) => [`${esc(x.local)}${sub(`${x.utc} UTC`)}`, `${chip(x.label)}${sub(x.why)}`, `${esc(x.user)}${sub(x.kind)}`, `${esc(x.app || x.appId)}${sub(x.resource)}`, `${esc(x.ip)}${sub(x.location)}${sub(x.agent)}`, `${esc(x.result)}${sub(x.code ? `${x.code} ${x.error}` : '')}`]), breachEmpty(r.signinsStatus, `No sign-ins by ${r.short} or from the attack's addresses were found`, how))}
    ${head('Partner access')}<p class="hint">Couldn't check: which partners have GDAP access, with their roles and expiry dates. Look in Microsoft 365 admin center > Settings > Partner relationships.</p>
    ${table(['Partner', 'Found in', 'Detail'], [...r.partners.map((p) => [`<b>${esc(p.partner)}</b>${sub(p.tenantId)}`, esc(p.source), `${esc(p.detail)}${sub(p.why)}`]), ...r.nearPolicies.map((p) => [`<b>${esc(p.name)}</b>`, "Conditional Access policy that isn't a block", esc(p.why)])], breachEmpty(breachArea(r, /partner entries|through a partner/i), 'No partner entries were found. That is not proof of no access', how))}
    ${head('Changes since the incident')}${table([`Time (${r.zone})`, 'Label', 'Kind', 'What happened', 'Who', 'Target'], r.changes.map((x) => [`${esc(x.local)}${sub(`${x.utc} UTC`)}`, chip(x.label), esc(x.kind), `${esc(x.activity)}${sub(x.result === 'Success' ? '' : x.result)}`, `${esc(x.by)}${sub(x.ip)}`, esc(x.target)]), breachEmpty(r.changesStatus, 'No changes of these kinds were found', how))}
    ${head('Admins and apps')}${table(['Label', 'Kind', 'Name', 'Detail', 'Why'], flaggedFirst, breachEmpty(breachArea(r, /admin|accounts|apps|app reg/i), 'Nothing was found', how))}
    ${head('MFA and policies')}${table(['Area', 'Result', 'Detail'], r.posture.map((p) => [`<b>${esc(p.area)}</b>`, chip(p.status, toneClass(p.status) || 'warn'), esc(p.detail)]), '')}
    ${head('Azure')}${table(['Label', 'Kind', 'What', 'Who', 'Where', 'Why'], r.azure.map((x) => [chip(x.label), esc(x.section), `${esc(x.what)}${sub(x.detail)}${sub(x.result)}`, `${esc(x.who)}${sub(x.ip)}`, `${esc(x.subscription)}${sub(x.target)}${sub(x.local)}`, esc(x.why)]), breachEmpty(breachArea(r, /^Azure|^Key Vault/), 'Nothing was found', how))}
    ${head('Coverage')}${table(['Check', 'Status', 'Records', 'Oldest and newest (UTC)', 'Reason and how to check by hand'], r.checks.map((c) => [`<b>${esc(c.name)}</b>`, chip(c.status), esc(c.records), `${esc(c.oldest)}${sub(c.newest)}`, `${esc(c.reason)}${sub(c.manual)}`]), '', 600)}
    ${r.notes.map((n) => `<p class="hint">${esc(n)}</p>`).join('')}`;
}

/**
 * Signs in to, and approves the policy permission for, the ticked tenants that need it: one
 * browser sign-in each. False if the user cancelled the run.
 */
async function breachApprovals(m, tenantIds) {
  const status = $('#br-status', m);
  status.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Checking which tenants need a sign-in or approval…</div>';
  let need;
  try { need = await invoke('breach_needs_browser', { tenantIds }); } catch (e) { toast(String(e), 'error'); return true; }
  if (!need.length) return true;
  const one = need.length === 1;
  const choice = await openModal({
    title: `${need.length} tenant${one ? ' needs' : 's need'} your approval first`,
    body: `<p>To check whether Synnex is blocked, Tenant Toolkit needs the <b>Policy.Read.All</b> permission (it only reads). Your browser opens once for ${one ? 'this tenant' : 'each tenant, one after another'}. Sign in with the account shown.</p>
      <ul>${need.map((x) => `<li><b>${esc(x.tenant)}</b> <span class="sub">${esc(x.account)}${x.why === 'sign-in' ? ' · sign-in has expired' : ''}</span></li>`).join('')}</ul>`,
    actions: [{ label: 'Cancel', value: false }, { label: 'Run without', value: 'skip' }, { label: 'Open browser', value: 'go', kind: 'primary' }],
  });
  if (!choice) return false;
  if (choice === 'skip') return true;
  let stopped = false;
  const failed = [];
  for (const [i, x] of need.entries()) {
    status.innerHTML = `<div class="picker-msg"><span class="spinner sm"></span><span>${i + 1} of ${need.length}: approve in your browser for <b>${esc(x.tenant)}</b> as ${esc(x.account)}</span>
      <button class="btn sm ghost" data-skip style="margin-left:auto">Skip this one</button><button class="btn sm ghost" data-stop-all>Run now without the rest</button></div>`;
    $('[data-skip]', status).addEventListener('click', () => invoke('cancel_login'));
    $('[data-stop-all]', status).addEventListener('click', () => { stopped = true; invoke('cancel_login'); });
    try { await invoke('breach_approve', { profileId: x.profileId }); } catch (e) { if (!/cancelled/i.test(String(e))) failed.push(`${x.tenant}: ${e}`); }
    if (stopped) break;
  }
  if (failed.length) toast(`Not approved. ${failed.join('. ')}`, 'error');
  return true;
}

/** Runs for the ticked tenants, saving each workbook as it finishes. */
async function runBreachMany(m) {
  if (m.dataset.running) return;
  const tenantIds = $$('[data-br-tenant]', m).filter((x) => x.checked).map((x) => x.dataset.brTenant);
  if (!tenantIds.length) { toast('Tick at least one tenant', 'info'); return; }
  let folder;
  try { folder = await invoke('pick_folder'); } catch (e) { toast(String(e), 'error'); }
  if (!folder || m.dataset.running) return;
  const status = $('#br-status', m);
  breachBusy(m, true);
  const ready = await breachApprovals(m, tenantIds);
  if (!ready) { status.innerHTML = ''; breachBusy(m, false); return; }
  const rows = new Map();
  const saves = [];
  const chip = (t) => `<span class="chip ${breachTone(t)}">${esc(t)}</span>`;
  const draw = (done, error) => {
    const list = [...rows.values()].sort((a, b) => a.r.tenant.localeCompare(b.r.tenant));
    const first = list.find((x) => x.r.ok)?.r;
    $('.br-many', status).innerHTML = `${error ? breachError(error) : ''}<p class="hint">${done ? `${list.filter((x) => x.path).length} of ${tenantIds.length} saved in ${esc(folder)}. Azure wasn't checked: open each tenant and run it on its own.` : `${list.length} of ${tenantIds.length} finished…`}</p>
      ${list.length ? `<div class="table-wrap"><table><thead><tr><th>Tenant</th><th>Evidence of access</th><th>${esc(first ? `${first.short} blocked` : 'Blocked')}</th><th>Actions</th>${(first?.steps || []).map((s) => `<th>${esc(s.name)}</th>`).join('')}<th>Report</th></tr></thead><tbody>
      ${list.map(({ r, path, error: e }) => (r.ok ? `<tr><td><b>${esc(r.tenant)}</b>${r.needs.length ? `<div class="sub">${esc(r.needs[0])} not approved: run it again to approve</div>` : ''}</td><td>${chip(r.evidence)}</td><td><span class="chip ${{ good: 'success', bad: 'danger', warn: 'warn' }[r.blocked.tone]}">${r.blocked.tone === 'good' ? 'Yes' : r.blocked.tone === 'bad' ? 'No' : "Couldn't check"}</span></td><td>${r.actions.length}</td>${r.steps.map((s) => `<td title="${esc(s.why)}">${chip(s.status)}</td>`).join('')}<td>${path ? savedLinks(path) : esc(e || 'Saving…')}${r.evidenceError ? `<div class="sub">${esc(r.evidenceError)}</div>` : ''}</td></tr>`
    : `<tr><td><b>${esc(r.tenant)}</b></td><td colspan="${(first?.steps.length || 0) + 4}">${chip("Couldn't check")} ${esc(r.error)}</td></tr>`)).join('')}</tbody></table></div>` : ''}`;
  };
  const take = (r) => {
    const key = r.tenantId || r.tenant;
    if (rows.has(key)) return;
    const row = { r };
    rows.set(key, row);
    draw(false);
    if (!r.ok) return;
    const { base, ...book } = breachBook(r);
    saves.push(invoke('save_xlsx_to', { folder, fileName: `${base}.xlsx`, book: reportBook(book) }).then((p) => { row.path = p; }, (e) => { row.error = String(e); }).then(() => draw(false)));
  };
  let stop = () => {};
  let unlisten = () => {};
  let failed = null;
  try {
    stop = await trackReport('breach', status, 'Opening the tenants…');
    status.insertAdjacentHTML('beforeend', '<div class="br-many"></div>');
    unlisten = await listen('breach-tenant', (e) => take(e.payload));
    (await invoke('breach_report_many', { tenantIds, evidenceFolder: $('#br-many-evidence', m).checked ? folder : null })).forEach(take);
  } catch (e) {
    failed = e;
  } finally {
    await Promise.all(saves);
    stop();
    unlisten();
    status.innerHTML = '<div class="br-many"></div>';
    draw(true, failed);
    breachBusy(m, false);
  }
}

// ------------------------------------------------------------------ Synnex response
const rs = { v: null, busy: false, problems: [] };
const PORTAL = { partners: 'https://admin.microsoft.com/Adminportal/Home#/partners', policies: 'https://entra.microsoft.com/#view/Microsoft_AAD_ConditionalAccess/ConditionalAccessBlade/~/Policies', vaults: 'https://portal.azure.com/#view/HubsExtension/BrowseResource/resourceType/Microsoft.KeyVault%2Fvaults' };
const rsRoles = (r) => r.azure.filter((x) => x.section === 'Role assignment' && (x.supplier || x.foreign));

async function loadRespond() {
  try { app.profiles = await invoke('list_profiles'); } catch { /* the list from sign-in will do */ }
  try { rs.v = await invoke('respond_state'); } catch (e) { $('#rs-status').innerHTML = breachError(e); return; }
  drawRespond();
}
function rsBusy(on, text) {
  rs.busy = on;
  $('#rs-run').disabled = on;
  $('#rs-verify').disabled = on || !rs.v?.report;
  $$('#rs-body button').forEach((b) => { b.disabled = on; });
  if (on && text) $('#rs-status').innerHTML = `<div class="picker-msg"><span class="spinner sm"></span><span>${esc(text)}</span></div>`;
}
/** Runs one action, then redraws the page from what it returns. True if it went through. */
async function rsDo(text, cmd, args = {}, done = '') {
  if (rs.busy) return false;
  rsBusy(true, text);
  let error = null;
  try {
    rs.v = await invokeWithPermission(cmd, { tenantId: app.session.tenantId, ...args });
    rs.problems = rs.v.problems || [];
  } catch (e) {
    error = errText(e);
    // A failed action is in the record too.
    try { rs.v = await invoke('respond_state'); } catch { /* keep what's on screen */ }
  }
  rsBusy(false);
  $('#rs-status').innerHTML = error ? breachError(error) : '';
  drawRespond();
  if (!error && done) toast(done, 'success');
  return !error;
}
/** What the last action's record says, for a message that doesn't claim more than was checked. */
function rsOutcome(good) {
  const last = rs.v.log.at(-1);
  if (last?.result === 'Done and verified') toast(good, 'success');
  else toast('Sent, but Microsoft doesn\'t show the change yet. Use Verify now in a minute.', 'info');
}

async function runRespondCheck() {
  if (rs.busy) return;
  rsBusy(true);
  let stop = () => {};
  let error = null;
  try {
    if (!(await invoke('breach_ready')).policy) await approvePermission('Policy.Read.All');
    stop = await trackReport('breach', $('#rs-status'), 'Starting…');
    breach.r = await invoke('breach_report', { skipAzure: false });
    breach.saved = '';
    rs.problems = [];
  } catch (e) { error = e; }
  stop();
  $('#rs-status').innerHTML = error ? breachError(error) : '';
  rsBusy(false);
  await loadRespond();
}

async function respondEvidence() {
  try {
    const folder = await invoke('pick_folder');
    if (!folder) return;
    const v = await invoke('breach_save_evidence', { runId: rs.v.runId, folder });
    toast(`Saved ${v.files} files and a manifest`, 'success');
  } catch (e) { toast(String(e), 'error'); }
  loadRespond();
}
async function respondBlock() {
  const r = rs.v.report;
  const fix = r.blockFix;
  if (!(await confirmModal({
    title: fix ? `Fix "${fix.name.trim()}"?` : `Create "Block ${r.supplier}"?`,
    body: `${fix ? 'The policy will be turned <b>on</b> for <b>all resources</b>. Nothing else in it changes.' : 'This creates a Conditional Access policy, turned <b>on</b>, that blocks access to <b>all resources</b>.'}
      It applies only to service provider users from ${esc(r.supplier)}'s tenant (${esc(r.supplierTenant)}), so your own accounts and other partners aren't affected. ${esc(r.short)} won't be able to support this customer until you remove it.`,
    confirm: fix ? 'Fix policy' : 'Create policy',
  }))) return;
  if (await rsDo(fix ? 'Fixing the policy…' : 'Creating the policy…', 'respond_block')) {
    if (rs.v.report.blocked.tone === 'good') toast(`Verified: ${r.short} is blocked`, 'success'); else rsOutcome('');
  }
}
async function respondRemove(ids) {
  const r = rs.v.report;
  const rows = rsRoles(r).filter((x) => ids.includes(x.id));
  if (!rows.length) return;
  const theirs = rows.every((x) => x.supplier);
  if (!(await confirmModal({
    title: rows.length === 1 ? `Remove ${rows[0].what}?` : `Remove ${rows.length} Azure roles?`,
    body: `<ul>${rows.map((x) => `<li><b>${esc(x.what)}</b> on ${esc(x.subscription)}<div class="sub">${esc(x.principal)}<br>${esc(x.target)}</div></li>`).join('')}</ul>
      ${theirs ? `${esc(r.supplier)} loses this access. If this subscription is bought through it, it won't be able to support it.` : `<b>The app can't tell whose group this is.</b> It could be your own company's or another supplier's, and they would lose this access. Check the ID first.`}
      The details are kept in the record below, so you can give a role back by hand.`,
    confirm: rows.length === 1 ? 'Remove role' : 'Remove roles',
    danger: true,
  }))) return;
  for (const [i, x] of rows.entries()) {
    if (!(await rsDo(`Removing ${x.what} (${i + 1} of ${rows.length})…`, 'respond_remove_role', { id: x.id }))) return;
  }
  const left = rsRoles(rs.v.report).filter((x) => ids.includes(x.id)).length;
  if (left) toast(`Azure still shows ${left} of them. Use Verify now in a minute.`, 'info'); else toast('Verified: removed', 'success');
}
async function respondElevate(on) {
  const by = rs.v.elevated?.before ? ' It was on before the app was used, so check that nobody relies on it.' : '';
  if (!(await confirmModal({
    title: on ? 'Turn on temporary Azure access?' : 'Turn off your Azure access?',
    body: on ? `This gives <b>your own account</b> the User Access Administrator role on <b>every Azure subscription</b> in this tenant, so the check can see them all. It's the same as "Access management for Azure resources" in Entra.
      <br><br>You need to be a Global Administrator. If you use PIM, activate the role first. <b>Turn it off here as soon as you're done.</b> The app keeps reminding you until you do.`
      : `This removes your account's User Access Administrator role at the root of Azure.${by} Finish removing Azure roles first. Your other Azure roles stay.`,
    confirm: on ? 'Turn on' : 'Turn off',
  }))) return;
  if (!(await rsDo(on ? 'Turning on access… This can take half a minute.' : 'Turning off access… This can take half a minute.', 'respond_elevate', { on }))) return;
  if (on && rs.v.elevated?.before) toast('It was already on. Run the full check.', 'info');
  else rsOutcome(on ? 'Verified: on. Now run the full check.' : 'Verified: off');
}
async function respondLogging(id, name) {
  rsBusy(true, 'Looking for Log Analytics workspaces…');
  let list = [];
  let error = null;
  try { list = await invoke('respond_workspaces', { tenantId: app.session.tenantId }); } catch (e) { error = e; }
  rsBusy(false);
  $('#rs-status').innerHTML = error ? breachError(error) : '';
  drawRespond();
  if (error) return;
  if (!list.length) {
    await openModal({ title: 'No Log Analytics workspace found', body: `<p>The logs need somewhere to go. Create a Log Analytics workspace in the Azure portal, then try again. Or open the vault there, choose Diagnostic settings, and send the <b>audit</b> logs to a storage account.</p>` });
    return;
  }
  const workspace = await openModal({
    title: `Turn on logging for ${name}`,
    body: `<p>Records who reads the vault's secrets from now on. It can't show what was read before. Azure charges a small amount for storing logs.</p>
      <label>Send the logs to<select id="rs-ws">${list.map((w) => `<option value="${esc(w.id)}">${esc(w.name)} (${esc(w.location)}, ${esc(w.subscription)})</option>`).join('')}</select></label>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Turn on logging', kind: 'primary', value: (m) => $('#rs-ws', m).value }],
  });
  if (workspace && await rsDo('Turning on logging…', 'respond_vault_logging', { vault: id, workspace })) rsOutcome(`Verified: ${name} is logging`);
}

function drawRespond() {
  const { report: r, log, marks, checked, short } = rs.v;
  $('#rs-verify').disabled = rs.busy || !r;
  const chip = (t, tone) => `<span class="chip ${tone || ''}">${esc(t)}</span>`;
  const sub = (t) => (t ? `<div class="sub">${esc(t)}</div>` : '');
  const card = (title, status, body) => `<div class="card card-pad"><div class="mt-row"><h3 style="margin:0">${esc(title)}</h3>${status}</div><div class="stack" style="margin-top:10px">${body}</div></div>`;
  const table = (heads, rows) => `<div class="table-wrap"><table><thead><tr>${heads.map((x) => `<th>${esc(x)}</th>`).join('')}</tr></thead><tbody>${rows.map((c) => `<tr>${c.map((x) => `<td>${x}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;
  const link = (url, text) => `<button class="btn sm ghost" data-rs-open="${esc(url)}">${icon('external', 'sm')}${esc(text)}</button>`;
  const p = (t) => `<p class="hint" style="margin:0">${t}</p>`;
  /** A step only a person can do: ticked by hand, and shown as that. */
  const manual = (step, extra = '') => `<label class="check-row" style="align-items:flex-start"><input type="checkbox" data-rs-mark="${esc(step)}" ${marks[step] ? 'checked' : ''} /><span>${esc(step)}${extra}${marks[step] ? `<div class="sub">Marked by ${esc(marks[step].by)}, ${esc(fmtDate(marks[step].at))}. Not checked by the app.</div>` : ''}</span></label>`;
  const parts = [];
  const { elevated, elevatedElsewhere } = rs.v;
  if (elevated) parts.push(`<div class="alert warn">${icon('alert', 'sm')}<span><b>Temporary Azure access is on for ${esc(elevated.by)}</b>, since ${esc(fmtDate(elevated.at))}. Run the full check, remove ${esc(short)}'s Azure roles, then turn it off.</span><button class="btn sm" data-rs-elevate="off">Turn off</button></div>`);
  for (const x of elevatedElsewhere || []) {
    const prof = (app.profiles || []).find((q) => q.tenantId.toLowerCase() === x.tenantId.toLowerCase());
    parts.push(`<div class="alert warn">${icon('alert', 'sm')}<span>Temporary Azure access is still on in <b>${esc(x.elevated.tenant)}</b> for ${esc(x.elevated.by)}.</span>${prof ? `<button class="btn sm" data-rs-switch="${esc(prof.id)}">Switch to it</button>` : ''}</div>`);
  }

  parts.push(staffReminder(rs.v.staffPending, ''));

  if (!r) {
    parts.push(card('Start here', '', `${p(`Run the full check for <b>${esc(app.session?.tenantName || 'this tenant')}</b> first. It signs in to Azure too, reads the logs, and takes a few minutes. Results from a saved workbook can't be used, because the app needs to know what's there now.`)}`));
  } else {
    parts.push(`<div class="alert warn">${icon('alert', 'sm')}<span><b>Internal.</b> ${esc(r.tenant)}, last checked in full ${esc(r.collectedLocal)} ${esc(r.zone)}. Evidence of access: <b>${esc(r.evidence)}</b>.</span></div>`);
    parts.push(`<div class="alert info">${icon(r.saved ? 'check' : 'info', 'sm')}<span>${r.saved ? 'Evidence saved.' : rs.v.runId ? 'Save the evidence before you change anything.' : 'The evidence for this check wasn\'t saved and is no longer held. Run the full check again to save it.'}</span>${rs.v.runId && !r.saved ? '<button class="btn sm primary" data-rs-evidence>Save evidence</button>' : ''}<button class="btn sm" data-rs-report>Save report</button></div>`);
    if (rs.problems.length) parts.push(`<div class="alert warn">${icon('alert', 'sm')}<div><b>Couldn't verify everything.</b>${rs.problems.map((x) => `<div class="sub">${esc(x)}</div>`).join('')}</div></div>`);

    // 1. Block
    const blocked = r.blocked.tone === 'good';
    const near = r.nearPolicies.map((x) => p(`<b>${esc(x.name.trim())}</b> doesn't block ${esc(short)}: ${esc(x.why)}.`)).join('');
    const block = blocked ? p(esc(r.blocked.text))
      : r.needs.length ? `${p('The app needs the Policy.Read.All permission to see the policies.')}<div class="mt-row"><button class="btn sm primary" data-rs-grant>Approve and verify</button></div>`
        : r.canBlock ? `${near}<div class="mt-row"><button class="btn sm primary" data-rs-block>${r.blockFix ? `Fix "${esc(r.blockFix.name.trim())}"` : 'Create the block policy'}</button>${link(PORTAL.policies, 'Open policies')}</div>`
          : `${near}${p(r.tier === "Couldn't check" || r.securityDefaults == null ? 'The licence or security defaults couldn\'t be read, so the app can\'t tell whether a policy would work here.' : r.securityDefaults ? `Security defaults are on, and Microsoft doesn't allow Conditional Access policies alongside them. ${r.tier.includes('P') ? 'Use Conditional Access in the menu to replace them safely, with this block included.' : 'Leave them on.'} Remove ${esc(short)}'s roles in the meantime.` : `This tenant doesn't have Entra ID P1, so it can't block ${esc(short)} with a policy. Remove its roles instead.`)}`;
    parts.push(card(`1. Block ${short}`, chip(blocked ? 'Blocked' : r.blocked.tone === 'bad' ? 'Not blocked' : "Couldn't check", blocked ? 'success' : r.blocked.tone === 'bad' ? 'danger' : 'warn'), block));

    // 2. Delegated admin roles
    const gone = r.ended.filter((e) => e.supplier);
    const maybe = r.ended.filter((e) => !e.supplier);
    parts.push(card(`2. ${short}'s delegated admin roles`, gone.length && gone.every((e) => e.left === 0) ? chip('Removed', 'success') : chip('Check by hand', 'warn'),
      `${r.ended.map((e) => p(`${e.supplier ? `<b>${esc(short)}'s group</b>` : `A partner's group (${esc(e.group)})`} lost ${e.roles} role${e.roles === 1 ? '' : 's'} on ${esc(e.local)} ${esc(r.zone)}${e.left ? `, but still holds <b>${e.left}</b>` : ' and holds none now'}.`)).join('') || p('The audit log doesn\'t show any partner roles being removed.')}
      ${maybe.length ? p(`The app learns which groups are ${esc(short)}'s from a tenant where it used Azure. Until then, it can't tell whose this was.`) : ''}
      ${p(`Only the Microsoft 365 admin center shows whether ${esc(short)} is still a partner. Keep your own company's access.`)}
      ${manual(`Checked Partner relationships and removed ${short}'s roles`)}<div class="mt-row">${link(PORTAL.partners, 'Open Partner relationships')}</div>`));

    // 3. Azure roles
    const roles = rsRoles(r);
    const theirs = roles.filter((x) => x.supplier);
    const unread = breachArea(r, /^Azure (role|Lighthouse|subscriptions)/);
    const lighthouse = r.azure.filter((x) => x.section === 'Azure Lighthouse' && x.supplier).length;
    parts.push(card(`3. ${short}'s Azure roles`, theirs.length || lighthouse ? chip(`${theirs.length + lighthouse} to remove`, 'danger') : roles.length ? chip('Review', 'warn') : unread === 'Checked' ? chip('None found', 'success') : chip(unread, 'warn'),
      `${unread === 'Checked' ? '' : p(`${unread === "Couldn't check" ? 'No Azure subscriptions could be read.' : 'Not every subscription could be read.'} There may be roles the app can't see. ${esc(r.checks.find((c) => c.name === 'Azure subscriptions')?.manual || '')}`)}
      ${unread !== 'Checked' && !elevated ? `${p('A Global Administrator can see them all by turning on temporary access, running the full check again, then turning it off.')}<div class="mt-row"><button class="btn sm" data-rs-elevate="on">Turn on temporary access</button></div>` : ''}
      ${lighthouse ? p(`${esc(short)} also has Azure Lighthouse access. Remove it in the Azure portal under Service providers.`) : ''}
      ${roles.length ? table(['Role', 'Whose', 'Where', 'Why', ''], roles.map((x) => [`<b>${esc(x.what)}</b>${sub(x.local)}`, `${x.supplier ? chip(short, 'danger') : chip('Another tenant', 'warn')}${sub(x.principal)}`, `${esc(x.subscription)}${sub(x.target)}`, `${x.label === 'Suspicious' ? chip('Suspicious', 'danger') : ''}${sub(x.why)}`, `<button class="btn sm danger" data-rs-remove="${esc(x.id)}">Remove</button>`])) : p('No roles held by another tenant\'s group are left in what the app could read.')}
      ${theirs.length > 1 ? `<div class="mt-row"><button class="btn sm danger" data-rs-remove-all>Remove all ${theirs.length} of ${esc(short)}'s</button></div>` : ''}`));

    // 4. Key Vaults
    const vaults = r.azure.filter((x) => x.section === 'Key Vault');
    const asked = r.signins.filter((x) => x.vault && x.label === 'Suspicious').length;
    const vaultRead = breachArea(r, /^(Key Vaults|Azure subscriptions)/);
    if (vaults.length || asked) {
      const step = 'Rotated every secret, key and certificate in the vaults';
      parts.push(card('4. Key Vaults', asked ? (marks[step] ? chip('Marked as rotated', '') : chip('Rotate the secrets', 'danger')) : chip('Review', 'warn'),
        `${asked ? `<div class="alert error">${icon('alert', 'sm')}<span>${asked} suspicious ${short} sign-in${asked === 1 ? '' : 's'} asked for Key Vault. Treat every secret in these vaults as stolen. The app can't read or change secrets, so rotate them by hand.</span></div>` : ''}
        ${vaults.length ? table(['Vault', 'Logging', 'What that means', ''], vaults.map((x) => [`<b>${esc(x.what)}</b>${sub(x.subscription)}`, chip(x.result, x.result === 'Logging on' ? 'success' : 'warn'), esc(x.why), x.result === 'Logging off' ? `<button class="btn sm" data-rs-log="${esc(x.target)}" data-name="${esc(x.what)}">Turn on logging</button>` : ''])) : ''}
        ${manual(step)}<div class="mt-row">${link(PORTAL.vaults, 'Open Key vaults')}</div>`));
    } else {
      parts.push(card('4. Key Vaults', vaultRead === 'Checked' ? chip('None found', 'success') : chip(vaultRead, 'warn'), p(vaultRead === 'Checked' ? 'No Key Vaults in any subscription.' : 'No Key Vaults in what the app could read.')));
    }

    // 5. Other resources with keys or passwords
    const keys = r.azure.filter((x) => x.section === 'Keys to rotate').sort((a, b) => Number(!!b.reach) - Number(!!a.reach));
    const reached = keys.filter((x) => x.reach);
    const keyMark = (x) => `Dealt with the keys on ${x.what} (${x.target})`;
    const todo = reached.filter((x) => !marks[keyMark(x)]).length;
    const keyRead = breachArea(r, /^Azure (resources|subscriptions)/);
    const where = (x) => `https://portal.azure.com/#@${r.tenantId}/resource${x.target}`;
    const keyTable = (list) => table(['Resource', 'What to rotate or check', 'Done', ''], list.map((x) => [`<b>${esc(x.what)}</b>${sub(x.detail)}${sub(x.subscription)}`, esc(x.why),
      `<input type="checkbox" aria-label="Done: ${esc(x.what)}" data-rs-mark="${esc(keyMark(x))}" ${marks[keyMark(x)] ? 'checked' : ''} />${marks[keyMark(x)] ? `<div class="sub">${esc(marks[keyMark(x)].by)}, ${esc(fmtDate(marks[keyMark(x)].at))}</div>` : ''}`, link(where(x), 'Open')]));
    const others = keys.filter((x) => !x.reach);
    parts.push(card('5. Other Azure keys and passwords', todo ? chip(`${todo} to rotate`, 'danger') : reached.length ? chip('All marked', '') : keyRead !== 'Checked' ? chip(keyRead, 'warn') : keys.length ? chip('Review', 'warn') : chip('None found', 'success'),
      `${keyRead === 'Checked' ? '' : p(keyRead === "Couldn't check" ? 'No Azure resources could be read.' : 'Not every subscription could be read, so there may be more.')}
      ${reached.length && theirs.length ? `<div class="alert warn">${icon('alert', 'sm')}<span>Remove ${esc(short)}'s Azure roles first, or it can get the new keys too.</span></div>` : ''}
      ${reached.length ? `${p(`${esc(short)} could manage these, which can be enough to get their keys or reset their passwords. The app can't tell whether it did. Anything that uses an old key stops working, so update it as you go.`)}${keyTable(reached)}` : ''}
      ${others.length ? `<details><summary class="hint">${others.length} more with keys or passwords, where the app found no ${esc(short)} role</summary><div style="margin-top:10px">${p(`If ${esc(short)} had a role that was removed outside the app, treat these the same way.`)}${keyTable(others)}</div></details>` : ''}
      ${keys.length ? p('This covers the common kinds of resource, not every kind.') : keyRead === 'Checked' ? p('None of the common kinds of resource that hold keys.') : ''}`));

    // 6. The rest of the report's actions, for a person to work through
    const rest = r.actions.filter((a) => !/^(Block|Azure roles|Key Vault)/.test(a.step) && !/Save evidence/.test(a.what));
    const open = rest.filter((a) => !marks[a.what]).length;
    parts.push(card('6. Check by hand', open ? chip(`${open} left`, 'warn') : chip('All marked', ''),
      `${p('The app can\'t judge these. Tick each one when you\'ve done it: your name and the time are kept.')}${rest.map((a) => manual(a.what, ` ${chip(a.priority, breachTone(a.priority))}<div class="sub">${esc(a.why)} ${esc(a.where)}</div>`)).join('')}`));
  }

  if (log.length) {
    parts.push(card('Record', '', `${p('What was done in this tenant from this computer. It\'s also in the activity log.')}${table(['When', 'What', 'Result', 'Detail', 'Who'], log.slice().reverse().map((x) => [esc(fmtDate(x.at)), esc(x.what), chip(x.result, { 'Done and verified': 'success', Failed: 'danger', 'Sent, not verified yet': 'warn' }[x.result]), `<span class="sub">${esc(x.detail)}</span>`, esc(x.by)]))}`));
  }
  if (checked.length) {
    parts.push(card('Tenants checked since the app opened', '', `${p(`Azure is only read when you run the check from this page or for one tenant.`)}${table(['Tenant', 'Evidence', `${short} blocked`, `${short}'s Azure roles`, 'Checked', ''], checked.map((c) => {
      const here = c.tenantId.toLowerCase() === app.session?.tenantId?.toLowerCase();
      const prof = (app.profiles || []).find((x) => x.tenantId.toLowerCase() === c.tenantId.toLowerCase());
      return [`<b>${esc(c.tenant)}</b>`, chip(c.evidence, breachTone(c.evidence)), c.blocked.tone === 'good' ? chip('Yes', 'success') : c.blocked.tone === 'bad' ? chip(c.canBlock ? 'No' : 'No, can\'t use a policy', 'danger') : chip("Couldn't check", 'warn'),
        c.roles ? chip(`${c.roles} left`, 'danger') : c.azure === 'Checked' ? chip('None found', 'success') : chip(c.azure, 'warn'), `${esc(c.collected)} ${esc(c.zone)}`,
        here ? chip('Open', '') : prof ? `<button class="btn sm" data-rs-switch="${esc(prof.id)}">Switch to it</button>` : ''];
    }))}`));
  }
  $('#rs-body').innerHTML = parts.join('');
}
function initRespond() {
  $('#rs-run').addEventListener('click', runRespondCheck);
  $('#rs-verify').addEventListener('click', async () => {
    if (await rsDo('Reading the policies, roles and vaults again…', 'respond_verify')) toast(rs.problems.length ? 'Verified what could be read' : 'Read again: the page shows what\'s there now', rs.problems.length ? 'info' : 'success');
  });
  $('#rs-body').addEventListener('click', async (e) => {
    const b = e.target.closest('button');
    if (!b || rs.busy) return;
    const d = b.dataset;
    if ('rsBlock' in d) respondBlock();
    else if (d.rsRemove) respondRemove([d.rsRemove]);
    else if ('rsEvidence' in d) respondEvidence();
    else if ('rsReport' in d) saveReport(breachBook(rs.v.report));
    else if ('rsRemoveAll' in d) respondRemove(rsRoles(rs.v.report).filter((x) => x.supplier).map((x) => x.id));
    else if (d.rsElevate) respondElevate(d.rsElevate === 'on');
    else if (d.rsLog) respondLogging(d.rsLog, d.name);
    else if (d.rsOpen) invoke('open_url', { url: d.rsOpen }).catch((err) => toast(String(err), 'error'));
    else if (d.rsSwitch) switchTo(d.rsSwitch);
    else if ('rsGrant' in d && await approvePermission('Policy.Read.All')) rsDo('Reading the policies again…', 'respond_verify');
  });
  $('#rs-body').addEventListener('change', async (e) => {
    const step = e.target.dataset.rsMark;
    if (step) await rsDo('Saving…', 'respond_mark', { step, done: e.target.checked });
  });
}

// ------------------------------------------------------------------ dot points for a ticket
/** What was done in this tenant, and what's left, as plain dot points. `audit` is the activity log, newest first. */
function changesText(state, audit, session) {
  const { log, marks, report: r, short, elevated } = state;
  const tidy = (t) => t.replaceAll('Tenant Toolkit: ', '').replace(/ \(\/[^)]*\)/g, '').trim();
  const ends = { 'Done and verified': '', 'Sent, not verified yet': ', not verified yet' };
  const at = (x, extra = '') => ` (${fmtDate(x.at || x.time)}${extra})`;
  const done = [];
  const failed = [];

  const rows = log.map((x) => ({ ...x }));
  for (const [i, x] of rows.entries()) {
    if (/^Marked as/.test(x.what) || /^It was /.test(x.detail)) continue;
    const later = rows.slice(i + 1);
    const detail = tidy(x.detail);
    if (x.result === 'Failed') {
      if (!later.some((y) => y.what === x.what && y.result !== 'Failed' && x.detail.startsWith(y.detail))) failed.push(`${x.what}: ${detail}${at(x)}`);
      continue;
    }
    // A role that only showed as gone later is one job, not two.
    const gone = /Remove .*Azure role/.test(x.what) && later.find((y) => y.what === 'Azure role is gone' && x.detail.startsWith(y.detail));
    if (x.what === 'Azure role is gone' && rows.slice(0, i).some((y) => /Remove .*Azure role/.test(y.what) && y.result !== 'Failed' && y.detail.startsWith(x.detail))) continue;
    const when = at(x, gone ? '' : ends[x.result] ?? '');
    const role = detail.replace(/ for [0-9a-f-]{36} on /i, ' on ');
    if (x.what === 'Create the block policy') done.push(`Created Conditional Access policy "${detail}"${when}`);
    else if (x.what === 'Fix the block policy') done.push(`Fixed Conditional Access policy "${detail}" so it blocks all resources${when}`);
    else if (/^Remove .*Azure role/.test(x.what)) done.push(`${x.what.replace('Remove', 'Removed')}: ${role}${when}`);
    else if (x.what === 'Azure role is gone') done.push(`Confirmed this Azure role is gone: ${role}${when}`);
    else if (x.what === 'Turn on Key Vault logging') done.push(`Turned on Key Vault logging: ${detail.split(' to ')[0].split('/').pop()}${when}`);
    else if (/^Turn o(n|ff) temporary/.test(x.what)) done.push(`${x.what.replace('Turn', 'Turned')}${when}`);
    else done.push(`${x.what}: ${detail}${when}`);
  }

  const CREATE = 'Create Conditional Access policies (off)';
  const SWITCH = 'Move from security defaults to Conditional Access';
  const UNDO = 'Go back to security defaults';
  const OFF = 'Turn off Conditional Access policies';
  const ca = audit.filter((x) => [CREATE, SWITCH, UNDO, OFF].includes(x.action) && String(x.tenantId).toLowerCase() === session.tenantId.toLowerCase() && !/^NEEDS_PERMISSION|^Already done|were already on/.test(x.detail)).reverse();
  for (const [i, x] of ca.entries()) {
    const later = ca.slice(i + 1);
    if (x.outcome !== 'success') {
      if (!later.some((y) => y.action === x.action && y.outcome === 'success')) failed.push(`${x.action}: ${tidy(x.detail)}${at(x)}`);
      continue;
    }
    const names = tidy(x.detail.split(/(?:Turned on|Turned off|turned off): /)[1] || '').split('. Emergency accounts')[0].split(', ').filter(Boolean);
    const sub = names.map((n) => `\n  - ${n}`).join('');
    if (x.action === OFF) done.push(`Turned off these Conditional Access policies${at(x)}:${sub}`);
    else if (x.action === UNDO) done.push(`Went back to security defaults and turned the policies off${at(x)}`);
    else if (x.action === SWITCH) done.push(`${/Security defaults are off/.test(x.detail) ? 'Turned off security defaults and turned on' : 'Turned on'} these Conditional Access policies${at(x)}:${sub}`);
    else if (!later.some((y) => y.action === SWITCH && y.outcome === 'success')) done.push(`Created these Conditional Access policies, not turned on yet${at(x)}:${sub}`);
  }
  for (const [step, m] of Object.entries(marks)) done.push(`${tidy(step).replace(/\.$/, '')}${at(m, ', done by hand')}`);

  const left = [];
  if ((state.staffPending || []).some((x) => x.tenantId.toLowerCase() === session.tenantId.toLowerCase())) left.push('Get staff registered for MFA, then turn it on for them. Only admins need it now');
  if (elevated) left.push(`Turn off temporary Azure access for ${elevated.by}`);
  if (r) {
    if (r.blocked.tone === 'bad') left.push(r.canBlock ? `Block ${short} with a Conditional Access policy` : r.securityDefaults ? `Move to Conditional Access so ${short} can be blocked` : `${short} can't be blocked with a policy in this tenant (${r.tier})`);
    else if (r.blocked.tone !== 'good') left.push(`Check whether a policy blocks ${short}: the app couldn't read this`);
    const theirs = rsRoles(r).filter((x) => x.supplier).length;
    if (theirs) left.push(`Remove ${theirs} Azure role${theirs === 1 ? '' : 's'} held by ${short}`);
    if (r.azure.some((x) => x.section === 'Azure Lighthouse' && x.supplier)) left.push(`Remove ${short}'s Azure Lighthouse access`);
    if (breachArea(r, /^Azure (role|Lighthouse|subscriptions)/) !== 'Checked') left.push('Check Azure with an account that can see every subscription');
    if (!marks[`Checked Partner relationships and removed ${short}'s roles`]) left.push('Check Partner relationships in the Microsoft 365 admin center');
    if (r.signins.some((x) => x.vault && x.label === 'Suspicious') && !marks['Rotated every secret, key and certificate in the vaults']) left.push('Rotate every secret, key and certificate in the Key Vaults');
    const keys = r.azure.filter((x) => x.reach && !marks[`Dealt with the keys on ${x.what} (${x.target})`]);
    if (keys.length) left.push(`Rotate keys and passwords on: ${keys.map((x) => x.what).join(', ')}`);
    r.actions.filter((a) => !/^(Block|Azure roles|Key Vault)/.test(a.step) && !/Save evidence/.test(a.what) && !marks[a.what]).forEach((a) => left.push(a.what.replace(/\.$/, '')));
  } else if (log.length || Object.keys(marks).length) left.push('Run the Synnex check again to confirm what\'s left');

  const part = (title, list) => (list.length ? `\n${title}\n${list.map((x) => `- ${x}`).join('\n')}\n` : '');
  return `${session.tenantName || 'Tenant'}: security changes\n${part('Done', done) || '\nNothing has been changed from this computer yet.\n'}${part("Didn't work", failed)}${part('Still to do', left)}`.trim();
}
async function changesModal() {
  let text;
  try {
    const [state, audit] = await Promise.all([invoke('respond_state'), invoke('read_audit', { limit: 5000 })]);
    text = changesText(state, audit, app.session);
  } catch (e) { toast(String(e), 'error'); return; }
  const v = await openModal({
    title: 'Copy for ticket', wide: true,
    body: `<p>Covers the Synnex response and Conditional Access pages. Only includes changes made with this app on this computer. Edit it here if you need to.</p><textarea id="ticket-text" rows="18" style="width:100%" spellcheck="false">${esc(text)}</textarea>`,
    actions: [{ label: 'Close', value: null }, { label: 'Copy', kind: 'primary', value: (m) => $('#ticket-text', m).value }],
  });
  if (v) copy(v);
}

// ------------------------------------------------------------------ security defaults to Conditional Access
const cs = { v: null, busy: false, keep: null, optional: null, adminsOnly: false, staff: [] };

async function csDo(text, cmd, args = {}, done = '') {
  if (cs.busy) return false;
  cs.busy = true;
  $('#cs-run').disabled = true;
  $$('#cs-body button, #cs-body input').forEach((b) => { b.disabled = true; });
  $('#cs-status').innerHTML = `<div class="picker-msg"><span class="spinner sm"></span><span>${esc(text)}</span></div>`;
  let error = null;
  try { cs.v = await invokeWithPermission(cmd, args); } catch (e) {
    error = errText(e);
    // What's there now matters most after a failure.
    if (cs.v && cmd !== 'ca_switch_check') { try { cs.v = await invoke('ca_switch_check'); } catch { cs.v = null; } }
  }
  try { cs.staff = (await invoke('respond_state')).staffPending || []; } catch { /* keep the last list */ }
  if (cs.v && cs.staff.some((x) => x.tenantId.toLowerCase() === cs.v.tenantId.toLowerCase()) && !cs.v.policies.find((x) => x.key === 'all').exists) cs.adminsOnly = true;
  cs.busy = false;
  $('#cs-run').disabled = false;
  $('#cs-status').innerHTML = error ? breachError(error) : '';
  drawCaSwitch();
  if (!error && done) toast(done, 'success');
  return !error;
}
/** Tenants where staff still have no MFA policy, other than `here`. */
function staffReminder(list, here) {
  return (list || []).filter((x) => x.tenantId.toLowerCase() !== here).map((x) => {
    const prof = (app.profiles || []).find((q) => q.tenantId.toLowerCase() === x.tenantId.toLowerCase());
    return `<div class="alert warn">${icon('alert', 'sm')}<span><b>${esc(x.tenant)}</b> only requires MFA for admins, since ${esc(fmtDate(x.at))}. Staff aren't covered yet.</span>${prof ? `<button class="btn sm" data-rs-switch="${esc(prof.id)}">Switch to it</button>` : ''}</div>`;
  }).join('');
}
async function openCaSwitch() {
  drawCaSwitch();
  try {
    app.profiles = await invoke('list_profiles');
    cs.staff = (await invoke('respond_state')).staffPending || [];
  } catch { return; }
  if (!cs.busy) drawCaSwitch();
}
function drawCaSwitch() {
  const v = cs.v;
  const chip = (t, tone) => `<span class="chip ${tone || ''}">${esc(t)}</span>`;
  const card = (title, status, body) => `<div class="card card-pad"><div class="mt-row"><h3 style="margin:0">${esc(title)}</h3>${status}</div><div class="stack" style="margin-top:10px">${body}</div></div>`;
  const p = (t) => `<p class="hint" style="margin:0">${t}</p>`;
  const alert = (tone, t) => `<div class="alert ${tone}">${icon(tone === 'info' ? 'info' : 'alert', 'sm')}<div>${t}</div></div>`;
  if (!v) {
    const here = cs.staff.find((x) => x.tenantId.toLowerCase() === app.session?.tenantId?.toLowerCase());
    $('#cs-body').innerHTML = staffReminder(cs.staff, app.session?.tenantId?.toLowerCase()) + card('Start here', '', (here ? alert('warn', '<b>Only admins need MFA here.</b> Staff aren\'t covered yet.') : '') + p(`Check <b>${esc(app.session?.tenantName || 'this tenant')}</b> first. The check doesn't change anything.`));
    return;
  }
  const staff = v.policies.find((x) => x.key === 'all');
  // Admins only is a first step for a tenant with nothing. It can't stand in for security defaults.
  const canLimit = !v.defaultsOn && !staff.on;
  const limited = canLimit && cs.adminsOnly;
  const partial = canLimit && v.policies.some((x) => x.key === 'admins' && x.on);
  const inScope = v.policies.filter((x) => !limited || x.key !== 'all');
  const needed = inScope.filter((x) => !x.optional);
  const created = needed.every((x) => x.exists);
  const made = inScope.filter((x) => x.exists);
  const live = created && made.every((x) => x.on) && !v.defaultsOn;
  if (!cs.keep) cs.keep = new Set(v.excluded || []);
  if (!cs.optional) cs.optional = new Set(v.policies.filter((x) => x.optional && x.key === 'supplier').map((x) => x.key).concat(v.device && !v.device.length ? ['device'] : []));
  const parts = [staffReminder(cs.staff, v.tenantId.toLowerCase())];

  parts.push(card(v.tenant, partial ? chip('Admins only: staff have no MFA policy', 'warn') : live ? chip('On Conditional Access', 'success') : v.defaultsOn ? chip('On security defaults', '') : chip('Security defaults off', 'warn'),
    `${p(`Licence: <b>${esc(v.tier)}</b>. Checked ${esc(fmtDate(v.at))}.`)}
    ${v.premium ? '' : alert('warn', v.tier === "Couldn't check" ? "<b>The licence couldn't be read</b>, so the app can't tell whether this tenant can use Conditional Access." : '<b>Keep security defaults on.</b> Conditional Access needs Entra ID P1 or P2, and this tenant has neither. A licence bought today can take a while to show.')}
    ${partial ? alert('warn', `<b>Staff aren't covered.</b> A stolen password is still enough to get into their email${v.others.length ? `, unless one of your other policies covers them: ${v.others.map((x) => esc(x)).join(', ')}` : ''}. When they're registered for MFA, choose <b>Everyone</b> in step 3 to add them.`) : ''}
    ${!v.defaultsOn && !live && !partial ? alert('warn', `Security defaults are off${v.others.length ? `, and other policies are on: ${v.others.map((x) => esc(x)).join(', ')}` : ' and no other policy is on, so <b>nothing may be asking for MFA here</b>'}.`) : ''}
    ${v.notes.map((n) => alert('warn', esc(n))).join('')}`));

  const list = (rows, draw) => (rows.length ? `<details><summary class="hint">Show ${rows.length}</summary><div class="sub" style="margin-top:6px">${rows.slice(0, 300).map(draw).join('<br>')}${rows.length > 300 ? `<br>and ${rows.length - 300} more` : ''}</div></details>` : '');
  const person = (u) => `${esc(u.upn)}${u.auto ? ' <b>(looks like a device or script)</b>' : ''}`;
  const use = (x) => `${esc(x.user)}: ${esc(x.app || 'Unknown app')}, ${x.count} time${x.count === 1 ? '' : 's'}, last ${esc(fmtDate(x.last))}`;
  const row = (what, status, why, more) => `<tr><td><b>${esc(what)}</b></td><td>${status}</td><td>${esc(why)}${more || ''}</td></tr>`;
  const couldnt = chip("Couldn't check", 'warn');
  // With admins only, the MFA policies touch admins and anyone using Azure tools.
  const ropc = v.ropc && limited && v.mfaRead ? v.ropc.filter((x) => x.admin || /azure/i.test(x.app)) : v.ropc;
  const noMfa = limited ? v.noMfa.filter((x) => x.admin) : v.noMfa;
  parts.push(card('1. What could stop working', '', `<div class="table-wrap"><table><thead><tr><th>Check</th><th>Found</th><th>What it means</th></tr></thead><tbody>
    ${ropc ? row('Signing in with just a password', chip(String(ropc.length), ropc.length ? 'danger' : 'success'), ropc.length ? 'Scripts or tools that send a password can\'t do MFA. These will stop working: change them first.' : limited ? `None from admins or Azure tools in the last 7 days.${v.ropc.length ? ` ${v.ropc.length} other${v.ropc.length === 1 ? '' : 's'} will stop working once staff are covered.` : ''}` : 'No script-style sign-ins in the last 7 days.', list(ropc, use)) : row('Signing in with just a password', couldnt, 'Look in the sign-in log for authentication protocol ROPC.')}
    ${v.mfaRead && v.usersRead ? row(limited ? 'Admins not registered for MFA' : 'Not registered for MFA', chip(String(noMfa.length), noMfa.length ? 'warn' : 'success'), noMfa.length ? 'People will be asked to register at their next sign-in. Devices, scripts and shared accounts will stop working. Shared mailboxes that nobody signs in to aren\'t affected.' : limited ? 'Every admin has registered.' : 'Every enabled account has registered.', list(noMfa, person)) : row('Not registered for MFA', couldnt, 'See the note above.')}
    ${v.defaultsOn ? '' : v.legacy ? row('Old sign-in methods', chip(String(v.legacy.length), v.legacy.length ? 'danger' : 'success'), v.legacy.length ? 'These will stop working for everyone, not just admins. They\'re often scanners or apps that send email with a password.' : 'None in the last 7 days.', list(v.legacy, use)) : row('Old sign-in methods', couldnt, 'Look in the sign-in log for client apps such as IMAP, POP and Authenticated SMTP. The policies block them for everyone.')}
    ${v.device ? row('Device code sign-ins', chip(String(v.device.length), v.device.length ? 'warn' : 'success'), v.device.length ? 'These stop working if you add the device code policy.' : 'None in the last 7 days.', list(v.device, use)) : row('Device code sign-ins', couldnt, 'Look in the sign-in log for authentication protocol device code.')}
    ${v.usersRead ? row('No Entra ID P1 licence', chip(`${v.noLicence.length} of ${v.people}`, v.noLicence.length ? 'warn' : 'success'), v.noLicence.length ? 'The policies still apply to them, but Microsoft\'s terms need a licence for each person covered. Shared mailboxes may be in this list.' : 'Every enabled account has one.', list(v.noLicence, person)) : row('Entra ID P1 licences', couldnt, 'See the note above.')}
    </tbody></table></div>${p(`${v.defaultsOn ? 'Security defaults already block old sign-in methods such as IMAP and POP, so that doesn\'t change. ' : ''}Test any scanner or app that sends email after the switch.`)}`));

  const lockKeep = !!v.excluded;
  parts.push(card('2. Emergency account', cs.keep.size ? chip(`${cs.keep.size} chosen`, 'success') : chip('Choose one', 'warn'),
    `${p('Left out of the policies, so a mistake can\'t lock everyone out. Use a cloud-only account that nobody uses day to day, with a long password and a passkey or security key. Microsoft asks for MFA in its admin portals whatever these policies say.')}
    ${lockKeep ? p('The policies already exist, so change this in Entra now.') : ''}
    ${v.admins.length ? v.admins.map((a) => `<label class="check-row"><input type="checkbox" data-cs-keep="${esc(a.id)}" ${cs.keep.has(a.id) ? 'checked' : ''} ${lockKeep ? 'disabled' : ''} /><span>${esc(a.name)} <span class="sub">${esc(a.upn)}</span> ${a.me ? chip('You', '') : ''} ${a.mfa === true ? '' : chip(a.mfa === false ? 'No MFA registered' : 'MFA unknown', 'warn')}</span></label>`).join('') : p('No standing Global Administrators could be read. Admins who only activate the role with PIM aren\'t listed.')}
    ${v.admins.some((a) => a.me && cs.keep.has(a.id)) ? alert('warn', 'You chose your own account. An everyday account shouldn\'t skip MFA: use a separate one.') : ''}`));

  const changed = made.filter((x) => !x.sound);
  const pending = inScope.filter((x) => !x.exists && (!x.optional || cs.optional.has(x.key)));
  parts.push(card('3. Create the policies, turned off', created ? chip(live ? 'On' : 'Created', 'success') : chip('To do', 'warn'),
    `${canLimit ? `<div class="stack" style="gap:4px"><label class="check-row"><input type="radio" name="cs-scope" data-cs-scope="all" ${limited ? '' : 'checked'} /><span><b>Everyone</b><div class="sub">Staff and admins need MFA. This is what you should end up with.</div></span></label>
      <label class="check-row"><input type="radio" name="cs-scope" data-cs-scope="admins" ${limited ? 'checked' : ''} /><span><b>Admins only for now</b><div class="sub">Staff aren't asked for MFA, unless they use Azure tools. Old sign-in methods are still blocked for everyone.</div></span></label></div>` : ''}
    <div class="table-wrap"><table><thead><tr><th></th><th>Policy</th><th>State</th></tr></thead><tbody>${inScope.map((x) => `<tr><td><input type="checkbox" aria-label="${esc(x.name)}" data-cs-opt="${esc(x.key)}" ${!x.optional || x.exists || cs.optional.has(x.key) ? 'checked' : ''} ${!x.optional || x.exists ? 'disabled' : ''} /></td><td><b>${esc(x.name)}</b><div class="sub">${esc(x.what)}</div></td><td>${!x.exists ? chip('Not created', '') : !x.sound ? chip('Changed in Entra', 'danger') : x.on ? chip('On', 'success') : chip('Off', '')}</td></tr>`).join('')}</tbody></table></div>
    ${changed.length ? alert('warn', 'A policy was changed in Entra and no longer does what security defaults did. Delete it there, then create it again here.') : ''}
    ${pending.length && v.premium ? `<div class="mt-row"><button class="btn sm primary" data-cs-create ${cs.keep.size ? '' : 'disabled'}>Create ${pending.length} ${pending.length === 1 ? 'policy' : 'policies'}, turned off</button>${cs.keep.size ? '' : '<span class="hint">Choose an emergency account first.</span>'}</div>` : ''}
    <div class="mt-row"><button class="btn sm ghost" data-cs-open="${esc(PORTAL.policies)}">${icon('external', 'sm')}Review them in Entra</button></div>`));

  const waiting = made.filter((x) => !x.on);
  parts.push(card('4. Switch over', live ? chip('Done and verified', 'success') : chip('To do', 'warn'),
    live && partial ? `${p('Admins need MFA now. Sign in as an admin to test it, and test any scanner that sends email.')}<div class="mt-row"><button class="btn sm danger" data-cs-off>Turn these policies off</button></div>`
      : live ? `${p('Security defaults are off and the policies are on. Now sign in as a normal user and as an admin, test a scanner and any partner access, and keep this page open until you have.')}
      ${v.others.length ? p(`To go back, turn these off in Entra first, because Microsoft doesn't allow security defaults with other policies on: ${v.others.map((x) => esc(x)).join(', ')}.`) : '<div class="mt-row"><button class="btn sm danger" data-cs-undo>Undo: go back to security defaults</button></div>'}`
      : `${p(`${v.defaultsOn ? 'Turns security defaults off, then turns the policies on straight away.' : 'Turns the policies on.'} Then it reads everything back. If any step fails, it puts things back the way they were.`)}
      ${created && !changed.length ? `<div class="mt-row"><button class="btn sm primary" data-cs-switch>${v.defaultsOn ? 'Switch to Conditional Access' : `Turn on ${waiting.length} ${waiting.length === 1 ? 'policy' : 'policies'}`}</button></div>` : p(changed.length ? 'Replace the changed policy first.' : 'Create the policies first.')}`));
  $('#cs-body').innerHTML = parts.join('');
}
async function csSwitch() {
  const v = cs.v;
  const adminsOnly = !v.defaultsOn && cs.adminsOnly;
  const noMfa = adminsOnly ? v.noMfa.filter((x) => x.admin) : v.noMfa;
  const ropc = v.ropc && adminsOnly && v.mfaRead ? v.ropc.filter((x) => x.admin || /azure/i.test(x.app)) : v.ropc;
  const risk = [v.legacy?.length && `<b>${v.legacy.length}</b> old-style sign-in${v.legacy.length === 1 ? '' : 's'} will stop working`, ropc?.length && `<b>${ropc.length}</b> script-style sign-in${ropc.length === 1 ? '' : 's'} will stop working`, noMfa.length && `<b>${noMfa.length}</b> ${adminsOnly ? 'admin' : 'account'}${noMfa.length === 1 ? ' isn\'t' : 's aren\'t'} registered for MFA`, (!v.ropc || !v.mfaRead || (!v.defaultsOn && !v.legacy)) && 'some checks couldn\'t be done'].filter(Boolean);
  if (!(await confirmModal({
    title: v.defaultsOn ? 'Switch to Conditional Access?' : 'Turn the policies on?',
    body: `${v.defaultsOn ? 'Security defaults go off and these policies go on. For a few seconds in between, neither protects this tenant.' : 'These policies go on.'}
      <ul>${v.policies.filter((x) => x.exists && !x.on && (!adminsOnly || x.key !== 'all')).map((x) => `<li>${esc(x.name)}</li>`).join('')}</ul>
      ${risk.length ? `Before you go on: ${risk.join(', ')}.<br><br>` : ''}${adminsOnly ? 'Only admins, and anyone using Azure tools, will need MFA. <b>Staff still won\'t be protected by it.</b>' : 'Everyone will need MFA.'} Pick a quiet time, and don't close the app until it finishes.`,
    confirm: v.defaultsOn ? 'Switch over' : 'Turn on', danger: true,
  }))) return;
  await csDo('Switching over… Keep the app open. This can take a minute.', 'ca_switch_on', { tenantId: v.tenantId, adminsOnly }, adminsOnly ? 'Verified: on for admins. Staff aren\'t covered yet.' : 'Verified: the policies are on');
}
function initCaSwitch() {
  const run = () => { cs.keep = null; cs.optional = null; cs.adminsOnly = false; return csDo('Reading policies, licences, MFA registration and sign-ins…', 'ca_switch_check'); };
  $('#cs-run').addEventListener('click', run);
  $('#cs-body').addEventListener('change', (e) => {
    const { csKeep, csOpt, csScope } = e.target.dataset;
    if (csScope) { cs.adminsOnly = csScope === 'admins'; drawCaSwitch(); return; }
    const set = csKeep ? cs.keep : csOpt ? cs.optional : null;
    if (!set) return;
    if (e.target.checked) set.add(csKeep || csOpt); else set.delete(csKeep || csOpt);
    drawCaSwitch();
  });
  $('#cs-body').addEventListener('click', async (e) => {
    const d = e.target.closest('button')?.dataset;
    if (!d || cs.busy) return;
    const { v } = cs;
    if (d.csOpen) invoke('open_url', { url: d.csOpen }).catch((err) => toast(String(err), 'error'));
    else if ('csCreate' in d) {
      const who = v.admins.filter((a) => cs.keep.has(a.id)).map((a) => a.upn).join(', ');
      if (await confirmModal({ title: 'Create the policies, turned off?', body: `They don't do anything until you switch over. <b>${esc(who)}</b> will be left out of the MFA and legacy sign-in policies.`, confirm: 'Create policies' })) {
        await csDo('Creating the policies…', 'ca_switch_create', { tenantId: v.tenantId, keepOut: [...cs.keep], optional: [...cs.optional], adminsOnly: !v.defaultsOn && cs.adminsOnly }, 'Verified: created and turned off');
      }
    } else if (d.rsSwitch) switchTo(d.rsSwitch);
    else if ('csSwitch' in d) csSwitch();
    else if ('csOff' in d) {
      if (await confirmModal({ title: 'Turn these policies off?', body: `Admins won't need MFA, and nothing will protect sign-ins here${v.policies.some((x) => x.key === 'supplier' && x.on) ? '. Synnex stays blocked' : ''}. Security defaults stay off.`, confirm: 'Turn off', danger: true })) await csDo('Turning the policies off…', 'ca_switch_off', { tenantId: v.tenantId }, 'Verified: the policies are off');
    }
    else if ('csUndo' in d && await confirmModal({ title: 'Go back to security defaults?', body: `The policies go off, then security defaults go on. For a few seconds in between, neither protects this tenant.${v.policies.some((x) => x.key === 'supplier' && x.on) ? ' <b>Synnex will no longer be blocked.</b>' : ''}`, confirm: 'Go back', danger: true })) {
      await csDo('Going back to security defaults… Keep the app open.', 'ca_switch_undo', { tenantId: v.tenantId }, 'Verified: security defaults are on');
    }
  });
}

const REPORTS = [
  { group: 'People and access' },
  { id: 'users', icon: 'users', title: 'Users report', text: 'Every account with its status (active, blocked or deleted), last sign-in, licence and mailbox type. Can include offboarded users still in the recycle bin.', run: () => exportUsersModal() },
  { id: 'apps', icon: 'key', title: 'App access', text: 'Apps that sign in with Entra ID, who is assigned to each and when they last signed in.', run: () => appAccessModal() },
  { group: 'Security' },
  { id: 'security', icon: 'shield', title: 'Security posture', text: 'MFA registration, admins without MFA, how MFA is enforced, legacy authentication, global admins, inactive guests and Secure Score, each marked Good, Review or At risk.', run: () => securityReportModal() },
  { id: 'defender', icon: 'alert', title: 'Defender vulnerabilities', text: 'Vulnerabilities Microsoft Defender for Business has found on devices: critical and high first, known exploits, new in the last 3 months, the fix for each, and recent fixes.', run: () => defenderReportModal() },
  { id: 'forwarding', icon: 'mail', title: 'External forwarding', text: 'Mailboxes and inbox rules that send email outside the organisation, rules that hide or delete mail, and whether the outbound policy blocks it. Turn them off from the report.', run: () => forwardingReportModal() },
  { id: 'breach', icon: 'alert', title: 'Supplier breach check', text: 'Synnex Australia\'s access to a tenant, any sign of misuse, what has changed since December 2026, and what to do about it. Internal: not for clients. Can run for several tenants.', run: () => breachReportModal() },
  { group: 'Billing' },
  { id: 'billing', icon: 'list', title: 'Billing snapshot', text: 'Active Microsoft 365 and Azure subscriptions, ones with nothing assigned or nothing in them, renewals, who is billed, payment methods, Azure credits and the last 12 months of invoices.', run: () => billingReportModal() },
  { group: 'Mail and storage' },
  { id: 'storage', icon: 'inbox', title: 'Mailbox and OneDrive storage', text: 'Mailboxes and OneDrives that are nearly full or filling up, and big mailboxes without an online archive, which you can turn on from the report.', run: () => storageReportModal() },
  { group: 'Devices' },
  { id: 'devices', icon: 'laptop', title: 'Device report', text: 'Laptops and desktops with primary user, serial, OS version, compliance, encryption, enrolment and check-in dates, and fully or partially managed.', run: () => deviceReportModal() },
  { id: 'lifecycle', icon: 'clock', title: 'Device lifecycle', text: 'Windows 10 and Windows 11 versions past or near end of support, Macs behind the latest macOS, Intel Macs that can\'t update further, and computers 4+ years old.', run: () => lifecycleReportModal() },
  { id: 'checks', icon: 'shield', title: 'Compliance checks', text: 'Pass or fail per device for OS updates, encryption, endpoint protection, password complexity and screen lock. BYOD devices, computers, or corporate Android, iPhone and iPad.', run: () => checksReportModal() },
  { id: 'rawdevices', icon: 'download', title: 'All devices (raw)', text: 'Every Intune device with its raw Intune fields, for your own analysis.', run: () => exportAllDevicesRaw() },
  { group: 'Across tenants' },
  { id: 'msp', icon: 'list', title: 'All tenants', text: 'Health, licences, MFA and risky accounts for every saved tenant, side by side.', run: () => showView('msp') },
];
function drawReports() {
  $('#rp-grid').innerHTML = REPORTS.map((r) => (r.group
    ? `<div class="nav-label report-group">${esc(r.group)}</div>`
    : `<div class="card report-card"><div class="report-head">${icon(r.icon)}<b>${esc(r.title)}</b></div><p>${esc(r.text)}</p>
        <div class="mt-row"><button class="btn sm" data-report="${r.id}">${r.id === 'msp' ? 'Open' : 'Create report'}</button>
        ${reportPages[r.id] ? `<button class="btn sm ghost" data-last="${r.id}" title="Back to the result you last created">Last result · ${esc(ago(reportPages[r.id].at))}</button>` : ''}</div></div>`)).join('');
}
async function exportAllDevicesRaw() {
  if (!dc.rows.length) {
    toast('Reading every Intune device…', 'info');
    try {
      dc.rows = await invoke('intune_dashboard');
      dc.at = new Date();
    } catch (e) {
      return toast(String(e), 'error');
    }
  }
  exportDevices();
}
function initReports() {
  drawReports();
  $('#rp-grid').addEventListener('click', (e) => {
    const last = e.target.closest('[data-last]');
    if (last) { showLastReport(last.dataset.last); return; }
    const b = e.target.closest('[data-report]');
    if (b) { delete reportPages[b.dataset.report]; REPORTS.find((r) => r.id === b.dataset.report)?.run(); }
  });
}


function initOverview() {
  $('#ov-refresh').addEventListener('click', loadOverview);
  $('#ov-export-users').addEventListener('click', exportUsersModal);
  $('#ov-export-apps').addEventListener('click', appAccessModal);
  $('#view-overview').addEventListener('click', (e) => {
    const t = e.target.closest('[data-issue],[data-user],[data-open],[data-goto]');
    if (!t) return;
    if (t.dataset.issue) issueModal(t.dataset.issue);
    else if (t.dataset.user) { showView('lookup'); selectUser(t.dataset.user); }
    else if (t.dataset.open) invoke('open_url', { url: t.dataset.open }).catch((err) => toast(String(err), 'error'));
    else if (t.dataset.goto) showView(t.dataset.goto);
  });
}

// ------------------------------------------------------------------ recycle bin
const rb = { data: null, kind: 'user', loaded: false };
async function loadRecycle() {
  rb.loaded = true;
  $('#rb-table').innerHTML = '<div class="empty"><div class="spinner"></div></div>';
  try {
    rb.data = await invoke('list_deleted');
    drawRecycle();
  } catch (e) {
    rb.data = null;
    $('#rb-table').innerHTML = emptyState('alert', "Couldn't load the recycle bin", String(e));
  }
}
function drawRecycle() {
  if (!rb.data) return;
  const f = $('#rb-filter').value.trim().toLowerCase();
  const all = rb.kind === 'user' ? rb.data.users : rb.data.groups;
  const rows = all.filter((x) => !f || [x.displayName, x.detail, x.extra].some((v) => String(v || '').toLowerCase().includes(f)))
    .sort((a, b) => String(b.deleted).localeCompare(String(a.deleted)));
  $$('#rb-kind button').forEach((b) => { b.textContent = `${b.dataset.k === 'user' ? 'Users' : 'Groups'} (${(b.dataset.k === 'user' ? rb.data.users : rb.data.groups).length})`; });
  if (!all.length) {
    $('#rb-table').innerHTML = emptyState('trash', rb.kind === 'user' ? 'No deleted users' : 'No deleted groups', 'Anything deleted in the last 30 days shows up here.');
    return;
  }
  $('#rb-table').innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 240px)"><table><thead><tr>
    <th>Name</th><th>${rb.kind === 'user' ? 'Job title' : 'Type'}</th><th>Deleted</th><th>Restorable for</th><th></th></tr></thead><tbody>
    ${rows.map((x) => {
      const left = 30 - (daysSince(x.deleted) ?? 0);
      return `<tr><td><b>${esc(x.displayName)}</b><div class="sub">${esc(x.detail)}</div></td><td>${esc(x.extra) || '<span class="sub">—</span>'}</td>
        <td class="nowrap">${esc(fmtDay(x.deleted))}<div class="sub">${esc(ago(x.deleted))}</div></td>
        <td><span class="chip ${left <= 5 ? 'warn' : ''}">${Math.max(0, left)} day${left === 1 ? '' : 's'}</span></td>
        <td style="white-space:nowrap;text-align:right"><button class="btn sm primary" data-rb-restore="${esc(x.id)}">${icon('refresh', 'sm')}Restore</button>
          <button class="btn sm ghost icon" title="Delete permanently" data-rb-purge="${esc(x.id)}">${icon('trash', 'sm')}</button></td></tr>`;
    }).join('')}</tbody></table></div>
    ${!rows.length ? '<div class="hint" style="padding:16px">Nothing matches the filter.</div>' : ''}`;
}
function initRecycle() {
  $('#rb-refresh').addEventListener('click', loadRecycle);
  $('#rb-filter').addEventListener('input', drawRecycle);
  $('#rb-kind').addEventListener('click', (e) => {
    const b = e.target.closest('[data-k]');
    if (!b) return;
    rb.kind = b.dataset.k;
    $$('#rb-kind button').forEach((x) => x.classList.toggle('active', x === b));
    drawRecycle();
  });
  $('#rb-table').addEventListener('click', async (e) => {
    const r = e.target.closest('[data-rb-restore]');
    const p = e.target.closest('[data-rb-purge]');
    const id = r?.dataset.rbRestore || p?.dataset.rbPurge;
    if (!id) return;
    const x = [...rb.data.users, ...rb.data.groups].find((y) => y.id === id);
    const label = `${x.displayName}${x.detail ? ` (${x.detail})` : ''}`;
    try {
      if (r) {
        if (!(await confirmModal({ title: `Restore ${x.displayName}?`, body: x.kind === 'user' ? 'Brings back the account with its licences, group memberships, mailbox and OneDrive. Sign-in is restored as it was before deletion.' : 'Brings back the group with its members, mailbox, files and Team.', confirm: 'Restore' }))) return;
        r.disabled = true;
        toast(await invoke('restore_deleted', { id, label }), 'success');
      } else {
        if (!(await confirmModal({ title: `Permanently delete ${x.displayName}?`, body: 'This can\'t be undone. The account or group and its data are gone for good, and the name and address become free to reuse.', confirm: 'Delete permanently', danger: true }))) return;
        await invoke('purge_deleted', { id, label });
        toast(`Permanently deleted ${x.displayName}`, 'success');
      }
      rb.data.users = rb.data.users.filter((y) => y.id !== id);
      rb.data.groups = rb.data.groups.filter((y) => y.id !== id);
      drawRecycle();
    } catch (err) {
      if (r) r.disabled = false;
      toast(String(err), 'error');
    }
  });
}

// ------------------------------------------------------------------ mailbox manager (Exchange)
const gb = (b) => (b == null ? '' : b >= 1099511627776 ? `${(b / 1099511627776).toFixed(1).replace(/\.0$/, '')} TB` : b >= 1073741824 ? `${(b / 1073741824).toFixed(1).replace(/\.0$/, '')} GB` : fmtBytes(b));
/** Date (or ISO string) -> value for <input type="datetime-local"> in local time. */
const localInput = (d) => {
  const x = new Date(d);
  if (isNaN(x)) return '';
  const p = (n) => String(n).padStart(2, '0');
  return `${x.getFullYear()}-${p(x.getMonth() + 1)}-${p(x.getDate())}T${p(x.getHours())}:${p(x.getMinutes())}`;
};
/** Placeholder rows while Exchange Online answers, which usually takes 5 to 10 seconds. */
const exoWait = (text = 'Connecting to Exchange Online…', rows = 4) => `<div class="exo-wait">
  <div class="picker-msg"><span class="spinner sm"></span>${esc(text)}</div>
  <div class="hint">Exchange Online usually answers in 5 to 10 seconds. The first time in a session, a browser window may open so you can sign in to it.</div>
  ${Array.from({ length: rows }, (_, i) => `<div class="skel" style="width:${92 - i * 9}%"></div>`).join('')}</div>`;
const CAL_LEVELS = [
  ['AvailabilityOnly', 'Free/busy only'], ['LimitedDetails', 'Free/busy, subject and location'], ['Reviewer', 'Can view all details'],
  ['Author', 'Can view and create; edit own'], ['Editor', 'Can view, create and edit everything'], ['Owner', 'Full control'], ['None', 'No access'],
];

/** Mailbox size/archive, permissions and forwarding/rules in one dialog. identity = UPN or primary SMTP address. */
async function mailboxModal(identity, title, tab = 'storage') {
  const cache = {};
  const load = (k, fn) => (cache[k] ||= fn().catch((e) => { delete cache[k]; throw e; }));
  const mbx = () => load('mbx', () => invoke('get_mailbox', { identity }));
  const perms = () => load('perms', () => invoke('mailbox_permissions', { identity }));
  const rules = () => load('rules', () => invoke('inbox_rules', { identity }));
  const ar = () => load('ar', () => invoke('get_auto_reply', { identity }));
  let m, current = tab;

  async function show(t) {
    current = t;
    $$('#mbx-tabs button', m).forEach((b) => b.classList.toggle('active', b.dataset.mt === t));
    const el = $('#mbx-body', m);
    el.innerHTML = exoWait();
    try {
      el.innerHTML = t === 'storage' ? storageTab(await mbx()) : t === 'permissions' ? permsTab(await perms())
        : t === 'autoreply' ? autoReplyTab(await ar()) : t === 'settings' ? settingsTab(await mbx()) : rulesTab(await mbx(), await rules());
      if (t === 'autoreply') syncAutoReply();
    } catch (e) {
      el.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
    }
  }
  const refresh = (...keys) => { keys.forEach((k) => delete cache[k]); return show(current); };

  function storageTab(x) {
    const used = x.size?.bytes, limit = x.quotas.prohibitSendReceive.bytes;
    const pct = used != null && limit ? Math.min(100, Math.round((used / limit) * 100)) : null;
    const lvl = pct >= 95 ? 'bad' : pct >= 85 ? 'warn' : '';
    const a = x.archive;
    const apct = a.size?.bytes != null && a.quota.bytes ? Math.min(100, Math.round((a.size.bytes / a.quota.bytes) * 100)) : null;
    return `<div class="stack">
      <div class="usage ${lvl}"><div class="usage-top"><b>${used != null ? esc(gb(used)) : 'Unknown'}</b><span class="hint">of ${limit ? esc(gb(limit)) : 'unlimited'}${pct != null ? ` · ${pct}% full` : ''}${x.size?.items != null ? ` · ${Number(x.size.items).toLocaleString()} items` : ''}</span></div>
        <div class="usage-bar"><i style="width:${pct ?? 0}%"></i></div></div>
      ${pct >= 85 ? `<div class="alert warn" style="margin:0">${icon('alert', 'sm')}<div><b>This mailbox is nearly full.</b> At 100% it stops sending and receiving.
        ${a.enabled ? 'The archive is on: <b>Apply retention now</b> moves older mail into it (how old depends on the retention policy).' : 'Turn on the <b>archive</b>, then <b>Apply retention now</b> to move older mail out of the mailbox.'}
        Emptying Deleted Items also helps${x.size?.deleted ? ` (recoverable items use ${esc(gb(x.size.deleted))})` : ''}.</div></div>` : ''}
      ${kvGrid([
        ['Type', friendlySetting(x.type)], ['Primary address', x.primarySmtp], ['Aliases', x.aliases.join(', ')],
        ['Last signed in', x.size?.lastLogon ? when(x.size.lastLogon) : '', true],
        ['Warning at', x.quotas.warning.bytes ? gb(x.quotas.warning.bytes) : x.quotas.warning.raw],
        ['Stops sending at', x.quotas.prohibitSend.bytes ? gb(x.quotas.prohibitSend.bytes) : x.quotas.prohibitSend.raw],
        ['Retention policy', x.retentionPolicy], ['Litigation hold', x.litigationHold === true ? 'On' : x.litigationHold === false ? 'Off' : ''],
        ['Hidden from address list', x.hidden === true ? 'Yes' : ''],
      ])}
      <div class="arch-card">
        <div class="txt"><b>${icon('inbox', 'sm')}Online archive</b>
          <div class="hint">${a.enabled ? `On${a.autoExpanding ? ', auto-expanding' : ''} · ${a.size?.bytes != null ? `${esc(gb(a.size.bytes))} used` : 'size unknown'}${a.quota.bytes ? ` of ${esc(gb(a.quota.bytes))}${apct != null ? ` (${apct}%)` : ''}` : ''}` : 'Off. The archive gives extra space (usually 50 GB to 1.5 TB depending on licence) that Outlook shows as "Online Archive".'}</div></div>
        <div class="acts">
          ${!a.enabled ? `<button class="btn sm primary" data-st="enableArchive">${icon('plus', 'sm')}Turn on archive</button>` : ''}
          ${a.enabled && !a.autoExpanding ? `<button class="btn sm" data-st="autoExpand">${icon('zap', 'sm')}Auto-expanding</button>` : ''}
          ${a.enabled ? `<button class="btn sm" data-st="processNow">${icon('refresh', 'sm')}Apply retention now</button>` : ''}
          <button class="btn sm" data-st="setQuota">${icon('edit', 'sm')}Change quota</button>
        </div>
      </div>
    </div>`;
  }

  const permList = (kind, label, items, hint) => `<div class="perm-block"><div class="perm-head"><b>${label}</b> <span class="count">${items.length}</span>
      <span class="hint">${hint}</span><span class="spacer"></span><button class="btn sm ghost" data-padd="${kind}">${icon('plus', 'sm')}Add</button></div>
    ${items.length ? `<div class="chip-row">${items.map((p) => `<span class="chip perm">${esc(p.user)}<button title="Remove" data-prm="${kind}" data-user="${esc(p.user)}">${icon('x', 'sm')}</button></span>`).join('')}</div>` : '<span class="hint">Nobody</span>'}
    <div class="padd-slot" data-slot="${kind}"></div></div>`;

  function permsTab(p) {
    return `<div class="stack">
      ${permList('fullAccess', 'Full Access', p.fullAccess, 'open the mailbox and read everything')}
      ${permList('sendAs', 'Send As', p.sendAs, 'send mail that looks like it came from this mailbox')}
      ${permList('sendOnBehalf', 'Send on Behalf', p.sendOnBehalf, 'send mail shown as "X on behalf of Y"')}
      <div class="perm-block"><div class="perm-head"><b>${icon('clock', 'sm')}Calendar</b> <span class="count">${p.calendar.length}</span>
        <span class="hint">${esc(p.calendarFolder.split(':\\').pop())}</span><span class="spacer"></span><button class="btn sm ghost" data-padd="calendar">${icon('plus', 'sm')}Share calendar</button></div>
        ${p.calendarNote ? `<span class="hint">Couldn't read calendar permissions: ${esc(p.calendarNote)}</span>` : `<div class="cal-list">${p.calendar.map((c) => {
          const special = /^(default|anonymous)$/i.test(c.user);
          const rights = c.rights.split(', ')[0];
          return `<div class="cal-row"><div class="txt"><b>${esc(special ? (c.user.toLowerCase() === 'default' ? 'Everyone in the organisation' : 'Anonymous (external)') : c.user)}</b>${c.flags ? `<span class="chip info">${esc(c.flags)}</span>` : ''}</div>
            <select data-cal-user="${esc(c.user)}">${CAL_LEVELS.map(([v, l]) => `<option value="${v}" ${v === rights ? 'selected' : ''}>${l}</option>`).join('')}${CAL_LEVELS.some(([v]) => v === rights) ? '' : `<option selected value="${esc(rights)}">${esc(rights)}</option>`}</select>
            ${special ? '<span style="width:30px"></span>' : `<button class="btn sm ghost icon" title="Remove" data-cal-rm="${esc(c.user)}">${icon('x', 'sm')}</button>`}</div>`;
        }).join('')}</div>`}
        <div class="padd-slot" data-slot="calendar"></div></div>
      <span class="hint">Outlook can take up to an hour to show a newly shared mailbox. Full Access mailboxes appear in Outlook automatically when "Add to their Outlook" is ticked.</span>
    </div>`;
  }

  function rulesTab(x, list) {
    const f = x.forwarding;
    const fwd = f.smtp || f.address;
    const sus = list.filter((r) => r.suspicious).length;
    const fdom = String(f.smtp || '').split('@')[1]?.toLowerCase();
    const outside = fdom && app.domains.length && !app.domains.some((d) => d.toLowerCase() === fdom);
    return `<div class="stack">
      <div class="arch-card ${fwd ? 'warnish' : ''}"><div class="txt"><b>${icon('arrow', 'sm')}Mailbox forwarding${outside ? '<span class="chip danger">Outside your organisation</span>' : ''}</b>
        <div class="hint">${fwd ? `All mail is forwarded to <b>${esc(fwd)}</b>${f.keepCopy ? ', and a copy is kept in the mailbox' : '. <b>No copy is kept in the mailbox.</b>'}` : 'Off'}</div></div>
        <div class="acts">${fwd ? `<button class="btn sm danger-soft" data-fwd="off">${icon('x', 'sm')}Turn off</button>` : ''}<button class="btn sm" data-fwd="set">${icon('edit', 'sm')}${fwd ? 'Change' : 'Set up forwarding'}</button></div></div>
      <div class="perm-head"><b>Inbox rules</b> <span class="count">${list.length}</span>
        ${sus ? `<span class="chip danger">${sus} suspicious</span>` : list.length ? '<span class="chip success">Nothing suspicious</span>' : ''}</div>
      ${list.length ? `<div class="rule-list">${[...list].sort((a, b) => (b.suspicious - a.suspicious) || (a.priority - b.priority)).map((r) => `<div class="rule ${r.suspicious ? 'bad' : r.flags.length ? 'warnish' : ''}">
          <div class="rule-head"><b>${esc(r.name || '(no name)')}</b>${r.enabled ? '<span class="chip success">On</span>' : '<span class="chip">Off</span>'}
            ${r.flags.map((fl) => `<span class="chip ${r.suspicious ? 'danger' : 'warn'}">${esc(fl)}</span>`).join('')}<span class="spacer"></span>
            <button class="btn sm ghost" data-rule="${r.enabled ? 'disable' : 'enable'}" data-rid="${esc(r.id)}" data-rname="${esc(r.name)}">${r.enabled ? 'Turn off' : 'Turn on'}</button>
            <button class="btn sm ghost icon" title="Delete rule" data-rule="remove" data-rid="${esc(r.id)}" data-rname="${esc(r.name)}">${icon('trash', 'sm')}</button></div>
          ${r.description ? `<div class="rule-desc">${esc(r.description.trim())}</div>` : ''}</div>`).join('')}</div>`
        : '<span class="hint">No inbox rules.</span>'}
      ${sus ? `<div class="alert warn" style="margin:0">${icon('shield', 'sm')}<div>Rules that forward mail outside, delete it, or hide it are a common sign of a <b>compromised account</b>. If the user didn't create them: delete the rule, reset their password, revoke their sessions and check their sign-in logs.</div></div>` : ''}
    </div>`;
  }

  function autoReplyTab(x) {
    const internal = htmlToText(x.internal), external = htmlToText(x.external);
    const st = ['Enabled', 'Scheduled'].includes(x.state) ? x.state : 'Disabled';
    const now = new Date(), later = new Date(now.getTime() + 7 * 86400000);
    return `<div class="stack">
      <div class="arch-card ${st !== 'Disabled' ? 'warnish' : ''}"><div class="txt"><b>${icon('clock', 'sm')}Automatic replies</b>
        <div class="hint">${st === 'Enabled' ? 'On now, until turned off' : st === 'Scheduled' ? `Scheduled: ${esc(fmtDate(x.start))} to ${esc(fmtDate(x.end))}` : 'Off'}</div></div></div>
      <div class="seg sm" id="ar-state">${[['Disabled', 'Off'], ['Enabled', 'On'], ['Scheduled', 'Scheduled']].map(([v, l]) => `<button data-ar-state="${v}" class="${v === st ? 'active' : ''}">${l}</button>`).join('')}</div>
      <div id="ar-form" class="stack">
        <div class="grid-2" id="ar-when">
          <label class="field">Start<input type="datetime-local" id="ar-start" value="${esc(localInput(st === 'Scheduled' ? x.start : now))}" /></label>
          <label class="field">End<input type="datetime-local" id="ar-end" value="${esc(localInput(st === 'Scheduled' ? x.end : later))}" /></label>
        </div>
        <label class="field">Reply to people in the organisation<textarea class="plain" id="ar-internal" style="min-height:110px" placeholder="I'm out of the office until Monday. For anything urgent please contact…">${esc(internal)}</textarea></label>
        <label class="field">People outside the organisation
          <select id="ar-audience"><option value="All" ${x.audience === 'All' || !x.audience ? 'selected' : ''}>Reply to everyone outside</option>
            <option value="Known" ${x.audience === 'Known' ? 'selected' : ''}>Only reply to their contacts</option>
            <option value="None" ${x.audience === 'None' ? 'selected' : ''}>Don't reply outside the organisation</option></select></label>
        <label class="switch" id="ar-same-wrap"><input type="checkbox" id="ar-same" ${!external || external === internal ? 'checked' : ''} /><span class="track"></span>Send the same reply outside the organisation</label>
        <label class="field" id="ar-external-wrap">Reply to people outside the organisation<textarea class="plain" id="ar-external" style="min-height:110px">${esc(external || internal)}</textarea></label>
      </div>
      <div class="row" style="justify-content:flex-end;margin:0"><button class="btn primary" data-ar-save>${icon('check', 'sm')}Save automatic replies</button></div>
      <span class="hint">Times are in your computer's time zone. Each sender gets one reply while it's on.</span>
    </div>`;
  }
  function syncAutoReply() {
    const st = $('#ar-state .active', m)?.dataset.arState || 'Disabled';
    $('#ar-form', m).classList.toggle('hidden', st === 'Disabled');
    $('#ar-when', m).classList.toggle('hidden', st !== 'Scheduled');
    const none = $('#ar-audience', m).value === 'None';
    $('#ar-same-wrap', m).classList.toggle('hidden', none);
    $('#ar-external-wrap', m).classList.toggle('hidden', none || $('#ar-same', m).checked);
  }
  async function saveAutoReply() {
    const st = $('#ar-state .active', m)?.dataset.arState || 'Disabled';
    const internal = $('#ar-internal', m).value, audience = $('#ar-audience', m).value;
    const external = $('#ar-same', m).checked ? internal : $('#ar-external', m).value;
    let start = null, end = null;
    if (st === 'Scheduled') {
      const s = $('#ar-start', m).value, e = $('#ar-end', m).value;
      if (!s || !e) return toast('Choose a start and end time', 'error');
      start = new Date(s).toISOString();
      end = new Date(e).toISOString();
    }
    if (st !== 'Disabled' && !internal.trim()) return toast('Enter the reply message', 'error');
    toast(await invoke('set_auto_reply', { identity, replyState: st, internal, external, audience, start, end }), 'success');
    refresh('ar');
  }

  function settingsTab(x) {
    const shared = x.type === 'SharedMailbox', user = x.type === 'UserMailbox';
    const locked = x.dirSynced === true;
    return `<div class="stack">
      <div class="perm-block"><div class="perm-head"><b>${icon('mail', 'sm')}Email addresses</b> <span class="count">${x.aliases.length + 1}</span>
        <span class="hint">mail sent to any of these arrives in this mailbox</span></div>
        ${locked ? `<div class="alert info" style="margin:0 0 8px">${icon('info', 'sm')}<span>This mailbox is synced from on-premises Active Directory, so its addresses are changed there (the proxyAddresses attribute).</span></div>` : ''}
        <div class="addr-list">
          <div class="addr-row"><span class="mono">${esc(x.primarySmtp)}</span><span class="chip accent">Primary</span><span class="spacer"></span></div>
          ${x.aliases.map((a) => `<div class="addr-row"><span class="mono">${esc(a)}</span><span class="spacer"></span>
            ${locked ? '' : `<button class="btn sm ghost" data-addr="primary" data-val="${esc(a)}">Make primary</button>
            <button class="btn sm ghost icon" title="Remove alias" data-addr="remove" data-val="${esc(a)}">${icon('x', 'sm')}</button>`}</div>`).join('')}
        </div>
        ${locked ? '' : `<div class="input-group" style="margin-top:10px"><input type="text" id="addr-local" placeholder="new alias, e.g. jo.bloggs" spellcheck="false" /><span class="addon">@</span>
          <select id="addr-domain">${app.domains.map((d) => `<option ${x.primarySmtp.toLowerCase().endsWith('@' + d.toLowerCase()) ? 'selected' : ''}>${esc(d)}</option>`).join('')}</select>
          <button class="btn" data-addr="add">${icon('plus', 'sm')}Add alias</button></div>`}
      </div>
      <div class="arch-card"><div class="txt"><b>${icon('inbox', 'sm')}Mailbox type: ${esc(friendlySetting(x.type) || 'Unknown')}</b>
        <div class="hint">${shared ? 'Anyone with Full Access can open it. No licence needed up to 50 GB.' : user ? 'Belongs to one person and needs an Exchange Online licence. Convert to shared when someone leaves so the team keeps access without a licence.' : 'Only user and shared mailboxes can be converted here.'}</div></div>
        <div class="acts">${user ? `<button class="btn sm" data-mset="type" data-val="Shared">${icon('users', 'sm')}Convert to shared</button>` : shared ? `<button class="btn sm" data-mset="type" data-val="Regular">${icon('user', 'sm')}Convert to user mailbox</button>` : ''}</div></div>
      <div class="arch-card"><div class="txt"><b>${icon('eye', 'sm')}Hidden from the address list</b>
        <div class="hint">Hidden mailboxes don't appear in the Outlook address book, but still receive mail.</div></div>
        <div class="acts"><label class="switch"><input type="checkbox" data-mtoggle="hidden" ${x.hidden === true ? 'checked' : ''} /><span class="track"></span>${x.hidden === true ? 'Hidden' : 'Shown'}</label></div></div>
      <div class="arch-card"><div class="txt"><b>${icon('lock', 'sm')}Litigation hold</b>
        <div class="hint">Keeps everything in the mailbox, including what the user deletes, until the hold is removed. Needs Exchange Online Plan 2 (E3/E5) or the Archiving add-on.</div></div>
        <div class="acts"><label class="switch"><input type="checkbox" data-mtoggle="litigationHold" ${x.litigationHold === true ? 'checked' : ''} /><span class="track"></span>${x.litigationHold === true ? 'On' : 'Off'}</label></div></div>
    </div>`;
  }
  async function settingsAction(t) {
    if (t.dataset.addr) {
      const act = t.dataset.addr;
      let address = t.dataset.val;
      if (act === 'add') {
        const local = $('#addr-local', m).value.trim().toLowerCase();
        if (!local) return toast('Type the part before the @', 'error');
        address = local.includes('@') ? local : `${local}@${$('#addr-domain', m).value}`;
      }
      if (act === 'remove' && !(await confirmModal({ title: 'Remove this alias?', body: `Mail sent to <b>${esc(address)}</b> will bounce unless another mailbox takes the address.`, confirm: 'Remove', danger: true }))) return;
      if (act === 'primary' && !(await confirmModal({ title: 'Change the primary address?', body: `<b>${esc(address)}</b> becomes the address people see when this mailbox sends mail. The current primary address is kept as an alias, so mail sent to it still arrives. This doesn't change the sign-in name (UPN).`, confirm: 'Make primary' }))) return;
      t.disabled = true;
      toast(await invoke('set_mailbox_address', { identity, action: act, address }), 'success');
      return refresh('mbx');
    }
    if (t.dataset.mset === 'type') {
      const toShared = t.dataset.val === 'Shared';
      if (!(await confirmModal(toShared
        ? { title: 'Convert to a shared mailbox?', body: `Converts <b>${esc(title)}</b>. Mail, calendar and contacts are kept. Give people Full Access on the Permissions tab so they can open it. You can then remove the user's Exchange licence (keep it if the mailbox is over 50 GB, has an archive, or is on litigation hold).`, confirm: 'Convert' }
        : { title: 'Convert to a user mailbox?', body: `Converts <b>${esc(title)}</b> so someone can sign in to it directly. <b>The account must have an Exchange Online licence within 30 days</b> or the mailbox is disabled. Make sure sign-in is unblocked and the password is set.`, confirm: 'Convert' }))) return;
      t.disabled = true;
      toast(await invoke('mailbox_setting', { identity, setting: 'type', value: t.dataset.val }), 'success');
      return refresh('mbx');
    }
  }
  async function toggleSetting(input) {
    const setting = input.dataset.mtoggle, on = input.checked;
    if (setting === 'litigationHold' && !on && !(await confirmModal({ title: 'Turn off litigation hold?', body: 'Items the user has deleted can then be permanently removed by retention policies. Check with whoever asked for the hold first.', confirm: 'Turn off', danger: true }))) {
      input.checked = true;
      return;
    }
    try {
      toast(await invoke('mailbox_setting', { identity, setting, value: on }), 'success');
      refresh('mbx');
    } catch (err) {
      input.checked = !on;
      toast(String(err), 'error');
    }
  }

  // --- actions
  async function storageAction(act) {
    if (act === 'setQuota') {
      const cur = cache.mbx ? (await mbx()).quotas.prohibitSendReceive.bytes : null;
      const val = await openModal({
        title: 'Mailbox quota',
        body: `<div class="stack"><label class="field">Mailbox size limit (GB)<input type="number" id="q-gb" min="1" max="100" step="1" value="${cur ? Math.round(cur / 1073741824) : 50}" /></label>
          <span class="hint">Warnings start at 98% and sending stops at 99%. Most licences allow up to 50 GB (100 GB for E3/E5). You can't go above what the licence allows.</span></div>`,
        actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (mm) => +$('#q-gb', mm).value }],
      });
      if (!val) return;
      toast(await invoke('mailbox_storage_action', { identity, action: act, quotaGb: val }), 'success');
    } else {
      if (act === 'autoExpand' && !(await confirmModal({ title: 'Turn on auto-expanding archive?', body: "Lets the archive grow past its normal limit, up to 1.5 TB. <b>This can't be turned off again.</b> It needs an E3/E5 or Exchange Online Plan 2 licence (or the Archiving add-on).", confirm: 'Turn on' }))) return;
      toast(await invoke('mailbox_storage_action', { identity, action: act, quotaGb: null }), 'success');
    }
    refresh('mbx');
  }

  function openAdder(kind) {
    $$('.padd-slot', m).forEach((s) => (s.innerHTML = ''));
    const slot = $(`[data-slot=${kind}]`, m);
    slot.innerHTML = `<div class="gm-add stack"><div class="pa-pick"></div>
      ${kind === 'fullAccess' ? '<label class="switch"><input type="checkbox" class="pa-auto" checked /><span class="track"></span>Add to their Outlook automatically</label>' : ''}
      ${kind === 'calendar' ? `<div class="row" style="gap:10px;justify-content:flex-start;margin:0"><select class="pa-level" style="width:auto">${CAL_LEVELS.filter(([v]) => v !== 'None').map(([v, l]) => `<option value="${v}" ${v === 'Reviewer' ? 'selected' : ''}>${l}</option>`).join('')}</select>
        <label class="switch"><input type="checkbox" class="pa-delegate" /><span class="track"></span>Delegate (receives meeting requests; Editor only)</label></div>` : ''}
      <div class="row" style="justify-content:flex-end;gap:8px;margin:0"><button class="btn sm" data-pcancel>Cancel</button><button class="btn sm primary" data-pconfirm="${kind}">Add</button></div></div>`;
    slot._pick = userPicker($('.pa-pick', slot));
    setTimeout(() => $('.pa-pick input', slot)?.focus(), 30);
  }

  async function onClick(e) {
    const t = e.target.closest('[data-mt],[data-st],[data-padd],[data-pcancel],[data-pconfirm],[data-prm],[data-cal-rm],[data-fwd],[data-rule]');
    if (!t) return;
    try {
      if (t.dataset.mt) return show(t.dataset.mt);
      if (t.dataset.st) return await storageAction(t.dataset.st);
      if (t.dataset.padd) return openAdder(t.dataset.padd);
      if (t.hasAttribute('data-pcancel')) { t.closest('.padd-slot').innerHTML = ''; return; }
      if (t.dataset.pconfirm) {
        const kind = t.dataset.pconfirm;
        const slot = t.closest('.padd-slot');
        const u = slot._pick.get();
        if (!u) return toast('Choose a user', 'error');
        t.disabled = true;
        if (kind === 'calendar') {
          toast(await invoke('set_calendar_permission', { folder: (await perms()).calendarFolder, user: u.userPrincipalName, rights: $('.pa-level', slot).value, delegate: $('.pa-delegate', slot).checked }), 'success');
        } else {
          toast(await invoke('set_mailbox_permission', { identity, kind, user: u.userPrincipalName, add: true, autoMapping: $('.pa-auto', slot)?.checked ?? true }), 'success');
        }
        return refresh('perms');
      }
      if (t.dataset.prm) {
        const kind = t.dataset.prm, user = t.dataset.user;
        await invoke('set_mailbox_permission', { identity, kind, user, add: false, autoMapping: null });
        toast(`Removed ${user}'s ${kind === 'fullAccess' ? 'Full Access' : kind === 'sendAs' ? 'Send As' : 'Send on Behalf'} on ${title}`, 'success', {
          undo: async () => { await invoke('set_mailbox_permission', { identity, kind, user, add: true, autoMapping: kind === 'fullAccess' ? true : null }); refresh('perms'); },
        });
        return refresh('perms');
      }
      if (t.dataset.calRm) {
        if (!(await confirmModal({ title: 'Stop sharing calendar?', body: `<b>${esc(t.dataset.calRm)}</b> will no longer see this calendar.`, confirm: 'Remove', danger: true }))) return;
        toast(await invoke('set_calendar_permission', { folder: (await perms()).calendarFolder, user: t.dataset.calRm, rights: null, delegate: null }), 'success');
        return refresh('perms');
      }
      if (t.dataset.fwd === 'off') {
        if (!(await confirmModal({ title: 'Turn off forwarding?', body: 'Mail will stay in this mailbox only.', confirm: 'Turn off' }))) return;
        toast(await invoke('set_forwarding', { identity, to: '', keepCopy: false }), 'success');
        return refresh('mbx');
      }
      if (t.dataset.fwd === 'set') {
        const x = await mbx();
        const res = await openModal({
          title: 'Forward this mailbox',
          body: `<div class="stack"><label class="field">Forward all mail to<input type="text" id="fw-to" spellcheck="false" value="${esc(x.forwarding.smtp)}" placeholder="manager@contoso.com" /></label>
            <label class="switch"><input type="checkbox" id="fw-keep" ${x.forwarding.keepCopy === false && (x.forwarding.smtp || x.forwarding.address) ? '' : 'checked'} /><span class="track"></span>Keep a copy in this mailbox</label>
            <span class="hint">Forwarding to an address outside your organisation is blocked by default by Microsoft's outbound spam policy unless an admin allows it.</span></div>`,
          actions: [{ label: 'Cancel', value: null }, { label: 'Save', kind: 'primary', value: (mm) => ({ to: $('#fw-to', mm).value, keep: $('#fw-keep', mm).checked }) }],
        });
        if (!res) return;
        toast(await invoke('set_forwarding', { identity, to: res.to, keepCopy: res.keep }), 'success');
        return refresh('mbx');
      }
      if (t.dataset.rule) {
        const act = t.dataset.rule;
        if (act === 'remove' && !(await confirmModal({ title: 'Delete inbox rule?', body: `Deletes <b>${esc(t.dataset.rname)}</b> from <b>${esc(title)}</b>. This can't be undone; turn it off instead if you want to keep it for investigation.`, confirm: 'Delete', danger: true }))) return;
        t.disabled = true;
        await invoke('inbox_rule_action', { identity, ruleId: t.dataset.rid, action: act, name: t.dataset.rname });
        toast(act === 'remove' ? 'Rule deleted' : act === 'disable' ? 'Rule turned off' : 'Rule turned on', 'success');
        return refresh('rules');
      }
    } catch (err) {
      t.disabled = false;
      toast(String(err), 'error');
    }
  }
  async function onExtraClick(e) {
    const t = e.target.closest('[data-ar-state],[data-ar-save],[data-addr],[data-mset]');
    if (!t) return;
    try {
      if (t.dataset.arState) {
        $$('#ar-state button', m).forEach((b) => b.classList.toggle('active', b === t));
        return syncAutoReply();
      }
      if (t.hasAttribute('data-ar-save')) {
        t.disabled = true;
        await saveAutoReply();
        t.disabled = false;
        return;
      }
      await settingsAction(t);
    } catch (err) {
      t.disabled = false;
      toast(String(err), 'error');
    }
  }
  async function onChange(e) {
    if (e.target.matches('#ar-same, #ar-audience')) return syncAutoReply();
    if (e.target.matches('[data-mtoggle]')) return toggleSetting(e.target);
    const s = e.target.closest('[data-cal-user]');
    if (!s) return;
    try {
      toast(await invoke('set_calendar_permission', { folder: (await perms()).calendarFolder, user: s.dataset.calUser, rights: s.value, delegate: null }), 'success');
      refresh('perms');
    } catch (err) {
      toast(String(err), 'error');
    }
  }

  await openModal({
    title: `${title}`,
    wide: true,
    body: `<div class="mbx"><div class="seg sm" id="mbx-tabs">
        <button data-mt="storage">${icon('inbox', 'sm')}Size &amp; archive</button>
        <button data-mt="permissions">${icon('users', 'sm')}Permissions</button>
        <button data-mt="rules">${icon('shield', 'sm')}Forwarding &amp; rules</button>
        <button data-mt="autoreply">${icon('clock', 'sm')}Automatic replies</button>
        <button data-mt="settings">${icon('mail', 'sm')}Addresses &amp; settings</button></div>
      <div class="hint mbx-id">${esc(identity)}</div>
      <div id="mbx-body" class="mbx-body"></div></div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: (el) => {
      m = el;
      m.addEventListener('click', onClick);
      m.addEventListener('click', onExtraClick);
      m.addEventListener('change', onChange);
      if (!app.domains.length) loadDomains().catch(() => {});
      show(current);
    },
  });
}

// ------------------------------------------------------------------ message trace
const mt = { rows: [], seq: 0 };
const MT_STATUS = { Delivered: 'success', Resolved: 'success', Failed: 'danger', Quarantined: 'warn', FilteredAsSpam: 'warn', Pending: 'info', Expanded: 'info', GettingStatus: 'info' };
const MT_EXPLAIN = {
  Delivered: 'Delivered to the mailbox. If they can\'t see it, check their Junk folder, inbox rules (Forwarding & rules on their lookup page) and Focused/Other tabs.',
  Failed: 'Delivery failed. The events below show why; the sender should have received a bounce (NDR).',
  Quarantined: 'Held in quarantine. Release it from the Microsoft Defender portal (security.microsoft.com/quarantine) if it\'s safe.',
  FilteredAsSpam: 'Marked as spam and delivered to Junk Email (or quarantined, depending on your policy).',
  Pending: 'Delivery is still being attempted, usually because the receiving server is temporarily unavailable. Exchange keeps retrying for up to 24 hours.',
  Expanded: 'Sent to a distribution list, which was expanded into its members. Search for the individual recipients to see each delivery.',
  GettingStatus: 'Exchange is still processing this message. Try again in a few minutes.',
};
const mtChip = (s) => `<span class="chip ${MT_STATUS[s] || ''}"><span class="d"></span>${esc(friendlySetting(s) || 'Unknown')}</span>`;

function traceWindow() {
  const b = $('#mt-range .active')?.dataset.h;
  if (b === 'custom') {
    const s = new Date($('#mt-start').value), e = new Date($('#mt-end').value);
    if (isNaN(s) || isNaN(e)) throw new Error('Choose a start and end date');
    if (e <= s) throw new Error('The end must be after the start');
    if (e - s > 10 * 86400000) throw new Error('A search can cover up to 10 days');
    if (Date.now() - s > 90 * 86400000) throw new Error('Exchange only keeps 90 days of message trace');
    return [s, e];
  }
  const e = new Date();
  return [new Date(e - +b * 3600000), e];
}

async function runTrace() {
  const sender = $('#mt-sender').value.trim(), recipient = $('#mt-recipient').value.trim();
  if (!sender && !recipient) return toast('Enter a sender or a recipient', 'error');
  let win;
  try { win = traceWindow(); } catch (e) { return toast(e.message, 'error'); }
  const my = ++mt.seq;
  $('#mt-results').innerHTML = exoWait('Searching mail flow… this can take up to a minute.');
  try {
    const rows = await invoke('message_trace', { sender, recipient, start: win[0].toISOString(), end: win[1].toISOString(), status: $('#mt-status').value || null, subject: $('#mt-subject').value.trim() || null });
    if (my !== mt.seq) return;
    mt.rows = rows;
    drawTrace();
  } catch (e) {
    if (my === mt.seq) $('#mt-results').innerHTML = emptyState('alert', 'Message trace failed', String(e));
  }
}

function drawTrace() {
  const el = $('#mt-results');
  if (!mt.rows.length) { el.innerHTML = emptyState('mail', 'No messages found', 'Nothing matched in that time range. Check the addresses, widen the range, or wait a few minutes for very recent mail.'); return; }
  const counts = {};
  mt.rows.forEach((r) => (counts[r.status] = (counts[r.status] || 0) + 1));
  el.innerHTML = `<div class="results-head"><h3>${mt.rows.length} message${mt.rows.length === 1 ? '' : 's'}</h3>
      <div class="stat-row">${Object.entries(counts).map(([k, n]) => `<span class="chip ${MT_STATUS[k] || ''}">${n} ${esc(friendlySetting(k).toLowerCase())}</span>`).join('')}</div></div>
    <div class="table-wrap" style="max-height:calc(100vh - 360px)"><table class="clickable"><thead><tr><th>Received</th><th>From</th><th>To</th><th>Subject</th><th>Status</th></tr></thead><tbody>
    ${mt.rows.map((r, i) => `<tr data-i="${i}"><td style="white-space:nowrap">${esc(fmtDate(r.received))}<div class="sub">${esc(ago(r.received))}</div></td>
      <td>${esc(r.sender)}</td><td>${esc(r.recipient)}</td><td>${esc(r.subject) || '<span class="sub">(no subject)</span>'}</td><td>${mtChip(r.status)}</td></tr>`).join('')}
    </tbody></table></div>`;
}

async function traceDetail(r) {
  let events = null, err = '';
  const body = () => `<div class="stack">
    <div class="explain ${MT_STATUS[r.status] === 'success' ? 'success' : MT_STATUS[r.status] === 'danger' ? 'fail' : 'interrupt'}">
      <h4>${mtChip(r.status)}${esc(r.subject || '(no subject)')}</h4>
      <p>${esc(MT_EXPLAIN[r.status] || '')}</p></div>
    ${kvGrid([['From', r.sender], ['To', r.recipient], ['Received', fmtDate(r.received)], ['Sending IP', r.fromIp], ['Size', r.size ? fmtBytes(r.size) : ''],
      ['Message ID', `<span class="mono">${esc(r.messageId)}</span>`, true]])}
    <div class="section" style="padding-top:6px"><h4>What happened</h4>
      ${events === null ? (err ? `<span class="hint">${esc(err)}</span>` : exoWait('Loading delivery events…'))
        : events.length ? `<div class="timeline">${events.map((e) => `<div class="ev ${/fail|drop|reject/i.test(e.event) ? 'bad' : /spam|quarantin|junk/i.test(e.event + e.detail) ? 'warn' : ''}"><div class="hint">${esc(fmtDate(e.date))}</div>
            <b>${esc(e.event)}</b>${e.action ? ` <span class="chip">${esc(e.action)}</span>` : ''}<div class="ev-detail">${esc(e.detail)}</div></div>`).join('')}</div>`
        : '<span class="hint">No delivery events were returned.</span>'}</div></div>`;
  await openModal({
    title: 'Message details',
    wide: true,
    body: `<div id="td-body">${body()}</div>`,
    actions: [
      { label: 'Copy for ticket', value: () => { copy([`Message trace: ${r.subject}`, `From: ${r.sender}`, `To: ${r.recipient}`, `Received: ${fmtDate(r.received)}`, `Status: ${r.status}`, MT_EXPLAIN[r.status] || '', `Message ID: ${r.messageId}`, '', ...(events || []).map((e) => `${fmtDate(e.date)}  ${e.event}  ${e.detail}`)].join('\n'), 'Summary copied'); return undefined; } },
      { label: 'Close', kind: 'primary', value: null },
    ],
    onMount: async (m) => {
      try { events = await invoke('message_trace_detail', { traceId: r.traceId, recipient: r.recipient }); } catch (e) { err = String(e); }
      if ($('#td-body', m)) $('#td-body', m).innerHTML = body();
    },
  });
}

function openTrace({ sender = '', recipient = '' } = {}) {
  showView('trace');
  $('#mt-sender').value = sender;
  $('#mt-recipient').value = recipient;
  runTrace();
}

function initTrace() {
  const pad = (n) => String(n).padStart(2, '0');
  const local = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  $('#mt-start').value = local(new Date(Date.now() - 86400000));
  $('#mt-end').value = local(new Date());
  $('#mt-range').addEventListener('click', (e) => {
    const b = e.target.closest('[data-h]');
    if (!b) return;
    $$('#mt-range button').forEach((x) => x.classList.toggle('active', x === b));
    $('#mt-custom').classList.toggle('hidden', b.dataset.h !== 'custom');
  });
  $('#mt-run').addEventListener('click', runTrace);
  ['#mt-sender', '#mt-recipient', '#mt-subject'].forEach((s) => $(s).addEventListener('keydown', (e) => { if (e.key === 'Enter') runTrace(); }));
  $('#mt-results').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-i]'); if (tr) traceDetail(mt.rows[+tr.dataset.i]); });
  $('#mt-export').addEventListener('click', () => {
    if (!mt.rows.length) return toast('Run a search first', 'error');
    saveCsv(`message-trace-${stamp()}.csv`, ['received', 'sender', 'recipient', 'subject', 'status', 'messageId', 'fromIp'],
      mt.rows.map((r) => [r.received, r.sender, r.recipient, r.subject, r.status, r.messageId, r.fromIp].map((v) => csvCell(v))));
  });
}

// ------------------------------------------------------------------ shared mailboxes
const sm = { rows: [], loaded: false };
async function loadShared() {
  sm.loaded = true;
  $('#sm-table').innerHTML = exoWait();
  try {
    sm.rows = await invoke('list_shared_mailboxes');
    drawShared();
  } catch (e) {
    sm.loaded = false;
    $('#sm-table').innerHTML = emptyState('alert', "Couldn't load shared mailboxes", String(e));
  }
}
function drawShared() {
  const f = $('#sm-filter').value.trim().toLowerCase();
  const rows = sm.rows.filter((r) => !f || [r.displayName, r.primarySmtp, r.alias].some((v) => String(v).toLowerCase().includes(f)));
  $('#sm-count').textContent = sm.rows.length ? `${rows.length} of ${sm.rows.length}` : '';
  if (!sm.rows.length) { $('#sm-table').innerHTML = emptyState('inbox', 'No shared mailboxes', 'Create one for a team address like sales@ or accounts@.'); return; }
  $('#sm-table').innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table class="clickable"><thead><tr><th>Name</th><th>Address</th><th>Created</th><th></th></tr></thead><tbody>
    ${rows.map((r) => `<tr data-smtp="${esc(r.primarySmtp)}" data-name="${esc(r.displayName)}"><td><b>${esc(r.displayName)}</b></td><td class="mono">${esc(r.primarySmtp)}</td>
      <td class="nowrap">${esc(fmtDay(r.created))}</td><td>${r.hidden ? '<span class="chip">Hidden from address list</span>' : ''}</td></tr>`).join('')}
    </tbody></table></div>`;
}
async function newSharedModal() {
  if (!app.domains.length) await loadDomains();
  const members = [];
  let pick;
  const drawMembers = (m) => {
    $('#ns-members', m).innerHTML = members.map((u, i) => `<span class="chip perm">${esc(u.displayName)}<button data-nsrm="${i}">${icon('x', 'sm')}</button></span>`).join('') || '<span class="hint">Nobody yet</span>';
  };
  const res = await openModal({
    title: 'New shared mailbox',
    body: `<div class="stack">
      <label class="field">Name<input type="text" id="ns-name" placeholder="Sales" /></label>
      <label class="field">Address<div class="input-group"><input type="text" id="ns-alias" placeholder="sales" spellcheck="false" /><span class="addon">@</span>
        <select id="ns-domain">${app.domains.map((d) => `<option>${esc(d)}</option>`).join('')}</select></div></label>
      <div class="field">People who can use it <span class="opt">Full Access</span><div id="ns-pick"></div><div class="chip-row" id="ns-members" style="margin-top:8px"></div></div>
      <label class="switch"><input type="checkbox" id="ns-sendas" checked /><span class="track"></span>They can also send as this address</label>
      <span class="hint">Shared mailboxes don't need a licence up to 50 GB. It appears in their Outlook automatically within an hour.</span></div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Create', kind: 'primary',
      value: (m) => {
        const name = $('#ns-name', m).value.trim(), alias = $('#ns-alias', m).value.trim();
        if (!name || !alias) { toast('Enter a name and address', 'error'); return undefined; }
        return { name, address: `${alias}@${$('#ns-domain', m).value}`, sendAs: $('#ns-sendas', m).checked };
      },
    }],
    onMount: (m) => {
      drawMembers(m);
      $('#ns-name', m).addEventListener('input', (e) => { const a = $('#ns-alias', m); if (!a.dataset.touched) a.value = deaccent(e.target.value).toLowerCase().replace(/[^a-z0-9._-]+/g, ''); });
      $('#ns-alias', m).addEventListener('input', (e) => (e.target.dataset.touched = '1'));
      pick = userPicker($('#ns-pick', m), {
        onChange: (u) => {
          if (!u) return;
          if (!members.some((x) => x.id === u.id)) members.push(u);
          drawMembers(m);
          setTimeout(() => pick.clear(), 0);
        },
      });
      m.addEventListener('click', (e) => { const b = e.target.closest('[data-nsrm]'); if (b) { members.splice(+b.dataset.nsrm, 1); drawMembers(m); } });
      setTimeout(() => $('#ns-name', m).focus(), 50);
    },
  });
  if (!res) return;
  setBusy(true);
  toast('Creating the shared mailbox…', 'info');
  try {
    const msg = await invoke('create_shared_mailbox', { displayName: res.name, address: res.address, members: members.map((u) => u.userPrincipalName), sendAs: res.sendAs });
    toast(msg, /couldn't/.test(msg) ? 'error' : 'success');
    loadShared();
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    setBusy(false);
  }
}
function initShared() {
  $('#sm-refresh').addEventListener('click', loadShared);
  $('#sm-new').addEventListener('click', newSharedModal);
  $('#sm-filter').addEventListener('input', drawShared);
  $('#sm-table').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-smtp]'); if (tr) mailboxModal(tr.dataset.smtp, tr.dataset.name, 'permissions'); });
}

// ------------------------------------------------------------------ distribution lists (Exchange)
const dl = { rows: [], loaded: false };
async function loadDls() {
  dl.loaded = true;
  $('#dl-table').innerHTML = exoWait();
  try {
    dl.rows = await invoke('list_distribution_lists');
    drawDls();
  } catch (e) {
    dl.loaded = false;
    $('#dl-table').innerHTML = emptyState('alert', "Couldn't load distribution lists", String(e));
  }
}
const dlKind = (g) => (g.roomList ? 'Room list' : g.security ? 'Mail-enabled security' : 'Distribution list');
function drawDls() {
  const f = $('#dl-filter').value.trim().toLowerCase();
  const rows = dl.rows.filter((r) => !f || [r.displayName, r.primarySmtp, r.alias].some((v) => String(v).toLowerCase().includes(f)));
  $('#dl-count').textContent = dl.rows.length ? `${rows.length} of ${dl.rows.length}` : '';
  if (!dl.rows.length) { $('#dl-table').innerHTML = emptyState('users', 'No distribution lists', 'Create one for a team address that sends to several people, like team@ or allstaff@.'); return; }
  $('#dl-table').innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table class="clickable"><thead><tr><th>Name</th><th>Address</th><th>Type</th><th>Outside senders</th><th></th></tr></thead><tbody>
    ${rows.map((r) => `<tr data-dl="${esc(r.primarySmtp || r.id)}"><td><b>${esc(r.displayName)}</b></td><td class="mono">${esc(r.primarySmtp)}</td>
      <td><span class="chip ${r.security ? 'accent' : ''}">${esc(dlKind(r))}</span></td>
      <td>${r.external ? '<span class="chip warn">Allowed</span>' : '<span class="chip">Blocked</span>'}</td>
      <td>${r.synced ? '<span class="chip info">Synced from AD</span> ' : ''}${r.hidden ? '<span class="chip">Hidden</span>' : ''}</td></tr>`).join('')}
    </tbody></table></div>`;
}

/** Member/owner list editor used by the new-list dialog. Accepts picked users or typed addresses. */
function addressCollector(root, { placeholder = 'Or type an email address (contacts, groups, external)' } = {}) {
  const items = [];
  root.innerHTML = `<div class="ac-pick"></div><div class="input-group" style="margin-top:6px"><input type="text" class="ac-typed" placeholder="${esc(placeholder)}" spellcheck="false" /><button class="btn" type="button" data-ac-add>${icon('plus', 'sm')}Add</button></div>
    <div class="chip-row ac-list" style="margin-top:8px"></div>`;
  const draw = () => { $('.ac-list', root).innerHTML = items.map((u, i) => `<span class="chip perm">${esc(u.label)}<button type="button" data-ac-rm="${i}">${icon('x', 'sm')}</button></span>`).join('') || '<span class="hint">Nobody yet</span>'; };
  const push = (value, label) => { if (value && !items.some((x) => x.value.toLowerCase() === value.toLowerCase())) items.push({ value, label: label || value }); draw(); };
  const pick = userPicker($('.ac-pick', root), { onChange: (u) => { if (!u) return; push(u.userPrincipalName, u.displayName); setTimeout(() => pick.clear(), 0); } });
  const typed = () => {
    const v = $('.ac-typed', root).value.trim();
    if (!v) return;
    if (!emailRe.test(v)) return toast('Enter a valid email address', 'error');
    push(v);
    $('.ac-typed', root).value = '';
  };
  root.addEventListener('click', (e) => {
    const rm = e.target.closest('[data-ac-rm]');
    if (rm) { items.splice(+rm.dataset.acRm, 1); draw(); }
    if (e.target.closest('[data-ac-add]')) typed();
  });
  $('.ac-typed', root).addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); typed(); } });
  draw();
  return { values: () => items.map((x) => x.value) };
}

async function newDlModal() {
  if (!app.domains.length) await loadDomains();
  let owners, members;
  const res = await openModal({
    title: 'New distribution list',
    body: `<div class="stack">
      <label class="field">Name<input type="text" id="nd-name" placeholder="Sales team" /></label>
      <label class="field">Address<div class="input-group"><input type="text" id="nd-alias" placeholder="sales-team" spellcheck="false" /><span class="addon">@</span>
        <select id="nd-domain">${app.domains.map((d) => `<option>${esc(d)}</option>`).join('')}</select></div></label>
      <div class="field">Owners <span class="opt">can manage members in Outlook; you if left empty</span><div id="nd-owners"></div></div>
      <div class="field">Members<div id="nd-members"></div></div>
      <label class="switch"><input type="checkbox" id="nd-external" /><span class="track"></span>People outside the organisation can email it</label>
      <label class="switch"><input type="checkbox" id="nd-security" /><span class="track"></span>Mail-enabled security group (can also be used to give access to files and apps)</label>
    </div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Create', kind: 'primary',
      value: (m) => {
        const name = $('#nd-name', m).value.trim(), alias = $('#nd-alias', m).value.trim();
        if (!name || !alias) { toast('Enter a name and address', 'error'); return undefined; }
        return { name, address: `${alias}@${$('#nd-domain', m).value}`, external: $('#nd-external', m).checked, security: $('#nd-security', m).checked };
      },
    }],
    onMount: (m) => {
      owners = addressCollector($('#nd-owners', m), { placeholder: 'Or type an owner\'s email address' });
      members = addressCollector($('#nd-members', m));
      $('#nd-name', m).addEventListener('input', (e) => { const a = $('#nd-alias', m); if (!a.dataset.touched) a.value = deaccent(e.target.value).toLowerCase().replace(/\s+/g, '-').replace(/[^a-z0-9._-]+/g, ''); });
      $('#nd-alias', m).addEventListener('input', (e) => (e.target.dataset.touched = '1'));
      setTimeout(() => $('#nd-name', m).focus(), 50);
    },
  });
  if (!res) return;
  setBusy(true);
  toast('Creating the distribution list…', 'info');
  try {
    toast(await invoke('create_distribution_list', { displayName: res.name, address: res.address, owners: owners.values(), members: members.values(), allowExternal: res.external, security: res.security }), 'success');
    loadDls();
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    setBusy(false);
  }
}

/** One distribution list: settings, owners and members. */
async function dlModal(identity) {
  let m, x;
  const body = () => $('#dlm-body', m);
  async function load() {
    body().innerHTML = exoWait('Loading the distribution list…');
    try {
      x = await invoke('distribution_list_detail', { identity });
      draw();
    } catch (e) {
      body().innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
    }
  }
  function draw() {
    $('h3', m).textContent = x.displayName;
    const lock = x.synced;
    body().innerHTML = `<div class="stack">
      <div class="hint mbx-id">${esc(x.primarySmtp)} · ${esc(dlKind(x))}</div>
      ${lock ? `<div class="alert info" style="margin:0">${icon('info', 'sm')}<span>Synced from on-premises Active Directory: change it there. It's shown here read-only.</span></div>` : ''}
      <div class="arch-card"><div class="txt"><b>${icon('mail', 'sm')}People outside the organisation can email it</b>
        <div class="hint">Turn on for addresses customers or suppliers use, like sales@. Leave off for internal lists to stop spam.</div></div>
        <div class="acts"><label class="switch"><input type="checkbox" data-dlset="external" ${x.external ? 'checked' : ''} ${lock ? 'disabled' : ''} /><span class="track"></span>${x.external ? 'Allowed' : 'Blocked'}</label></div></div>
      <div class="arch-card"><div class="txt"><b>${icon('eye', 'sm')}Hidden from the address list</b><div class="hint">Hidden lists still receive mail.</div></div>
        <div class="acts"><label class="switch"><input type="checkbox" data-dlset="hidden" ${x.hidden ? 'checked' : ''} ${lock ? 'disabled' : ''} /><span class="track"></span>${x.hidden ? 'Hidden' : 'Shown'}</label></div></div>
      <div class="perm-block"><div class="perm-head"><b>Owners</b> <span class="count">${x.owners.length}</span><span class="hint">can add and remove members in Outlook</span><span class="spacer"></span>
        ${lock ? '' : `<button class="btn sm ghost" data-dladd="owner">${icon('plus', 'sm')}Add</button>`}</div>
        ${x.owners.length ? `<div class="chip-row">${x.owners.map((o) => `<span class="chip perm" title="${esc(o.address)}">${esc(o.name || o.identity)}${lock ? '' : `<button title="Remove" data-dlrm="owner" data-who="${esc(o.identity)}" data-label="${esc(o.name || o.identity)}">${icon('x', 'sm')}</button>`}</span>`).join('')}</div>` : '<span class="hint">Nobody</span>'}
        <div class="padd-slot" data-slot="owner"></div></div>
      <div class="perm-block"><div class="perm-head"><b>Members</b> <span class="count">${x.members.length}</span><span class="spacer"></span>
        ${x.members.length > 8 ? '<input type="text" data-dlfilter placeholder="Filter members…" style="width:200px;height:30px" />' : ''}
        ${lock ? '' : `<button class="btn sm ghost" data-dladd="member">${icon('plus', 'sm')}Add</button>`}</div>
        <div class="padd-slot" data-slot="member"></div>
        ${x.members.length ? `<div class="dl-members">${x.members.map((p) => `<div class="addr-row" data-mrow="${esc((p.name + ' ' + p.address).toLowerCase())}">
          <div><b>${esc(p.name)}</b><div class="hint">${esc(p.address)}${p.type && p.type !== 'UserMailbox' ? ` · ${esc(friendlySetting(p.type))}` : ''}</div></div><span class="spacer"></span>
          ${lock ? '' : `<button class="btn sm ghost icon" title="Remove" data-dlrm="member" data-who="${esc(p.identity)}" data-label="${esc(p.name || p.address)}">${icon('x', 'sm')}</button>`}</div>`).join('')}</div>`
          : '<span class="hint">No members yet.</span>'}</div>
      ${lock ? '' : `<div class="row" style="justify-content:flex-start;margin:0"><button class="btn sm danger-soft" data-dldelete>${icon('trash', 'sm')}Delete distribution list</button></div>`}
    </div>`;
  }
  function openAdder(kind) {
    $$('.padd-slot', m).forEach((s) => (s.innerHTML = ''));
    const slot = $(`[data-slot=${kind}]`, m);
    slot.innerHTML = `<div class="gm-add stack"><div class="dl-pick"></div>
      <div class="input-group"><input type="text" class="dl-typed" placeholder="Or type an email address" spellcheck="false" /></div>
      <div class="row" style="justify-content:flex-end;gap:8px;margin:0"><button class="btn sm" data-dlcancel>Cancel</button><button class="btn sm primary" data-dlconfirm="${kind}">Add</button></div></div>`;
    slot._pick = userPicker($('.dl-pick', slot));
    setTimeout(() => $('.dl-pick input', slot)?.focus(), 30);
  }
  async function onClick(e) {
    const t = e.target.closest('[data-dladd],[data-dlcancel],[data-dlconfirm],[data-dlrm],[data-dldelete]');
    if (!t) return;
    try {
      if (t.dataset.dladd) return openAdder(t.dataset.dladd);
      if (t.hasAttribute('data-dlcancel')) { t.closest('.padd-slot').innerHTML = ''; return; }
      if (t.dataset.dlconfirm) {
        const slot = t.closest('.padd-slot');
        const who = slot._pick.get()?.userPrincipalName || $('.dl-typed', slot).value.trim();
        if (!who) return toast('Choose someone, or type an email address', 'error');
        t.disabled = true;
        const kind = t.dataset.dlconfirm;
        toast(await invoke(kind === 'owner' ? 'distribution_list_owner' : 'distribution_list_member', kind === 'owner' ? { identity, owner: who, add: true } : { identity, member: who, add: true }), 'success');
        return load();
      }
      if (t.dataset.dlrm) {
        const kind = t.dataset.dlrm;
        t.disabled = true;
        const who = t.dataset.who, label = t.dataset.label;
        const change = (add) => invoke(kind === 'owner' ? 'distribution_list_owner' : 'distribution_list_member', kind === 'owner' ? { identity, owner: who, add } : { identity, member: who, add });
        await change(false);
        toast(`Removed ${label} ${kind === 'owner' ? 'as an owner of' : 'from'} ${x.displayName}`, 'success', { undo: async () => { await change(true); load(); } });
        return load();
      }
      if (t.hasAttribute('data-dldelete')) {
        if (!(await confirmModal({ title: `Delete ${x.displayName}?`, body: `Mail sent to <b>${esc(x.primarySmtp)}</b> will bounce. Distribution lists can't be restored from the recycle bin.`, confirm: 'Delete', danger: true }))) return;
        toast(await invoke('delete_distribution_list', { identity }), 'success');
        dl.rows = dl.rows.filter((r) => r.primarySmtp !== x.primarySmtp);
        drawDls();
        m.querySelector('[data-a]')?.click();
      }
    } catch (err) {
      t.disabled = false;
      toast(String(err), 'error');
    }
  }
  async function onChange(e) {
    const s = e.target.closest('[data-dlset]');
    if (!s) return;
    try {
      toast(await invoke('set_distribution_list', { identity, setting: s.dataset.dlset, value: s.checked }), 'success');
      const row = dl.rows.find((r) => r.primarySmtp === x.primarySmtp);
      if (row) { row[s.dataset.dlset] = s.checked; drawDls(); }
      load();
    } catch (err) {
      s.checked = !s.checked;
      toast(String(err), 'error');
    }
  }
  await openModal({
    title: 'Distribution list',
    wide: true,
    body: '<div id="dlm-body" class="mbx-body"></div>',
    actions: [{ label: 'Close', kind: 'primary', value: null }],
    onMount: (el) => {
      m = el;
      m.addEventListener('click', onClick);
      m.addEventListener('change', onChange);
      m.addEventListener('input', (e) => {
        if (!e.target.matches('[data-dlfilter]')) return;
        const f = e.target.value.trim().toLowerCase();
        $$('[data-mrow]', m).forEach((r) => r.classList.toggle('hidden', f && !r.dataset.mrow.includes(f)));
      });
      load();
    },
  });
}
function initDls() {
  $('#dl-refresh').addEventListener('click', loadDls);
  $('#dl-new').addEventListener('click', newDlModal);
  $('#dl-filter').addEventListener('input', drawDls);
  $('#dl-table').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-dl]'); if (tr) dlModal(tr.dataset.dl); });
}

// ------------------------------------------------------------------ quarantine (Exchange Online Protection)
const qs = { rows: [], sel: new Set(), seq: 0, tabl: { kind: 'Sender', rows: [], loaded: false } };
const Q_TYPE = { Spam: ['warn', 'Spam'], Bulk: ['', 'Bulk'], Phish: ['danger', 'Phishing'], HighConfPhish: ['danger', 'High-confidence phishing'], Malware: ['danger', 'Malware'], TransportRule: ['info', 'Mail flow rule'], SPOMalware: ['danger', 'Malware (SharePoint)'] };
const qChip = (r) => { const [c, l] = Q_TYPE[r.type] || ['', r.typeLabel || r.type || 'Unknown']; return `<span class="chip ${c}">${esc(l)}</span>`; };
const Q_RISKY = ['HighConfPhish', 'Malware', 'SPOMalware', 'Phish'];

async function runQuarantine() {
  const my = ++qs.seq;
  qs.sel.clear();
  $('#q-results').innerHTML = exoWait('Searching quarantine…');
  updateQBar();
  try {
    const rows = await invoke('search_quarantine', {
      recipient: $('#q-recipient').value, sender: $('#q-sender').value, subject: $('#q-subject').value,
      days: +($('#q-range .active')?.dataset.d || 7), kind: $('#q-type').value, released: $('#q-released').value,
    });
    if (my !== qs.seq) return;
    qs.rows = rows;
    drawQuarantine();
  } catch (e) {
    if (my === qs.seq) $('#q-results').innerHTML = emptyState('alert', 'Search failed', String(e));
  }
}
function drawQuarantine() {
  if (!qs.rows.length) {
    $('#q-results').innerHTML = emptyState('check', 'Nothing in quarantine', 'No quarantined messages match. If an email is still missing, try Message trace.');
    return;
  }
  const all = qs.rows.every((r) => qs.sel.has(r.id));
  $('#q-results').innerHTML = `<div class="results-head"><h3>${qs.rows.length} message${qs.rows.length === 1 ? '' : 's'}</h3>${qs.rows.length >= 1000 ? '<span class="hint">Showing the first 1,000; narrow the search to see more.</span>' : ''}</div>
    <div class="table-wrap" style="max-height:calc(100vh - 380px)"><table class="clickable"><thead><tr><th style="width:30px"><input type="checkbox" data-qall ${all ? 'checked' : ''} /></th>
      <th>Received</th><th>From</th><th>To</th><th>Subject</th><th>Reason</th><th>Expires</th></tr></thead><tbody>
    ${qs.rows.map((r) => `<tr data-qid="${esc(r.id)}"><td><input type="checkbox" data-qsel="${esc(r.id)}" ${qs.sel.has(r.id) ? 'checked' : ''} /></td>
      <td class="nowrap">${esc(fmtDate(r.received))}<div class="sub">${esc(ago(r.received))}</div></td>
      <td class="mono">${esc(r.sender)}</td><td class="mono">${esc(r.recipients.slice(0, 2).join(', '))}${r.recipients.length > 2 ? ` +${r.recipients.length - 2}` : ''}</td>
      <td>${esc(r.subject) || '<span class="sub">(no subject)</span>'}</td>
      <td>${qChip(r)}${r.releaseStatus && r.releaseStatus !== 'NOTRELEASED' && r.releaseStatus !== 'NotReleased' ? ` <span class="chip ${/released/i.test(r.releaseStatus) ? 'success' : 'info'}">${esc(friendlySetting(r.releaseStatus))}</span>` : ''}</td>
      <td class="nowrap">${esc(fmtDate(r.expires))}</td></tr>`).join('')}
    </tbody></table></div>`;
}
function updateQBar() {
  const n = qs.sel.size;
  $('#q-bar').classList.toggle('hidden', !n);
  $('#q-selected').textContent = `${n} selected`;
}
async function quarantineAct(action, ids) {
  const picked = qs.rows.filter((r) => ids.includes(r.id));
  const risky = picked.filter((r) => Q_RISKY.includes(r.type));
  let opts = { allowSender: false, report: false };
  if (action === 'release') {
    const res = await openModal({
      title: `Release ${ids.length} message${ids.length === 1 ? '' : 's'}?`,
      body: `<div class="stack"><span class="hint">Each message is delivered to all of its original recipients.</span>
        ${risky.length ? `<div class="alert error" style="margin:0">${icon('alert', 'sm')}<div><b>${risky.length} of these ${risky.length === 1 ? 'was' : 'were'} quarantined as phishing or malware.</b> Only release ${risky.length === 1 ? 'it' : 'them'} if you've checked the sender and preview and you're sure ${risky.length === 1 ? "it's" : "they're"} safe.</div></div>` : ''}
        <label class="switch"><input type="checkbox" id="qr-report" checked /><span class="track"></span>Report to Microsoft as not junk (helps their filters)</label>
        <label class="switch"><input type="checkbox" id="qr-allow" /><span class="track"></span>Allow the sender, so their future mail isn't quarantined</label></div>`,
      actions: [{ label: 'Cancel', value: null }, { label: 'Release', kind: risky.length ? 'danger' : 'primary', value: (m) => ({ allowSender: $('#qr-allow', m).checked, report: $('#qr-report', m).checked }) }],
    });
    if (!res) return;
    opts = res;
  } else if (!(await confirmModal({ title: `Delete ${ids.length} message${ids.length === 1 ? '' : 's'}?`, body: 'The messages are removed from quarantine permanently and nobody receives them.', confirm: 'Delete', danger: true }))) {
    return;
  }
  setBusy(true);
  startProgress('#q-progress', action === 'release' ? 'Releasing' : 'Deleting');
  try {
    const out = await invoke('quarantine_action', { ids, action, allowSender: opts.allowSender, report: opts.report });
    const ok = out.filter((r) => r.ok).length, bad = out.filter((r) => !r.ok);
    toast(`${ok} ${action === 'release' ? 'released' : 'deleted'}${bad.length ? ` · ${bad.length} failed: ${bad[0].message}` : ''}`, bad.length ? 'error' : 'success');
    const done = new Set(out.filter((r) => r.ok).map((r) => r.id));
    qs.rows = qs.rows.filter((r) => !done.has(r.id));
    done.forEach((id) => qs.sel.delete(id));
    drawQuarantine();
    updateQBar();
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}
async function quarantinePreview(r) {
  let data = null;
  const act = await openModal({
    title: r.subject || '(no subject)',
    wide: true,
    body: `<div class="stack">
      ${kvGrid([['From', r.sender], ['To', r.recipients.join(', ')], ['Received', fmtDate(r.received)], ['Reason', Q_TYPE[r.type]?.[1] || r.typeLabel], ['Policy', r.policy], ['Expires', fmtDate(r.expires)], ['Message ID', r.messageId]])}
      <div id="qp-body">${exoWait('Loading the message…')}</div></div>`,
    actions: [{ label: 'Close', value: null }, { label: 'Delete', kind: 'danger', value: 'delete' }, { label: 'Release', kind: 'primary', value: 'release' }],
    onMount: async (m) => {
      try {
        data = await invoke('quarantine_preview', { id: r.id });
        const text = data.isHtml ? htmlToText(data.body) : data.body;
        $('#qp-body', m).innerHTML = `<div class="stack">
          ${data.attachments.length ? `<div class="alert ${r.type === 'Malware' ? 'error' : 'info'}" style="margin:0">${icon('file', 'sm')}<span>Attachments: ${esc(data.attachments.join(', '))}</span></div>` : ''}
          <div class="field">Message text <span class="opt">shown as plain text; links aren't clickable</span><pre class="q-pre">${esc(text || '(empty)')}</pre></div>
          ${data.header ? `<details><summary class="hint" style="cursor:pointer">Message headers</summary><pre class="q-pre mono">${esc(data.header)}</pre>
            <button class="btn sm ghost" data-copy-hdr>${icon('copy', 'sm')}Copy headers</button></details>` : ''}</div>`;
        $('[data-copy-hdr]', m)?.addEventListener('click', () => copy(data.header, 'Headers copied'));
      } catch (e) {
        $('#qp-body', m).innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
      }
    },
  });
  if (act) quarantineAct(act, [r.id]);
}

// --- tenant allow/block list
async function loadTabl() {
  const s = qs.tabl;
  s.loaded = true;
  $('#tabl-table').innerHTML = exoWait();
  try {
    s.rows = await invoke('list_allow_block', { kind: s.kind });
    drawTabl();
  } catch (e) {
    s.loaded = false;
    $('#tabl-table').innerHTML = emptyState('alert', "Couldn't load the allow/block list", String(e));
  }
}
function drawTabl() {
  const s = qs.tabl;
  const f = $('#tabl-filter').value.trim().toLowerCase();
  const rows = s.rows.filter((r) => !f || [r.value, r.notes, r.action].some((v) => String(v).toLowerCase().includes(f)));
  $('#tabl-count').textContent = s.rows.length ? `${rows.length} of ${s.rows.length}` : '';
  if (!s.rows.length) { $('#tabl-table').innerHTML = emptyState('shield', 'No entries', s.kind === 'Sender' ? 'Block a spammer\'s address or domain, or allow a sender whose mail keeps getting quarantined.' : 'Nothing has been allowed or blocked here.'); return; }
  $('#tabl-table').innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 230px)"><table><thead><tr><th>Entry</th><th>Action</th><th>Expires</th><th>Last used</th><th>Notes</th><th></th></tr></thead><tbody>
    ${rows.map((r) => `<tr><td class="mono">${esc(r.value)}${r.subType && r.subType !== 'Tenant' ? `<div class="sub">${esc(friendlySetting(r.subType))}</div>` : ''}</td>
      <td>${r.action === 'Block' ? '<span class="chip danger">Block</span>' : '<span class="chip success">Allow</span>'}</td>
      <td>${r.expires ? esc(fmtDate(r.expires)) : '<span class="sub">Never</span>'}</td>
      <td>${r.lastUsed ? esc(ago(r.lastUsed)) : '<span class="sub">—</span>'}</td>
      <td>${esc(r.notes)}</td>
      <td style="text-align:right"><button class="btn sm ghost icon" title="Remove" data-tabl-rm="${esc(r.id)}" data-val="${esc(r.value)}">${icon('trash', 'sm')}</button></td></tr>`).join('')}
    </tbody></table></div>`;
}
async function addTablModal() {
  const kind = qs.tabl.kind;
  const what = { Sender: 'Email addresses or domains', Url: 'URLs (wildcards like *.example.com/* are allowed)', FileHash: 'SHA256 file hashes' }[kind];
  const res = await openModal({
    title: 'Add to the allow/block list',
    body: `<div class="stack">
      <div class="seg sm" id="ta-action"><button data-v="Block" class="active">Block</button><button data-v="Allow">Allow</button></div>
      <label class="field">${esc(what)} <span class="opt">one per line, up to 20</span><textarea id="ta-entries" spellcheck="false" style="min-height:120px" placeholder="${kind === 'Sender' ? 'spammer@example.com&#10;badsite.example' : ''}"></textarea></label>
      <label class="field">Remove the entry<select id="ta-expiry">
        <option value="never">Never</option><option value="30" selected>After 30 days</option><option value="7">After 7 days</option><option value="90">After 90 days</option>
        <option value="lastUsed45" data-allow>45 days after it was last needed (allow only)</option></select></label>
      <label class="field">Notes <span class="opt">optional, e.g. ticket number</span><input type="text" id="ta-notes" /></label>
      <span class="hint" id="ta-hint">Blocked senders' mail is sent to quarantine as high-confidence phishing.</span></div>`,
    actions: [{ label: 'Cancel', value: null }, {
      label: 'Add', kind: 'primary',
      value: (m) => ({
        action: $('#ta-action .active', m).dataset.v,
        entries: $('#ta-entries', m).value.split(/[\n,;]+/).map((x) => x.trim()).filter(Boolean),
        expiry: $('#ta-expiry', m).value,
        notes: $('#ta-notes', m).value,
      }),
    }],
    onMount: (m) => {
      $('#ta-action', m).addEventListener('click', (e) => {
        const b = e.target.closest('[data-v]');
        if (!b) return;
        $$('#ta-action button', m).forEach((x) => x.classList.toggle('active', x === b));
        const allow = b.dataset.v === 'Allow';
        $('#ta-hint', m).textContent = allow
          ? 'Allow entries override Microsoft\'s spam filtering but not malware or high-confidence phishing verdicts. Microsoft may refuse "Never" for allow entries; if so, choose a number of days.'
          : 'Blocked senders\' mail is sent to quarantine as high-confidence phishing.';
        if (!allow && $('#ta-expiry', m).value === 'lastUsed45') $('#ta-expiry', m).value = '30';
      });
      setTimeout(() => $('#ta-entries', m).focus(), 50);
    },
  });
  if (!res) return;
  if (!res.entries.length) return toast('Enter at least one entry', 'error');
  try {
    toast(await invoke('add_allow_block', { kind, entries: res.entries, action: res.action, expiry: res.expiry, notes: res.notes }), 'success');
    loadTabl();
  } catch (e) {
    toast(String(e), 'error');
  }
}

function initQuarantine() {
  $('#q-tabs').addEventListener('click', (e) => {
    const b = e.target.closest('[data-t]');
    if (!b) return;
    $$('#q-tabs button').forEach((x) => x.classList.toggle('active', x === b));
    const tabl = b.dataset.t === 'tabl';
    $('#q-messages').classList.toggle('hidden', tabl);
    $('#q-tabl').classList.toggle('hidden', !tabl);
    if (tabl && !qs.tabl.loaded) loadTabl();
  });
  $('#q-range').addEventListener('click', (e) => {
    const b = e.target.closest('[data-d]');
    if (!b) return;
    $$('#q-range button').forEach((x) => x.classList.toggle('active', x === b));
  });
  $('#q-run').addEventListener('click', runQuarantine);
  ['#q-recipient', '#q-sender', '#q-subject'].forEach((s) => $(s).addEventListener('keydown', (e) => { if (e.key === 'Enter') runQuarantine(); }));
  $('#q-results').addEventListener('click', (e) => {
    if (e.target.matches('[data-qall]')) {
      qs.rows.forEach((r) => (e.target.checked ? qs.sel.add(r.id) : qs.sel.delete(r.id)));
      $$('[data-qsel]', $('#q-results')).forEach((c) => (c.checked = e.target.checked));
      return updateQBar();
    }
    const c = e.target.closest('[data-qsel]');
    if (c) { c.checked ? qs.sel.add(c.dataset.qsel) : qs.sel.delete(c.dataset.qsel); return updateQBar(); }
    const tr = e.target.closest('tr[data-qid]');
    const r = tr && qs.rows.find((x) => x.id === tr.dataset.qid);
    if (r) quarantinePreview(r);
  });
  $('#q-release').addEventListener('click', () => quarantineAct('release', [...qs.sel]));
  $('#q-delete').addEventListener('click', () => quarantineAct('delete', [...qs.sel]));
  $('#tabl-kind').addEventListener('click', (e) => {
    const b = e.target.closest('[data-k]');
    if (!b) return;
    $$('#tabl-kind button').forEach((x) => x.classList.toggle('active', x === b));
    qs.tabl.kind = b.dataset.k;
    loadTabl();
  });
  $('#tabl-filter').addEventListener('input', drawTabl);
  $('#tabl-refresh').addEventListener('click', loadTabl);
  $('#tabl-add').addEventListener('click', addTablModal);
  $('#tabl-table').addEventListener('click', async (e) => {
    const b = e.target.closest('[data-tabl-rm]');
    if (!b) return;
    if (!(await confirmModal({ title: 'Remove this entry?', body: `Removes <b>${esc(b.dataset.val)}</b> from the allow/block list. Mail from it is filtered normally again.`, confirm: 'Remove', danger: true }))) return;
    try {
      toast(await invoke('remove_allow_block', { kind: qs.tabl.kind, ids: [b.dataset.tablRm], values: [b.dataset.val] }), 'success');
      qs.tabl.rows = qs.tabl.rows.filter((r) => r.id !== b.dataset.tablRm);
      drawTabl();
    } catch (err) {
      toast(String(err), 'error');
    }
  });
}

// ------------------------------------------------------------------ Entra audit log
const ea = { rows: [], target: null, by: null, seq: 0 };
const EA_ACTIVITIES = [
  'Add member to group', 'Remove member from group', 'Add owner to group', 'Remove owner from group', 'Add group', 'Delete group', 'Update group',
  'Add user', 'Delete user', 'Update user', 'Restore user', 'Hard Delete user', 'Reset user password', 'Change user password', 'Disable account', 'Enable account',
  'Change user license', 'Update user principal name', 'Add member to role', 'Remove member from role', 'Add eligible member to role',
  'Add app role assignment grant to user', 'Remove app role assignment from user', 'Consent to application', 'Add service principal',
  'User registered security info', 'User deleted security info', 'Admin registered security info', 'Admin deleted security info',
  'Add device', 'Delete device', 'Update device', 'Add registered owner to device', 'Update conditional access policy', 'Add conditional access policy',
  'Invite external user', 'Redeem external user invite', 'Update policy',
];
/** Audit values are JSON-encoded strings like '["Sales"]'; show them plainly. */
function auditValue(v) {
  if (v == null || v === '') return '';
  try {
    const p = JSON.parse(v);
    if (Array.isArray(p)) return p.map((x) => (typeof x === 'object' ? JSON.stringify(x) : String(x))).join(', ');
    if (typeof p === 'object') return JSON.stringify(p);
    return String(p);
  } catch { return String(v).replace(/^"|"$/g, ''); }
}
async function runEntraAudit() {
  const days = +($('#ea-range .active')?.dataset.d || 7);
  const my = ++ea.seq;
  $('#ea-results').innerHTML = '<div class="empty"><div class="spinner"></div><p>Searching the audit log…</p></div>';
  try {
    const rows = await invoke('search_directory_audit', { query: { days, targetId: ea.target?.id || null, initiatorId: ea.by?.id || null, activity: $('#ea-activity').value.trim() || null, category: $('#ea-category').value || null } });
    if (my !== ea.seq) return;
    ea.rows = rows;
    $('#ea-filter-bar').classList.toggle('hidden', !rows.length);
    drawEntraAudit();
  } catch (e) {
    if (my === ea.seq) $('#ea-results').innerHTML = emptyState('alert', 'Search failed', String(e));
  }
}
function changeSummary(r) {
  const mods = r.targets.flatMap((t) => t.modified.filter((m) => m.name && !/^Included Updated Properties$/i.test(m.name)));
  return mods.slice(0, 2).map((m) => {
    const o = auditValue(m.old), n = auditValue(m.new);
    return `${m.name}: ${o ? o.slice(0, 40) + ' → ' : ''}${n.slice(0, 50) || '(removed)'}`;
  }).join(' · ') + (mods.length > 2 ? ` · +${mods.length - 2} more` : '');
}
function drawEntraAudit() {
  const el = $('#ea-results');
  if (!ea.rows.length) { el.innerHTML = emptyState('file', 'No audit entries found', 'Nothing matched. Widen the date range, remove a filter, or check the exact activity name.'); return; }
  const f = $('#ea-filter').value.trim().toLowerCase();
  const rows = ea.rows.map((r, i) => [r, i]).filter(([r]) => !f || [r.activity, r.by.name, ...r.targets.map((t) => t.name), changeSummary(r)].some((v) => String(v).toLowerCase().includes(f)));
  el.innerHTML = `<div class="results-head"><h3>${rows.length} change${rows.length === 1 ? '' : 's'}</h3>${ea.rows.length >= 2000 ? '<span class="hint">Showing the newest 2,000; narrow the search to see more.</span>' : ''}</div>
    <div class="table-wrap" style="max-height:calc(100vh - 380px)"><table class="clickable"><thead><tr><th>When</th><th>Activity</th><th>Done by</th><th>Changed</th><th>Details</th></tr></thead><tbody>
    ${rows.slice(0, 1000).map(([r, i]) => `<tr data-i="${i}"><td style="white-space:nowrap">${esc(fmtDate(r.time))}<div class="sub">${esc(ago(r.time))}</div></td>
      <td><b>${esc(r.activity)}</b>${r.result && r.result !== 'success' ? ` <span class="chip danger">${esc(r.result)}</span>` : ''}<div class="sub">${esc(friendlySetting(r.category))}</div></td>
      <td>${esc(r.by.name || '—')}${r.by.kind === 'app' ? '<div class="sub">App</div>' : r.by.ip ? `<div class="sub mono">${esc(r.by.ip)}</div>` : ''}</td>
      <td>${r.targets.map((t) => `<div>${esc(t.name || t.id)}<span class="sub"> · ${esc(t.type)}</span></div>`).join('')}</td>
      <td class="msg">${esc(changeSummary(r))}</td></tr>`).join('')}
    </tbody></table></div>`;
}
function entraAuditDetail(r) {
  openModal({
    title: r.activity,
    wide: true,
    body: `<div class="stack">
      ${kvGrid([['When', fmtDate(r.time)], ['Done by', r.by.name], ['From IP', r.by.ip], ['Result', r.result + (r.reason ? ` · ${r.reason}` : '')], ['Category', friendlySetting(r.category)], ['Service', r.service], ['Correlation ID', `<span class="mono">${esc(r.correlationId)}</span>`, true]])}
      ${r.targets.map((t) => `<div class="section" style="padding-top:6px"><h4>${esc(t.type)}: ${esc(t.name || t.id)}</h4>
        ${t.modified.length ? `<div class="table-wrap" style="max-height:300px;border:1px solid var(--border);border-radius:10px"><table><thead><tr><th>Property</th><th>Before</th><th>After</th></tr></thead><tbody>
          ${t.modified.map((m) => `<tr><td><b>${esc(m.name)}</b></td><td class="msg">${esc(auditValue(m.old)) || '<span class="sub">—</span>'}</td><td class="msg">${esc(auditValue(m.new)) || '<span class="sub">—</span>'}</td></tr>`).join('')}
          </tbody></table></div>` : '<span class="hint">No property changes recorded</span>'}</div>`).join('')}
      ${r.details.length ? `<div class="section" style="padding-top:6px"><h4>Additional details</h4>${kvGrid(r.details.map((d) => [d.key, d.value]))}</div>` : ''}
    </div>`,
    actions: [{ label: 'Close', kind: 'primary', value: null }],
  });
}
function initEntraAudit() {
  $('#ea-activities').innerHTML = EA_ACTIVITIES.map((a) => `<option value="${esc(a)}"></option>`).join('');
  ea.targetPick = picker($('#ea-target'), {
    placeholder: 'Search users or groups…',
    search: async (q) => {
      const [u, g] = await Promise.all([invoke('search_users', { query: q }).catch(() => []), invoke('search_groups', { query: q }).catch(() => [])]);
      return [...u.slice(0, 10).map((x) => ({ ...x, _k: 'user' })), ...g.slice(0, 10).map((x) => ({ ...x, _k: 'group' }))];
    },
    option: (x) => `${x._k === 'user' ? avatar(x.displayName, 'sm') : `<div class="avatar sm" style="background:var(--accent-soft);color:var(--accent)">${icon('users', 'sm')}</div>`}
      <div class="name"><b>${esc(x.displayName)}</b><span>${esc(x._k === 'user' ? x.userPrincipalName : x.mail || x.kind)}</span></div>`,
    selected: (x) => `<div class="picked">${x._k === 'user' ? avatar(x.displayName) : `<div class="gi">${icon('users')}</div>`}<div class="name"><b>${esc(x.displayName)}</b><span>${esc(x._k === 'user' ? x.userPrincipalName : 'Group')}</span></div>
      <button class="btn sm ghost icon" data-clear>${icon('x', 'sm')}</button></div>`,
    onChange: (x) => (ea.target = x),
  });
  userPicker($('#ea-by'), { placeholder: 'Who made the change…', onChange: (x) => (ea.by = x) });
  $('#ea-range').addEventListener('click', (e) => {
    const b = e.target.closest('[data-d]');
    if (b) $$('#ea-range button').forEach((x) => x.classList.toggle('active', x === b));
  });
  $('#ea-run').addEventListener('click', runEntraAudit);
  $('#ea-activity').addEventListener('keydown', (e) => { if (e.key === 'Enter') runEntraAudit(); });
  $('#ea-filter').addEventListener('input', drawEntraAudit);
  $('#ea-results').addEventListener('click', (e) => { const tr = e.target.closest('tr[data-i]'); if (tr) entraAuditDetail(ea.rows[+tr.dataset.i]); });
  $('#ea-export').addEventListener('click', () => {
    if (!ea.rows.length) return toast('Run a search first', 'error');
    saveCsv(`entra-audit-${stamp()}.csv`, ['time', 'activity', 'result', 'doneBy', 'ip', 'targets', 'changes', 'correlationId'],
      ea.rows.map((r) => [r.time, r.activity, r.result, r.by.name, r.by.ip, r.targets.map((t) => t.name || t.id).join('; '), changeSummary(r), r.correlationId].map((v) => csvCell(v))));
  });
}

// ------------------------------------------------------------------ settings & updates
async function checkForUpdate(manual = false) {
  let r;
  try { r = await invoke('check_update'); } catch (e) { if (manual) toast(String(e), 'error'); return null; }
  const el = $('#update-banner');
  if (r.available) {
    el.innerHTML = `<div class="txt"><b>${icon('download', 'sm')}Update available</b><span>v${esc(r.version)} · you have v${esc(r.current)}</span></div>
      <button class="btn sm primary" data-install>Install</button>`;
    el.classList.remove('hidden');
  } else if (!el.dataset.installing) {
    el.classList.add('hidden');
  }
  if (manual) {
    if (r.error) toast(r.quiet ? "Couldn't reach GitHub to check for updates" : r.error, r.building ? 'info' : 'error');
    else if (r.available) toast(`Version ${r.version} is available`, 'success');
    else toast(`You're up to date (v${r.current})`, 'success');
  }
  return r;
}

async function installUpdate() {
  if (!(await confirmModal({ title: 'Install the update?', body: 'Tenant Toolkit downloads the new version from GitHub, checks its signature, then closes, installs it and reopens. Unfinished work in the app is lost; saved sign-ins are kept.', confirm: 'Install and restart' }))) return;
  const el = $('#update-banner');
  el.dataset.installing = '1';
  el.innerHTML = `<div class="txt"><b>${icon('download', 'sm')}Downloading update…</b><span class="mini-bar" style="width:100%;margin-top:6px"><i id="upd-bar" style="width:0%"></i></span></div>`;
  try {
    await invoke('install_update');
  } catch (e) {
    delete el.dataset.installing;
    toast(String(e), 'error');
    checkForUpdate();
  }
}

function setCompact(on) {
  document.body.classList.toggle('compact', on);
  app.settings.compact = on;
  invoke('set_preferences', { compact: on }).catch(() => {});
}
/** Reads a picked image file as a data URL. */
function pickImage() {
  return new Promise((resolve) => {
    const inp = document.createElement('input');
    inp.type = 'file';
    inp.accept = 'image/png,image/jpeg';
    inp.onchange = () => {
      const f = inp.files[0];
      if (!f) return resolve(null);
      const rd = new FileReader();
      rd.onload = () => resolve(rd.result);
      rd.readAsDataURL(f);
    };
    inp.click();
  });
}
async function settingsModal() {
  const ver = await invoke('app_version').catch(() => '');
  const logo = await invoke('get_report_logo').catch(() => null);
  await openModal({
    title: 'Settings',
    body: `<div class="stack">
      <div><b>Tenant Toolkit v${esc(ver)}</b></div>
      <span class="hint">Updates come from the project's GitHub releases. The app checks when it starts and every few hours, and shows <b>Update available</b> in the sidebar when there's a new version. Each update is signed, and the app refuses any download whose signature doesn't match.</span>
      <div id="st-status" class="hint"></div>
      <div class="settings-sec"><b>Display</b>
        <label class="switch"><input type="checkbox" id="st-compact" ${document.body.classList.contains('compact') ? 'checked' : ''} /><span class="track"></span>Compact rows in lists and tables</label></div>
      <div class="settings-sec"><b>Client reports</b>
        <span class="hint">Shown at the top of Excel reports: "Prepared for <i>client</i> by <i>your company</i>", with your logo.</span>
        <label class="field">Your company name<input type="text" id="st-brand" maxlength="80" placeholder="For example Acme IT" value="${esc(app.settings.brandName || '')}" /></label>
        <div class="mt-row"><div class="logo-box" id="st-logo">${logo ? `<img src="${logo}" alt="Report logo" />` : '<span class="hint">No logo</span>'}</div>
          <button class="btn sm" id="st-logo-pick">Choose logo…</button><button class="btn sm ghost ${logo ? '' : 'hidden'}" id="st-logo-clear">Remove</button></div>
        <span class="hint">PNG or JPEG, under 1 MB. A wide logo works best.</span></div>
    </div>`,
    onMount: (m) => {
      $('#st-compact', m).addEventListener('change', (e) => setCompact(e.target.checked));
      $('#st-brand', m).addEventListener('change', (e) => {
        app.settings.brandName = e.target.value.trim();
        invoke('set_preferences', { brandName: app.settings.brandName }).then(() => toast('Company name saved', 'success', { log: false })).catch((err) => toast(String(err), 'error'));
      });
      $('#st-logo-pick', m).addEventListener('click', async () => {
        const data = await pickImage();
        if (!data) return;
        try {
          await invoke('set_report_logo', { data });
          $('#st-logo', m).innerHTML = `<img src="${data}" alt="Report logo" />`;
          $('#st-logo-clear', m).classList.remove('hidden');
          toast('Logo saved', 'success', { log: false });
        } catch (e) { toast(String(e), 'error'); }
      });
      $('#st-logo-clear', m).addEventListener('click', async () => {
        await invoke('set_report_logo', { data: null }).catch(() => {});
        $('#st-logo', m).innerHTML = '<span class="hint">No logo</span>';
        $('#st-logo-clear', m).classList.add('hidden');
      });
    },
    actions: [
      { label: 'Release notes', value: () => { invoke('open_url', { url: 'https://github.com/JSKable/tenant-toolkit/releases' }).catch((e) => toast(String(e), 'error')); return undefined; } },
      {
        label: 'Check for updates',
        value: (m) => {
          $('#st-status', m).innerHTML = '<span class="spinner sm"></span> Checking GitHub…';
          checkForUpdate(true).then((r) => { if ($('#st-status', m)) $('#st-status', m).textContent = !r ? '' : r.available ? `Version ${r.version} is available: use the Install button in the sidebar.` : r.error ? "Couldn't check right now." : 'You have the latest version.'; });
          return undefined;
        },
      },
      { label: 'Close', kind: 'primary', value: null },
    ],
  });
}

function initUpdates() {
  $('#settings-btn').addEventListener('click', settingsModal);
  $('#update-banner').addEventListener('click', (e) => { if (e.target.closest('[data-install]')) installUpdate(); });
  listen('update-progress', (e) => {
    const { done, total } = e.payload || {};
    const bar = $('#upd-bar');
    if (bar && total) bar.style.width = `${Math.min(100, Math.round((done / total) * 100))}%`;
  });
  setTimeout(() => checkForUpdate(), 4000);
  setInterval(() => checkForUpdate(), 4 * 3600 * 1000);
}

// ------------------------------------------------------------------ group membership (bulk add / remove)
let groupPick, groupMode = 'add';
function updateGroupCount() {
  $('#group-count').textContent = parseIdentifiers($('#group-users').value).length;
}
function setGroupMode(mode) {
  groupMode = mode;
  const adding = mode === 'add';
  $$('#group-mode button').forEach((x) => x.classList.toggle('active', x.dataset.mode === mode));
  $('#group-users-title').textContent = adding ? 'Users to add' : 'Users to remove';
  $('#group-run span').textContent = adding ? 'Add to group' : 'Remove from group';
  $('#group-run').classList.toggle('primary', adding);
  $('#group-run').classList.toggle('danger', !adding);
  $('#group-run svg').innerHTML = ICONS[adding ? 'users' : 'userMinus'];
  $('#view-group .action-bar .hint').textContent = adding
    ? "Validate checks each user exists and whether they're already a member, without changing anything."
    : "Validate checks each user exists and whether they're actually a member, without changing anything.";
  $('#group-results').innerHTML = '';
}
async function runGroup(dry) {
  const g = groupPick.get();
  if (!g) return toast('Choose a group first', 'error');
  if (!g.manageable) return toast(g.reason, 'error');
  const users = parseIdentifiers($('#group-users').value);
  if (!users.length) return toast('Add at least one user', 'error');
  const adding = groupMode === 'add';
  const n = `<b>${users.length}</b> user${users.length > 1 ? 's' : ''}`;
  if (!dry && !(await confirmModal(adding
    ? { title: 'Add members?', body: `Add up to ${n} to <b>${esc(g.displayName)}</b>. People who are already members are skipped.`, confirm: 'Add members' }
    : { title: 'Remove members?', body: `Remove up to ${n} from <b>${esc(g.displayName)}</b>. They lose any access, apps, licences or policies that come from this group. People who aren't members are skipped.`, confirm: 'Remove members', danger: true }))) return;
  setBusy(true);
  $('#group-results').innerHTML = '';
  startProgress('#group-progress', 'Starting');
  try {
    const rows = await invoke(adding ? 'bulk_add_to_group' : 'bulk_remove_from_group', { groupId: g.id, users, dryRun: dry });
    renderResults($('#group-results'), rows, {
      title: dry ? 'Validation' : adding ? `Added to ${g.displayName}` : `Removed from ${g.displayName}`,
      fileName: `group-${adding ? 'add' : 'remove'}-${slug(g.displayName)}-${stamp()}.csv`,
      columns: USER_COLUMNS,
    });
    summarise(rows, adding ? 'added' : 'removed');
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}

// ------------------------------------------------------------------ invite guests
let inviteGroupPick;
function parseInvites(text) {
  const out = [];
  const seen = new Set();
  for (let line of text.split(/\r?\n/)) {
    line = line.trim();
    if (!line) continue;
    let email, name = '';
    const m = line.match(/^(.*)<\s*([^>]+)\s*>\s*,?\s*$/);
    if (m) {
      email = m[2].trim();
      name = m[1].replace(/[",]/g, '').trim();
    } else {
      const parts = line.split(/[,\t;]/).map((s) => s.trim().replace(/^"|"$/g, ''));
      const ei = parts.findIndex((p) => p.includes('@'));
      if (ei < 0) {
        if (/e-?mail/i.test(line)) continue; // header row
        email = parts[0];
      } else {
        email = parts[ei];
        name = parts.filter((p, i) => i !== ei && p).join(' ');
      }
    }
    if (seen.has(email.toLowerCase())) continue;
    seen.add(email.toLowerCase());
    out.push({ email, displayName: name, valid: emailRe.test(email) });
  }
  return out;
}
function updateInviteCount() {
  const rows = parseInvites($('#invite-list').value);
  $('#invite-count').textContent = rows.length;
  const bad = rows.filter((r) => !r.valid).length;
  $('#invite-invalid').innerHTML = bad ? `<b style="color:var(--danger)">${bad}</b> invalid` : '';
}
async function importInviteCsv() {
  const f = await pickFile();
  if (!f) return;
  const { headers, items } = csvObjects(f.text);
  const ecol = ['email', 'emailaddress', 'mail', 'inviteduseremailaddress', 'invitedemail', 'emailaddresstoinvite'].find((c) => headers.includes(c));
  const ncol = ['displayname', 'name', 'fullname', 'inviteduserdisplayname'].find((c) => headers.includes(c));
  let lines;
  if (ecol) {
    lines = items.filter((r) => r[ecol]).map((r) => {
      const name = ncol ? r[ncol] : [r.firstname || r.givenname, r.lastname || r.surname].filter(Boolean).join(' ');
      return name ? `${r[ecol]}, ${name.replace(/,/g, ' ')}` : r[ecol];
    });
  } else {
    lines = f.text.split(/\r?\n/).filter((l) => l.includes('@'));
  }
  const ta = $('#invite-list');
  ta.value = (ta.value.trim() ? ta.value.trim() + '\n' : '') + lines.join('\n');
  updateInviteCount();
  toast(`Imported ${lines.length} guests from ${f.name}`, 'success');
}
async function runInvite(dry) {
  const rows = parseInvites($('#invite-list').value).map(({ email, displayName }) => ({ email, displayName }));
  if (!rows.length) return toast('Add at least one email address', 'error');
  const g = inviteGroupPick.get();
  if (g && !g.manageable) return toast(`Group: ${g.reason}`, 'error');
  const send = $('#invite-send').checked;
  if (!dry && !(await confirmModal({
    title: 'Send invitations?',
    body: `Invite <b>${rows.length}</b> guest${rows.length > 1 ? 's' : ''}${send ? ' and email them an invitation' : ' without sending emails'}${g ? `, then add them to <b>${esc(g.displayName)}</b>` : ''}.`,
    confirm: 'Send invitations',
  }))) return;
  setBusy(true);
  $('#invite-results').innerHTML = '';
  startProgress('#invite-progress', 'Starting');
  try {
    const res = await invoke('bulk_invite', {
      rows,
      options: {
        redirectUrl: $('#invite-redirect').value.trim(),
        sendEmail: send,
        message: $('#invite-msg').value,
        groupId: g?.id ?? null,
        skipExisting: $('#invite-skip').checked,
        dryRun: dry,
      },
    });
    renderResults($('#invite-results'), res, {
      title: dry ? 'Validation' : 'Invitations',
      fileName: `guest-invites-${stamp()}.csv`,
      columns: [
        { key: 'input', label: 'Email', render: (r) => `<span class="mono">${esc(r.input)}</span>` },
        { key: 'displayName', label: 'Name' },
        { key: 'redeemUrl', label: 'Redemption link', raw: true, render: (r) => (r.redeemUrl ? copyCell(r.redeemUrl, 'Copy link') : '<span class="sub">—</span>') },
        { key: 'objectId', exportOnly: true },
      ],
    });
    summarise(res, 'invited');
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}

// ------------------------------------------------------------------ create: single
let singleGroups, singleShared, singleSkus;
const form = () => $('#single-form');
const fval = (name) => form().elements[name];

function deaccent(s) {
  return s.normalize('NFD').replace(/[̀-ͯ]/g, '');
}
function autoFill() {
  const g = fval('givenName').value.trim();
  const s = fval('surname').value.trim();
  if (fval('displayName').dataset.touched !== '1') fval('displayName').value = [g, s].filter(Boolean).join(' ');
  if (fval('alias').dataset.touched !== '1') {
    fval('alias').value = deaccent([g, s].filter(Boolean).join('.')).toLowerCase().replace(/[^a-z0-9._-]/g, '');
  }
}
function collectSingle() {
  const el = form().elements;
  const alias = el.alias.value.trim();
  const upn = alias.includes('@') ? alias : `${alias}@${el.domain.value}`;
  return {
    givenName: el.givenName.value.trim(),
    surname: el.surname.value.trim(),
    displayName: el.displayName.value.trim(),
    userPrincipalName: alias ? upn : '',
    password: el.password.value,
    forceChangePassword: el.forceChangePassword.checked,
    accountEnabled: el.accountEnabled.checked,
    usageLocation: el.usageLocation.value.trim(),
    jobTitle: el.jobTitle.value.trim(),
    department: el.department.value.trim(),
    companyName: el.companyName.value.trim(),
    officeLocation: el.officeLocation.value.trim(),
    employeeId: el.employeeId.value.trim(),
    mobilePhone: el.mobilePhone.value.trim(),
    city: el.city.value.trim(),
    country: el.country.value.trim(),
    manager: el.manager.value.trim(),
  };
}
/** One line in the sticky bar: what pressing Create will do. */
function updateSingleSummary() {
  const el = $('#single-summary');
  if (!el || !singleGroups || !singleSkus) return;
  const u = collectSingle();
  if (!u.userPrincipalName) { el.innerHTML = 'Fill in a name to see what will be created. A strong password is generated if you leave it blank.'; return; }
  const lic = singleSkus.get().map((id) => app.skus.find((k) => k.skuId === id)).filter(Boolean).map((k) => skuName(k.skuPartNumber));
  const g = groupOptions([...singleGroups.get(), ...copiedGroups()]);
  const ng = g.extraGroupIds.length + g.distributionListIds.length;
  const nm = singleShared.get().length;
  const bits = [
    lic.length ? esc(lic.length > 2 ? `${lic.length} licences` : lic.join(', ')) : '<span class="warn-text">no licence</span>',
    ng && `${ng} group${ng > 1 ? 's' : ''}`,
    nm && `${nm} shared mailbox${nm > 1 ? 'es' : ''}`,
    u.manager && `manager ${esc(u.manager)}`,
    !u.accountEnabled && '<span class="warn-text">sign-in blocked</span>',
  ].filter(Boolean);
  el.innerHTML = `Creates <b>${esc(u.userPrincipalName)}</b> · ${bits.join(' · ')}`;
}

function resetSingle() {
  const domain = fval('domain').value;
  form().reset();
  fval('domain').value = domain;
  fval('displayName').dataset.touched = '';
  fval('alias').dataset.touched = '';
  fval('password').type = 'password';
  $('#single-tap-life').classList.add('hidden');
  copyPick.clear();
  copyGroups = [];
  $('#copy-summary').innerHTML = '';
  singleGroups.clear();
  singleShared.clear();
  singleSkus.clear();
  $('#single-result').innerHTML = '';
  updateSingleSummary();
  fval('givenName').focus();
}
async function runSingle(dry) {
  const u = collectSingle();
  if (!u.userPrincipalName) return toast('Enter a username', 'error');
  const groups = groupOptions([...singleGroups.get(), ...copiedGroups()]);
  const sharedMailboxes = singleShared.get();
  if (!dry) await exchangeHeadsUp(groups.distributionListIds.length || sharedMailboxes.length);
  setBusy(true);
  const out = $('#single-result');
  out.innerHTML = '';
  try {
    const [r] = await invoke('create_users', { rows: [u], options: { groupId: null, licenseSkuIds: singleSkus.get(), dryRun: dry, ...groups, sharedMailboxes } });
    if (r.status === 'failed') {
      out.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(r.message)}</div></div>`;
    } else if (dry) {
      const n = groups.extraGroupIds.length + groups.distributionListIds.length;
      const extras = [n && `${n} group${n > 1 ? 's' : ''}`, sharedMailboxes.length && `${sharedMailboxes.length} shared mailbox${sharedMailboxes.length > 1 ? 'es' : ''}`].filter(Boolean);
      out.innerHTML = `<div class="alert info">${icon('check', 'sm')}<div><b>${esc(u.userPrincipalName)}</b> is available and everything looks valid${extras.length ? `; they'll be added to ${extras.join(' and ')}` : ''}.${r.message && /licen[cs]e/i.test(r.message) ? `<div class="hint">${esc(r.message)}</div>` : ''}</div></div>`;
    } else {
      let tap = null, tapErr = '';
      if ($('#single-tap').checked) {
        out.innerHTML = `<div class="card card-pad"><div class="picker-msg"><span class="spinner sm"></span>Account created. Issuing the Temporary Access Pass…</div></div>`;
        try {
          tap = await invoke('create_tap', { id: r.objectId, lifetimeMinutes: +$('#single-tap-life').value, usableOnce: false, replace: false });
        } catch (e) { tapErr = String(e); }
      }
      const tapUntil = tap ? fmtDate(new Date(new Date(tap.start).getTime() + tap.lifetimeMinutes * 60000)) : '';
      const creds = `Username: ${r.userPrincipalName}\nPassword: ${r.password}`
        + (tap ? `\nTemporary Access Pass: ${tap.code} (valid until ${tapUntil})\n\nSet up MFA at https://aka.ms/mysecurityinfo using the pass.` : '');
      out.innerHTML = `<div class="card success-card">
        <div class="ok">${icon('check', 'lg')}</div>
        <div style="flex:1;min-width:0">
          <h3>${esc(r.displayName)} was created</h3>
          <div class="hint">${esc(r.message)}</div>
          ${groups.distributionListIds.length || sharedMailboxes.length ? `<div class="hint">${icon('clock', 'sm')} The Exchange changes are listed under Exchange steps at the top of this page, and carry on even if you close the app.</div>` : ''}
          <dl class="cred">
            <dt>Username</dt><dd class="selectable">${esc(r.userPrincipalName)}</dd><button class="btn sm ghost icon" data-copy="${esc(r.userPrincipalName)}">${icon('copy', 'sm')}</button>
            <dt>Password</dt><dd class="selectable">${esc(r.password)}</dd><button class="btn sm ghost icon" data-copy="${esc(r.password)}">${icon('copy', 'sm')}</button>
            ${tap ? `<dt>Access Pass</dt><dd class="selectable">${esc(tap.code)}<div class="hint">Valid until ${esc(tapUntil)}</div></dd><button class="btn sm ghost icon" data-copy="${esc(tap.code)}">${icon('copy', 'sm')}</button>` : ''}
          </dl>
          ${tapErr ? `<div class="alert warn" style="margin:0 0 12px">${icon('alert', 'sm')}<span>The account was created but the Temporary Access Pass wasn't: ${esc(tapErr)}</span></div>` : ''}
          <div style="display:flex;gap:8px">
            <button class="btn primary sm" data-copy="${esc(creds)}">${icon('copy', 'sm')}Copy credentials</button>
            <button class="btn sm" data-lookup="${esc(r.objectId)}">${icon('search', 'sm')}View user</button>
            <button class="btn sm" data-another>${icon('userPlus', 'sm')}Create another</button>
          </div>
        </div></div>`;
      toast(`Created ${r.userPrincipalName}`, 'success');
      loadSkus();
    }
  } catch (e) {
    out.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  } finally {
    setBusy(false);
  }
}

// ------------------------------------------------------------------ Exchange steps queue (create)
const exq = { rows: [], announced: false };
const untilText = (secs) => {
  const d = secs * 1000 - Date.now();
  return d <= 0 ? 'any moment' : d < 60000 ? 'in under a minute' : `in ${Math.round(d / 60000)} min`;
};
async function loadExchangeQueue() {
  try { exq.rows = await invoke('list_exchange_queue'); } catch { exq.rows = []; }
  if (!exq.announced) {
    exq.announced = true;
    const n = exq.rows.filter((r) => !r.failed).length;
    if (n) toast(`${n} Exchange step${n > 1 ? 's' : ''} for new accounts ${n > 1 ? 'are' : 'is'} still finishing in the background`, 'info');
  }
  drawExchangeQueue();
}
function drawExchangeQueue() {
  const rows = exq.rows;
  const failed = rows.filter((r) => r.failed).length;
  const waiting = rows.length - failed;
  const badge = $('#exq-count');
  badge.textContent = rows.length;
  badge.classList.toggle('hidden', !rows.length);
  badge.classList.toggle('danger', failed > 0);
  const el = $('#exq-panel');
  if (!rows.length) { el.innerHTML = ''; return; }
  const cur = app.session?.tenantId;
  el.innerHTML = `<div class="card results exq">
    <div class="results-head"><h3>${icon('clock', 'sm')}Exchange steps</h3>
      <span class="hint">${[waiting && `${waiting} waiting`, failed && `${failed} failed`].filter(Boolean).join(' · ')}. They carry on in the background, even after you close the app.</span>
      <span class="spacer"></span>
      ${waiting ? `<button class="btn sm" data-exq-retry="">${icon('refresh', 'sm')}Retry now</button>` : ''}
      ${failed ? `<button class="btn sm ghost" data-exq-clear>Clear failed</button>` : ''}
    </div>
    <div class="table-wrap"><table><thead><tr><th>New account</th><th>Step</th><th>Status</th><th></th></tr></thead><tbody>
    ${rows.map((r) => `<tr>
      <td>${esc(r.user)}${r.tenantId !== cur ? `<div class="sub">${esc(r.tenantName)}</div>` : ''}</td>
      <td>${esc(r.label)}</td>
      <td>${r.failed ? '<span class="chip failed">Failed</span>' : '<span class="chip info">Waiting</span>'}
        <div class="sub">${esc(r.note)}${r.failed ? '' : ` · next try ${esc(untilText(r.nextTry))}`}</div></td>
      <td class="row-actions"><button class="btn sm ghost" data-exq-retry="${esc(r.id)}">Retry</button>
        <button class="btn sm ghost icon" data-exq-dismiss="${esc(r.id)}" title="Remove from the list">${icon('x', 'sm')}</button></td>
    </tr>`).join('')}
    </tbody></table></div></div>`;
}
async function retryExchange(ids) {
  const jobs = ids.length ? exq.rows.filter((r) => ids.includes(r.id)) : exq.rows;
  // Waiting on an Exchange sign-in for this tenant: sign in now, through the browser if needed.
  const connect = jobs.some((r) => r.tenantId === app.session?.tenantId && /sign-in/i.test(r.note));
  try {
    const n = await invoke('retry_exchange_jobs', { ids, connect });
    toast(`Trying ${n} Exchange step${n === 1 ? '' : 's'} again`, 'info');
  } catch (e) { toast(String(e), 'error'); }
}
async function dismissExchange(ids, ask) {
  if (ask && !(await confirmModal({ title: 'Remove this step?', body: "It won't be tried again. You can make the change by hand from the user's lookup page.", confirm: 'Remove', danger: true }))) return;
  try { await invoke('dismiss_exchange_jobs', { ids }); } catch (e) { toast(String(e), 'error'); }
}

/** Before Exchange steps, say that a browser sign-in is coming, if it is, rather than surprising people with it. */
async function exchangeHeadsUp(needed) {
  if (!needed || (await invoke('exchange_signed_in').catch(() => true))) return;
  toast('A browser window will open once so you can sign in to Exchange Online. It adds the new account to distribution lists and shared mailboxes.', 'info', { log: false });
}

// ------------------------------------------------------------------ create: bulk
let bulkGroups, bulkShared, bulkSkus;
let bulkRows = [];
const BULK_MAP = {
  displayname: 'displayName', name: 'displayName', fullname: 'displayName',
  givenname: 'givenName', firstname: 'givenName', first: 'givenName',
  surname: 'surname', lastname: 'surname', last: 'surname', familyname: 'surname',
  userprincipalname: 'userPrincipalName', upn: 'userPrincipalName', username: 'userPrincipalName', signinname: 'userPrincipalName',
  mailnickname: 'mailNickname', alias: 'mailNickname',
  password: 'password', initialpassword: 'password',
  forcechangepassword: 'forceChangePassword', forcepasswordchange: 'forceChangePassword', mustchangepassword: 'forceChangePassword',
  accountenabled: 'accountEnabled', enabled: 'accountEnabled', blocksignin: '!accountEnabled',
  usagelocation: 'usageLocation', jobtitle: 'jobTitle', title: 'jobTitle', department: 'department', dept: 'department',
  officelocation: 'officeLocation', office: 'officeLocation', companyname: 'companyName', company: 'companyName',
  mobilephone: 'mobilePhone', mobile: 'mobilePhone', employeeid: 'employeeId', city: 'city', country: 'country',
  manager: 'manager', managerupn: 'manager', manageremail: 'manager',
  groups: 'groups', group: 'groups', distributionlists: 'groups', distributionlist: 'groups',
  sharedmailboxes: 'sharedMailboxes', sharedmailbox: 'sharedMailboxes', fullaccess: 'sharedMailboxes',
  sendas: 'sendAs', sharedmailboxessendas: 'sendAs',
};
const parseBool = (v) => (/^(true|yes|y|1)$/i.test(v) ? true : /^(false|no|n|0)$/i.test(v) ? false : null);

function loadBulkCsv(name, text) {
  const { headers, items } = csvObjects(text);
  if (!headers.some((h) => BULK_MAP[h] === 'userPrincipalName')) {
    toast('The CSV needs a userPrincipalName (or username) column', 'error');
    return;
  }
  bulkRows = items.map((r) => {
    const u = {};
    for (const [h, v] of Object.entries(r)) {
      const key = BULK_MAP[h];
      if (!key || v === '') continue;
      if (key === 'forceChangePassword' || key === 'accountEnabled') u[key] = parseBool(v);
      else if (key === '!accountEnabled') { const b = parseBool(v); u.accountEnabled = b === null ? null : !b; }
      else if (!u[key]) u[key] = v;
    }
    return u;
  });
  const ignored = headers.filter((h) => h && !BULK_MAP[h]);
  $('#bulk-file-info').innerHTML = `<span>${icon('file', 'sm')} <b>${esc(name)}</b></span><span><b>${bulkRows.length}</b> rows</span>`
    + (ignored.length ? `<span>Ignored columns: ${esc(ignored.join(', '))}</span>` : '');
  renderBulkPreview();
  $('#bulk-results').innerHTML = '';
}
function bulkPrepared() {
  const domain = $('#bulk-domain').value;
  const usage = $('#bulk-usage').value.trim().toUpperCase();
  const force = $('#bulk-force').checked;
  return bulkRows.map((u) => ({
    ...u,
    userPrincipalName: u.userPrincipalName && !u.userPrincipalName.includes('@') && domain ? `${u.userPrincipalName}@${domain}` : u.userPrincipalName || '',
    usageLocation: u.usageLocation || usage,
    forceChangePassword: u.forceChangePassword ?? force,
  }));
}
function renderBulkPreview() {
  const el = $('#bulk-preview');
  if (!bulkRows.length) { el.innerHTML = ''; return; }
  const rows = bulkPrepared();
  const shown = rows.slice(0, 8);
  const extras = rows.some((u) => u.groups || u.sharedMailboxes || u.sendAs);
  const list = (v) => String(v || '').split(/[;\n]/).map((x) => x.trim()).filter(Boolean);
  el.innerHTML = `<div class="card results" style="margin-top:18px">
    <div class="results-head"><h3>Preview</h3><span class="hint">${shown.length < rows.length ? `First ${shown.length} of ${rows.length} rows` : `${rows.length} rows`}</span></div>
    <div class="table-wrap"><table><thead><tr><th>Name</th><th>UPN</th><th>Job title</th><th>Department</th><th>Manager</th>${extras ? '<th>Own groups &amp; mailboxes</th>' : ''}<th>Password</th></tr></thead><tbody>
    ${shown.map((u) => `<tr><td>${esc(u.displayName || [u.givenName, u.surname].filter(Boolean).join(' '))}</td><td class="mono">${esc(u.userPrincipalName)}</td>
      <td>${esc(u.jobTitle)}</td><td>${esc(u.department)}</td><td>${esc(u.manager)}</td>
      ${extras ? `<td>${[list(u.groups).length && `${list(u.groups).length} group${list(u.groups).length > 1 ? 's' : ''}`, list(u.sharedMailboxes).length + list(u.sendAs).length && `${list(u.sharedMailboxes).length + list(u.sendAs).length} mailbox${list(u.sharedMailboxes).length + list(u.sendAs).length > 1 ? 'es' : ''}`].filter(Boolean).join(', ') || '<span class="sub">—</span>'}</td>` : ''}
      <td>${u.password ? '<span class="chip">Provided</span>' : '<span class="chip accent">Generated</span>'}</td></tr>`).join('')}
    </tbody></table></div></div>`;
}
async function bulkTemplate() {
  const d = $('#bulk-domain').value || 'contoso.com';
  const header = ['displayName', 'givenName', 'surname', 'userPrincipalName', 'password', 'usageLocation', 'jobTitle', 'department', 'officeLocation', 'companyName', 'mobilePhone', 'employeeId', 'city', 'country', 'manager', 'forceChangePassword', 'accountEnabled', 'groups', 'sharedMailboxes', 'sendAs'];
  const lines = [
    ['Adele Vance', 'Adele', 'Vance', `adele.vance@${d}`, '', 'AU', 'Retail Manager', 'Retail', 'Sydney', '', '', 'E1001', 'Sydney', 'Australia', '', 'true', 'true', 'Retail team; retail@' + d, 'store-orders@' + d, ''],
    ['Lee Gu', 'Lee', 'Gu', 'lee.gu', '', 'AU', 'Director', 'Operations', 'Melbourne', '', '', 'E1002', 'Melbourne', 'Australia', `adele.vance@${d}`, 'true', 'true', 'Operations', '', 'ops@' + d],
  ].map((r) => r.map((c) => csvCell(c)));
  saveCsv('create-users-template.csv', header, lines);
}
async function runBulk(dry) {
  if (!bulkRows.length) return toast('Upload a CSV first', 'error');
  const picked = bulkGroups.get();
  const groups = groupOptions(picked);
  const sharedMailboxes = bulkShared.get();
  const rows = bulkPrepared();
  const lic = bulkSkus.get();
  const needsExchange = groups.distributionListIds.length || sharedMailboxes.length || rows.some((r) => r.sharedMailboxes || r.sendAs || r.groups);
  const exoNote = !dry && needsExchange && !(await invoke('exchange_signed_in').catch(() => true))
    ? ' A browser window will open once so you can sign in to Exchange Online, which adds people to distribution lists and shared mailboxes.' : '';
  const also = [
    picked.length && `add them to ${picked.length === 1 ? `<b>${esc(picked[0].displayName)}</b>` : `<b>${picked.length}</b> groups`}`,
    sharedMailboxes.length && `give them access to <b>${sharedMailboxes.length}</b> shared mailbox${sharedMailboxes.length > 1 ? 'es' : ''}`,
    lic.length && `assign <b>${lic.length}</b> licence${lic.length > 1 ? 's' : ''} each`,
  ].filter(Boolean);
  if (!dry && !(await confirmModal({
    title: 'Create accounts?',
    body: `Create <b>${rows.length}</b> account${rows.length > 1 ? 's' : ''}${also.length ? `, ${also.join(', ')}` : ''}. Rows that fail validation are skipped.${groups.distributionListIds.length || sharedMailboxes.length ? ' Distribution list and shared mailbox changes finish in the background once Exchange sees the new accounts.' : ''}${exoNote}`,
    confirm: 'Create accounts',
  }))) return;
  setBusy(true);
  $('#bulk-results').innerHTML = '';
  $('#bulk-fix').innerHTML = '';
  startProgress('#bulk-progress', 'Validating');
  try {
    const res = await invoke('create_users', { rows, options: { groupId: null, licenseSkuIds: lic, dryRun: dry, ...groups, sharedMailboxes } });
    renderResults($('#bulk-results'), res, {
      title: dry ? 'Validation' : 'Created accounts',
      fileName: `new-accounts-${stamp()}.csv`,
      columns: [
        { key: 'userPrincipalName', label: 'User', render: (r) => `${esc(r.displayName)}<div class="sub mono">${esc(r.userPrincipalName || r.input)}</div>` },
        { key: 'displayName', exportOnly: true },
        { key: 'password', label: 'Password', raw: true, render: (r) => (r.password ? copyCell(r.password, '••••••••••') : '<span class="sub">—</span>') },
        { key: 'objectId', exportOnly: true },
      ],
    });
    summarise(res, 'created');
    renderBulkFixes(res, rows, dry);
    if (!dry && res.some((r) => r.status === 'success')) {
      toast('Export the results to keep the generated passwords', 'info');
      loadSkus();
    }
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}

/** Rows that failed, as editable cells: fix them here and validate again instead of editing the CSV. */
const FIX_FIELDS = [['displayName', 'Name'], ['userPrincipalName', 'Username'], ['usageLocation', 'Usage location'], ['manager', 'Manager'],
  ['password', 'Password'], ['groups', 'Groups (;)'], ['sharedMailboxes', 'Shared mailboxes (;)'], ['sendAs', 'Send As (;)']];
function renderBulkFixes(res, sent, dry) {
  const el = $('#bulk-fix');
  const bad = res.map((r, i) => ({ r, i })).filter(({ r }) => r.status === 'failed');
  if (!bad.length) { el.innerHTML = ''; return; }
  const optional = ['password', 'groups', 'sharedMailboxes', 'sendAs'];
  const fields = FIX_FIELDS.filter(([k]) => !optional.includes(k) || bad.some(({ i }) => sent[i][k]));
  el.innerHTML = `<div class="card results bulk-fix">
    <div class="results-head"><h3>${icon('edit', 'sm')}Fix ${bad.length} row${bad.length > 1 ? 's' : ''}</h3>
      <span class="hint">${dry ? 'Edit the cells, then validate again.' : "These weren't created. Edit them, then validate; only these rows are kept."}</span>
      <span class="spacer"></span><button class="btn primary sm" id="bulk-fix-run">${icon('check', 'sm')}Validate again</button></div>
    <div class="table-wrap"><table><thead><tr>${fields.map(([, l]) => `<th>${esc(l)}</th>`).join('')}</tr></thead><tbody>
    ${bad.map(({ r, i }) => `<tr>${fields.map(([k]) => `<td><input type="text" spellcheck="false" data-fix="${i}" data-k="${k}" value="${esc(sent[i][k] ?? '')}" /></td>`).join('')}</tr>
      <tr class="fix-msg"><td colspan="${fields.length}">${icon('alert', 'sm')}${esc(r.message)}</td></tr>`).join('')}
    </tbody></table></div></div>`;
  $('#bulk-fix-run').addEventListener('click', () => {
    $$('[data-fix]', el).forEach((inp) => { bulkRows[+inp.dataset.fix][inp.dataset.k] = inp.value.trim(); });
    if (!dry) {
      // The rest were created: keep only the rows that failed.
      bulkRows = bad.map(({ i }) => bulkRows[i]);
      toast(`Kept the ${bulkRows.length} row${bulkRows.length > 1 ? 's' : ''} that weren't created. Press Create accounts once they pass.`, 'info', { log: false });
    }
    renderBulkPreview();
    runBulk(true);
  });
  setTimeout(() => $('[data-fix]', el)?.focus(), 50);
}

// ------------------------------------------------------------------ licences (bulk)
let licSkus, licMode = 'add';
function updateLicCount() {
  $('#lic-count').textContent = parseIdentifiers($('#lic-users').value).length;
}
async function runLicenses(dry) {
  const skus = licSkus.get();
  if (!skus.length) return toast('Choose at least one licence', 'error');
  const users = parseIdentifiers($('#lic-users').value);
  if (!users.length) return toast('Add at least one user', 'error');
  const names = app.skus.filter((k) => skus.includes(k.skuId)).map((k) => esc(skuName(k.skuPartNumber))).join(', ');
  const adding = licMode === 'add';
  if (!dry && !(await confirmModal({
    title: adding ? 'Assign licences?' : 'Remove licences?',
    body: `${adding ? 'Assign' : 'Remove'} <b>${names}</b> ${adding ? 'to' : 'from'} up to <b>${users.length}</b> user${users.length > 1 ? 's' : ''}.`,
    confirm: adding ? 'Assign' : 'Remove', danger: !adding,
  }))) return;
  setBusy(true);
  $('#lic-results').innerHTML = '';
  startProgress('#lic-progress', 'Starting');
  try {
    const rows = await invoke('bulk_licenses', { users, add: adding ? skus : [], remove: adding ? [] : skus, dryRun: dry });
    renderResults($('#lic-results'), rows, { title: dry ? 'Validation' : 'Licence changes', fileName: `licences-${stamp()}.csv`, columns: USER_COLUMNS });
    summarise(rows, 'updated');
    if (!dry) loadSkus();
  } catch (e) {
    toast(String(e), 'error');
  } finally {
    endProgress();
    setBusy(false);
  }
}

// ------------------------------------------------------------------ offboarding
let offPick;
const OFF_STEPS = [
  { id: 'block', short: 'Block', title: 'Block sign-in', desc: 'Stops new sign-ins straight away.', on: true },
  { id: 'revoke', short: 'Sign out', title: 'Sign out everywhere', desc: 'Revokes sessions and refresh tokens on every device and app.', on: true },
  { id: 'resetPassword', short: 'Password', title: 'Reset password', desc: 'Sets a random password that nobody knows.', on: true },
  { id: 'retireDevices', short: 'Devices', title: 'Retire personal devices', desc: 'Removes company email, apps and data from their own phones and PCs in Intune. Company-owned devices are listed but left for you to reassign or wipe.', on: true },
  { id: 'removeMfa', short: 'MFA', title: 'Remove MFA methods', desc: 'Deletes their phones, Authenticator app and passkeys, so nothing on their devices can approve a sign-in.', on: true },
  { id: 'autoReply', short: 'Auto-reply', title: 'Set an automatic reply', desc: 'An out-of-office reply for internal and external senders.', on: false, exo: true },
  { id: 'convertShared', short: 'Shared mailbox', title: 'Convert to shared mailbox', desc: 'Keeps the mailbox without a licence (up to 50 GB). Runs before licences are removed.', on: true, exo: true },
  { id: 'hideGal', short: 'Hide', title: 'Hide from address lists', desc: 'Removes them from the global address list.', on: true, exo: true },
  { id: 'delegateMailbox', short: 'Mailbox access', title: 'Give someone access to the mailbox', desc: 'Full Access for a delegate (their manager or someone you choose), optionally with Send As.', on: false, exo: true, delegate: true },
  { id: 'forwardMail', short: 'Forwarding', title: 'Forward new email to the delegate', desc: 'Sends new email on to the delegate, optionally keeping a copy in the mailbox.', on: false, exo: true, delegate: true },
  { id: 'delegateOneDrive', short: 'OneDrive access', title: 'Give someone access to OneDrive', desc: 'Makes the delegate an admin of the OneDrive so they can open and move the files. Runs before licences are removed.', on: false, spo: true, delegate: true },
  { id: 'transferOwnership', short: 'Ownership', title: 'Hand over groups and Teams they own', desc: 'Makes the delegate an owner of every group, Team and distribution list they own, then removes them as owner, so nothing is left without an owner.', on: false, delegate: true },
  { id: 'removeGroups', short: 'Groups', title: 'Remove from all groups', desc: 'Security, Microsoft 365 and distribution groups. Dynamic and AD-synced groups are skipped.', on: true },
  { id: 'removeLicenses', short: 'Licences', title: 'Remove licences', desc: 'Removes directly assigned licences and frees the seats. Licences that include Exchange are kept if the mailbox is over 50 GB, has an archive or is on litigation hold, because it would stop working without one.', on: true },
];
function renderOffSteps() {
  $('#off-steps').innerHTML = OFF_STEPS.map((s) => `<label class="check-row">
      <span class="switch"><input type="checkbox" data-step="${s.id}" ${s.on ? 'checked' : ''} /><span class="track"></span></span>
      <span class="txt"><b>${esc(s.title)}${s.exo ? '<span class="chip info">Exchange</span>' : ''}${s.spo ? '<span class="chip info">SharePoint</span>' : ''}</b><span>${esc(s.desc)}</span></span>
    </label>`).join('');
  syncOoo();
}
function syncOoo() {
  const on = $('#off-steps [data-step=autoReply]').checked;
  $('#off-ooo').classList.toggle('hidden', !on);
  const del = OFF_STEPS.some((s) => s.delegate && $(`#off-steps [data-step=${s.id}]`).checked);
  $('#off-delegate').classList.toggle('hidden', !del);
  $('#off-del-mbx').classList.toggle('hidden', !$('#off-steps [data-step=delegateMailbox]').checked);
  $('#off-del-fwd').classList.toggle('hidden', !$('#off-steps [data-step=forwardMail]').checked);
}
let offDelPick;
/** Who gets mailbox and OneDrive access, for the confirmation. */
function offDelegateNote(steps) {
  if (!steps.some((s) => s.delegate)) return '';
  const p = offDelPick?.get();
  return `<br><br>Access goes to <b>${offDelMode() === 'person' && p ? esc(`${p.displayName} (${p.userPrincipalName})`) : 'their manager'}</b>.`;
}
const offDelMode = () => $('#off-delegate input[name=off-del]:checked')?.value || 'manager';
function syncOffDelegate() {
  $('#off-del-who').classList.toggle('hidden', offDelMode() !== 'person');
}
async function onOffUser(u) {
  const el = $('#off-summary');
  $('#off-results').innerHTML = '';
  if (!u) { el.innerHTML = ''; return; }
  el.innerHTML = '<div class="picker-msg"><span class="spinner sm"></span>Loading details…</div>';
  try {
    const d = await invoke('get_user_details', { id: u.id });
    if (offPick.get()?.id !== u.id) return;
    const x = d.user;
    el.innerHTML = `<div class="summary-card">${avatar(x.displayName, 'lg')}
      <div class="meta"><b>${esc(x.displayName)}</b><div class="hint">${esc(x.jobTitle || '')}${x.department ? ' · ' + esc(x.department) : ''}</div>
        <div class="chip-row">
          ${x.accountEnabled ? '<span class="chip success">Enabled</span>' : '<span class="chip danger">Blocked</span>'}
          <span class="chip">${d.groups.length} groups</span>
          <span class="chip">${d.licenses.length} licences</span>
          ${d.roles.length ? `<span class="chip warn">${icon('shield', 'sm')}${d.roles.length} admin role${d.roles.length > 1 ? 's' : ''}</span>` : ''}
          ${d.manager ? `<span class="chip">Manager: ${esc(d.manager.displayName)}</span>` : ''}
        </div></div></div>
      ${x.onPremisesSyncEnabled ? `<div class="alert warn">${icon('alert', 'sm')}<span>This account is synced from on-premises AD. Blocking and password reset must be done in Active Directory; those steps will fail here.</span></div>` : ''}
      ${d.roles.length ? `<div class="alert warn">${icon('shield', 'sm')}<span>Holds admin roles: ${esc(d.roles.join(', '))}. Remove these in Entra too.</span></div>` : ''}`;
  } catch (e) {
    el.innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
  }
}
async function runOffboard() {
  const steps = OFF_STEPS.filter((s) => $(`#off-steps [data-step=${s.id}]`).checked);
  if (!steps.length) return toast('Choose at least one step', 'error');
  if (steps.some((s) => s.id === 'autoReply') && !$('#off-msg-int').value.trim()) return toast('Enter the automatic reply message', 'error');
  if (steps.some((s) => s.delegate) && offDelMode() === 'person' && !offDelPick?.get()) return toast('Choose who gets access to the mailbox and OneDrive', 'error');
  if (offBulk.mode === 'many') return runOffboardBulk(steps);
  const u = offPick.get();
  if (!u) return toast('Choose the user to offboard', 'error');
  const options = offOptions(u.displayName);
  if (!(await confirmModal({
    title: `Offboard ${u.displayName}?`,
    body: `These steps will run in order:<br>${steps.map((s) => `• ${esc(s.title)}`).join('<br>')}${offDelegateNote(steps)}`,
    confirm: 'Start offboarding', danger: true,
  }))) return;

  setBusy(true);
  const out = $('#off-results');
  out.innerHTML = `<div class="card results"><div class="results-head"><h3>Offboarding ${esc(u.displayName)}</h3><span class="spacer"></span>
    <button class="btn sm hidden" data-export>${icon('download', 'sm')}Export report</button></div>
    <div class="run-list">${steps.map((s) => `<div class="run-row" data-run="${s.id}"><div class="st">${icon('dot', 'sm')}</div>
      <div class="txt"><b>${esc(s.title)}</b><div>Waiting</div></div></div>`).join('')}</div></div>`;
  out.scrollIntoView({ behavior: 'smooth', block: 'start' });
  const report = [];
  const rec = offRecord(u);
  rec.before = await offSnapshot(u.id);
  for (const s of steps) {
    const row = $(`[data-run=${s.id}]`, out);
    row.querySelector('.st').innerHTML = '<span class="spinner sm"></span>';
    row.querySelector('.txt div').textContent = s.exo ? 'Running (Exchange Online may ask you to sign in in your browser)…'
      : s.spo ? 'Running (SharePoint Online may ask you to sign in in your browser)…' : 'Running…';
    try {
      const msg = await invoke('offboard_step', { id: u.id, step: s.id, options });
      row.classList.add('ok');
      row.querySelector('.st').innerHTML = icon('check', 'sm');
      row.querySelector('.txt div').textContent = msg;
      report.push(['success', s.title, msg]);
      rec.steps[s.id] = { ok: true, msg };
    } catch (e) {
      row.classList.add('err');
      row.querySelector('.st').innerHTML = icon('x', 'sm');
      row.querySelector('.txt div').textContent = String(e);
      report.push(['failed', s.title, String(e)]);
      rec.steps[s.id] = { ok: false, msg: String(e) };
    }
  }
  rec.after = await offSnapshot(u.id);
  setBusy(false);
  const failed = report.filter((r) => r[0] === 'failed').length;
  rec.result = failed ? 'Completed with problems' : 'Completed';
  toast(failed ? `Offboarding finished with ${failed} failed step${failed > 1 ? 's' : ''}` : `Offboarded ${u.displayName}`, failed ? 'error' : 'success');
  const exp = $('[data-export]', out);
  exp.classList.remove('hidden');
  exp.addEventListener('click', () => saveOffReport([rec], `offboard-${slug(u.userPrincipalName)}-${stamp()}.csv`));
}

// ------------------------------------------------------------------ offboarding report (one row per account)
/** The account as it is now (groups, licences, roles, manager); null if it can't be read. */
async function offSnapshot(id) {
  try { return await invoke('get_user_details', { id }); } catch { return null; }
}
function offRecord(p) {
  return { upn: p.userPrincipalName, name: p.displayName, id: p.id, startedAt: new Date(), by: app.session?.userPrincipalName || '', steps: {}, before: null, after: null, result: '' };
}
const licNames = (d) => (d?.licenses || []).map((l) => skuName(l.skuPartNumber));
const groupNames = (d) => (d?.groups || []).map((g) => g.displayName);
const minus = (a, b) => a.filter((x) => !b.includes(x));
const OFF_REPORT_HEAD = ['UserPrincipalName', 'DisplayName', 'JobTitle', 'Department', 'Manager', 'OffboardedAt', 'OffboardedBy', 'Result', 'SignInNow',
  ...OFF_STEPS.map((s) => s.title),
  'LicencesBefore', 'LicencesRemoved', 'LicencesStillAssigned', 'GroupsBefore', 'GroupsRemoved', 'GroupsStillMember', 'AdminRolesStillHeld', 'Problems'];
function offReportRow(r) {
  const u = r.before?.user || {};
  const after = r.after;
  const join = (a) => a.join('; ');
  const stillLic = (after?.licenses || []).map((l) => `${skuName(l.skuPartNumber)}${l.viaGroup && !l.direct ? ' (via group)' : ''}`);
  const problems = Object.entries(r.steps).filter(([, v]) => v && !v.ok).map(([k, v]) => `${OFF_STEPS.find((s) => s.id === k)?.short}: ${v.msg}`);
  if (r.before && !r.after && r.result !== 'Not found') problems.push("Couldn't read the account after offboarding");
  const stepCell = (s) => {
    const v = r.steps[s.id];
    if (r.result === 'Not found') return '';
    if (v === undefined) return 'Not selected';
    if (v === null) return 'Not run (stopped)';
    return v.ok ? v.msg : `Failed: ${v.msg}`;
  };
  return [
    r.upn, r.name, u.jobTitle || '', u.department || '', r.before?.manager ? `${r.before.manager.displayName} (${r.before.manager.userPrincipalName})` : '',
    r.result === 'Not found' ? '' : reportDate(r.startedAt.toISOString()), r.by, r.result,
    after ? (after.user.accountEnabled ? 'Enabled' : 'Blocked') : '',
    ...OFF_STEPS.map(stepCell),
    join(licNames(r.before)), after ? join(minus(licNames(r.before), licNames(after))) : '', after ? join(stillLic) : '',
    r.before ? String(groupNames(r.before).length) : '', after ? join(minus(groupNames(r.before), groupNames(after))) : '', after ? join(groupNames(after)) : '',
    after ? join(after.roles || []) : '', join(problems),
  ].map((c) => csvCell(c));
}
function saveOffReport(records, fileName) {
  return saveCsv(fileName, OFF_REPORT_HEAD, records.map(offReportRow));
}


// ------------------------------------------------------------------ offboarding: a list of people
const offBulk = { mode: 'one', checked: null, key: '', stop: false, running: false };
const offInputs = () => parseIdentifiers($('#off-list').value);
/** The automatic reply with {name} filled in. */
function offOptions(name) {
  const fill = (v) => v.replace(/\{name\}/gi, name || '');
  const person = offDelPick?.get();
  return {
    internalMessage: fill($('#off-msg-int').value), externalMessage: fill($('#off-msg-ext').value),
    delegate: offDelMode() === 'person' ? person?.userPrincipalName || '' : 'manager',
    delegateAutomap: $('#off-del-automap').checked, delegateSendAs: $('#off-del-sendas').checked,
    forwardKeepCopy: $('#off-del-keep').checked,
  };
}
function setOffMode(mode) {
  offBulk.mode = mode;
  $$('#off-mode button').forEach((b) => b.classList.toggle('active', b.dataset.mode === mode));
  $('#off-one').classList.toggle('hidden', mode !== 'one');
  $('#off-many').classList.toggle('hidden', mode !== 'many');
  $('#off-results').innerHTML = '';
  updateOffCount();
}
function updateOffCount() {
  const inputs = offInputs();
  $('#off-count').textContent = inputs.length;
  if (offBulk.checked && offBulk.key !== inputs.join('\n').toLowerCase()) {
    $('#off-checked').innerHTML = `<div class="alert info">${icon('info', 'sm')}<span>The list has changed. It's checked again when you start, or click Check list.</span></div>`;
    offBulk.checked = null;
  }
  // Once checked, count only the people who were found.
  const n = offBulk.checked ? offBulk.checked.filter((x) => x.found && !x.duplicate).length : inputs.length;
  $('#off-run').lastChild.textContent = offBulk.mode === 'many' ? (n ? `Offboard ${n} ${n === 1 ? 'person' : 'people'}` : 'Offboard people') : 'Start offboarding';
}
async function checkOffList() {
  const inputs = offInputs();
  if (!inputs.length) { toast('Add at least one email address', 'error'); return null; }
  $('#off-checked').innerHTML = '';
  startProgress('#off-progress', 'Looking up people');
  try {
    offBulk.checked = await invoke('offboard_check', { inputs });
    offBulk.key = inputs.join('\n').toLowerCase();
    drawOffChecked();
    updateOffCount();
    return offBulk.checked;
  } catch (e) {
    $('#off-checked').innerHTML = `<div class="alert error">${icon('alert', 'sm')}<div>${esc(e)}</div></div>`;
    return null;
  } finally {
    $('#off-progress').innerHTML = '';
  }
}
function drawOffChecked() {
  const list = offBulk.checked || [];
  const found = list.filter((x) => x.found && !x.duplicate);
  const missing = list.filter((x) => !x.found);
  const n = (f) => found.filter(f).length;
  const chips = (x) => [
    x.enabled ? '' : '<span class="chip">Already blocked</span>',
    x.synced ? '<span class="chip warn">Synced from AD</span>' : '',
    x.userType === 'Guest' ? '<span class="chip">Guest</span>' : '',
    x.roles?.length ? `<span class="chip warn" title="${esc(x.roles.join(', '))}">${icon('shield', 'sm')}${x.roles.length} admin role${x.roles.length > 1 ? 's' : ''}</span>` : '',
    x.duplicate ? '<span class="chip">Listed twice: done once</span>' : '',
  ].join('');
  $('#off-checked').innerHTML = `
    <div class="chip-row" style="margin-bottom:8px"><span class="chip success">${found.length} found</span>
      ${missing.length ? `<span class="chip danger">${missing.length} not found</span>` : ''}
      ${n((x) => x.synced) ? `<span class="chip warn">${n((x) => x.synced)} synced from AD</span>` : ''}
      ${n((x) => x.roles?.length) ? `<span class="chip warn">${n((x) => x.roles?.length)} with admin roles</span>` : ''}</div>
    ${n((x) => x.synced) ? `<div class="alert warn" style="margin-bottom:8px">${icon('alert', 'sm')}<span>Accounts synced from on-premises AD must be blocked and have their password reset in Active Directory; those two steps will fail for them here.</span></div>` : ''}
    <div class="off-check-list">${list.map((x) => (x.found
      ? `<div class="off-check-row">${avatar(x.displayName, 'sm')}<div class="txt"><b>${esc(x.displayName)}</b><span>${esc(x.userPrincipalName)}${x.jobTitle ? ' · ' + esc(x.jobTitle) : ''}</span></div><div class="chip-row">${chips(x)}</div></div>`
      : `<div class="off-check-row bad">${icon('x', 'sm')}<div class="txt"><b class="mono">${esc(x.input)}</b><span>${esc(x.error || 'Not found')}: skipped</span></div></div>`)).join('')}</div>`;
}
async function runOffboardBulk(steps) {
  let list = offBulk.checked;
  if (!list || offBulk.key !== offInputs().join('\n').toLowerCase()) list = await checkOffList();
  if (!list) return;
  const people = list.filter((x) => x.found && !x.duplicate);
  const missing = list.filter((x) => !x.found).length;
  if (!people.length) return toast('Nobody on the list was found', 'error');
  const roles = people.filter((x) => x.roles?.length).length;
  const ok = await openModal({
    title: `Offboard ${people.length} ${people.length === 1 ? 'person' : 'people'}?`,
    body: `<div class="stack"><span>For each person, these steps run in order:<br>${steps.map((s) => `• ${esc(s.title)}`).join('<br>')}${offDelegateNote(steps)}</span>
      ${missing ? `<span class="hint">${missing} entr${missing === 1 ? 'y wasn’t' : 'ies weren’t'} found and will be skipped.</span>` : ''}
      ${roles ? `<div class="alert warn">${icon('shield', 'sm')}<span>${roles} of them hold admin roles. Remove those in Entra too.</span></div>` : ''}
      <span>Type <b>${people.length}</b> to confirm.</span><input type="text" id="off-confirm" autocomplete="off" /></div>`,
    actions: [{ label: 'Cancel', value: null }, { label: 'Start offboarding', kind: 'danger', value: (m) => ($('#off-confirm', m).value.trim() === String(people.length) ? true : (toast(`Type ${people.length} to confirm`, 'error'), undefined)) }],
  });
  if (!ok) return;

  setBusy(true);
  offBulk.stop = false;
  offBulk.running = true;
  const out = $('#off-results');
  const cell = (cls, title, ic) => `<span class="off-st ${cls}" title="${esc(title)}">${ic}</span>`;
  out.innerHTML = `<div class="card results"><div class="results-head"><h3>Offboarding ${people.length} ${people.length === 1 ? 'person' : 'people'}</h3>
      <span class="hint" id="off-bulk-status"></span><span class="spacer"></span>
      <button class="btn sm ghost" data-stop>Stop after this person</button>
      <button class="btn sm ghost hidden" data-steplog>${icon('list', 'sm')}Step log</button>
      <button class="btn sm hidden" data-export>${icon('download', 'sm')}Export report</button></div>
    <div class="table-wrap"><table class="off-grid"><thead><tr><th>Person</th>${steps.map((s) => `<th title="${esc(s.title)}">${esc(s.short)}</th>`).join('')}<th>Problems</th></tr></thead>
    <tbody>${people.map((p, i) => `<tr data-p="${i}"><td><b>${esc(p.displayName)}</b><div class="sub">${esc(p.userPrincipalName)}</div></td>
      ${steps.map((s) => `<td data-s="${s.id}">${cell('wait', 'Waiting', icon('dot', 'sm'))}</td>`).join('')}<td class="sub" data-problems></td></tr>`).join('')}</tbody></table></div></div>`;
  out.scrollIntoView({ behavior: 'smooth', block: 'start' });
  $('[data-stop]', out).addEventListener('click', (e) => { offBulk.stop = true; e.target.disabled = true; e.target.textContent = 'Stopping…'; });

  const report = [];
  const records = people.map((p) => { const r = offRecord(p); steps.forEach((s) => { r.steps[s.id] = null; }); r.result = 'Not started (stopped)'; return r; });
  let done = 0, failedPeople = 0;
  for (const [i, p] of people.entries()) {
    if (offBulk.stop) break;
    const rec = records[i];
    rec.startedAt = new Date();
    $('#off-bulk-status').textContent = `${i + 1} of ${people.length}: ${p.displayName} (reading account)`;
    rec.before = await offSnapshot(p.id);
    $('#off-bulk-status').textContent = `${i + 1} of ${people.length}: ${p.displayName}`;
    const row = $(`tr[data-p="${i}"]`, out);
    const problems = [];
    for (const s of steps) {
      const td = $(`[data-s=${s.id}]`, row);
      td.innerHTML = cell('run', 'Running', '<span class="spinner sm"></span>');
      try {
        const msg = await invoke('offboard_step', { id: p.id, step: s.id, options: offOptions(p.displayName) });
        td.innerHTML = cell('ok', msg, icon('check', 'sm'));
        report.push([p.userPrincipalName, p.displayName, s.title, 'success', msg]);
        rec.steps[s.id] = { ok: true, msg };
      } catch (e) {
        td.innerHTML = cell('err', String(e), icon('x', 'sm'));
        problems.push(`${s.short}: ${e}`);
        report.push([p.userPrincipalName, p.displayName, s.title, 'failed', String(e)]);
        rec.steps[s.id] = { ok: false, msg: String(e) };
      }
    }
    $('[data-problems]', row).textContent = problems.join(' · ');
    $('#off-bulk-status').textContent = `${i + 1} of ${people.length}: ${p.displayName} (checking the result)`;
    rec.after = await offSnapshot(p.id);
    rec.result = problems.length ? 'Completed with problems' : 'Completed';
    if (problems.length) failedPeople++;
    done++;
  }
  const skipped = people.slice(done);
  skipped.forEach((p) => steps.forEach((s) => report.push([p.userPrincipalName, p.displayName, s.title, 'not run', 'Stopped before this person'])));
  list.filter((x) => !x.found).forEach((x) => {
    report.push([x.input, '', '', 'not found', x.error || 'Not found']);
    records.push({ ...offRecord({ userPrincipalName: x.input, displayName: '' }), result: 'Not found', steps: {} });
  });
  offBulk.running = false;
  setBusy(false);
  $('[data-stop]', out).remove();
  $('#off-bulk-status').textContent = `${done} of ${people.length} done${skipped.length ? `, ${skipped.length} not started` : ''}${failedPeople ? ` · ${failedPeople} with problems` : ''}`;
  toast(failedPeople ? `Offboarding finished: ${failedPeople} of ${done} had a failed step` : `Offboarded ${done} ${done === 1 ? 'person' : 'people'}`, failedPeople ? 'error' : 'success');
  const exp = $('[data-export]', out);
  exp.classList.remove('hidden');
  exp.addEventListener('click', () => saveOffReport(records, `offboard-report-${people.length}-people-${stamp()}.csv`));
  const log = $('[data-steplog]', out);
  log.classList.remove('hidden');
  log.addEventListener('click', () => saveCsv(`offboard-step-log-${stamp()}.csv`, ['user', 'name', 'step', 'outcome', 'detail'], report.map((r) => r.map((c) => csvCell(c)))));
}

// ------------------------------------------------------------------ sign-in logs
/**
 * Plain-English meaning of common Entra sign-in error codes (AADSTS…).
 * kind: 'fail' = the sign-in failed; 'interrupt' = an expected extra step (MFA prompt,
 * "Stay signed in?") that normally carries on by itself; 'info' = harmless.
 * action: a fix the app can do from here.
 */
const SIGNIN_CODES = {
  50126: { kind: 'fail', title: 'Wrong username or password', fix: "The password (or username) was wrong. If they've forgotten it, reset it. Lots of these from IP addresses you don't recognise usually means someone else is guessing the password.", action: 'reset' },
  50053: { kind: 'fail', title: 'Account temporarily locked', fix: "Smart lockout kicked in after too many wrong passwords, or sign-ins came from an IP address Microsoft knows is malicious. The lock clears by itself after a short wait (it gets longer with repeat lockouts). Self-service password reset also unlocks it. If the attempts aren't from the user, someone else is trying their password." },
  50057: { kind: 'fail', title: 'Sign-in is blocked on the account', fix: 'The account is disabled. Unblock it if they should have access. For accounts synced from AD, enable them in Active Directory.', action: 'unblock' },
  50055: { kind: 'fail', title: 'Password has expired', fix: "Their password is past the tenant's expiry period. Reset it, or have them change it through self-service password reset.", action: 'reset' },
  50144: { kind: 'fail', title: 'Active Directory password expired', fix: 'Their on-premises AD password has expired. Change it in Active Directory (or through self-service reset if password writeback is set up).' },
  50056: { kind: 'fail', title: 'No password set', fix: "The account has no password stored in Entra. Set one with a password reset, or check they're meant to sign in another way (for example passwordless).", action: 'reset' },
  50135: { kind: 'fail', title: 'Password change required because of risk', fix: "Identity Protection wants a secure password change. They can do it through self-service password reset. If they can't, reset the password and dismiss the user's risk.", action: 'reset' },
  50034: { kind: 'fail', title: "Account doesn't exist in this tenant", fix: "No account matches the username they typed. Check for typos or an old email address, or whether the account was deleted. Guests need to sign in to the tenant they were invited to." },
  51004: { kind: 'fail', title: "Account isn't in the directory", fix: "The account they used isn't in this tenant. Check the username, or invite them as a guest." },
  50020: { kind: 'fail', title: "Account isn't a member or guest of this tenant", fix: "They signed in with an account from another organisation that hasn't been invited here, or with a different account than the one that was invited. Invite them as a guest, or ask them to use the invited address." },
  90072: { kind: 'fail', title: 'External account not added to this tenant', fix: 'The account needs to be invited as a guest before it can sign in here.' },
  16003: { kind: 'fail', title: "Account hasn't been added to this tenant", fix: "They're signed in to a personal or other organisation's account that isn't a guest here. Invite them, or have them sign out and use the invited account." },
  50059: { kind: 'fail', title: "Couldn't work out which tenant to use", fix: 'They need to sign in with their full email address, or the app needs the tenant name or ID.' },
  50128: { kind: 'fail', title: 'Invalid domain name', fix: "The domain in the username isn't recognised. Check for a typo in the part after the @." },
  50064: { kind: 'fail', title: 'Credentials couldn\'t be validated', fix: 'Usually a wrong password or a temporary service problem. Ask them to try again; if it keeps happening, reset the password.', action: 'reset' },

  500121: { kind: 'fail', title: 'MFA wasn\'t completed', fix: "The MFA prompt was denied, timed out or wasn't answered. Check they're approving on the right phone and that its time is correct. If they've lost or replaced their phone, reset their MFA so they can register again.", action: 'resetMfa' },
  50158: { kind: 'fail', title: 'External security check failed', fix: 'A third-party MFA provider or other external check wasn\'t completed.' },
  50088: { kind: 'fail', title: 'MFA call or text limit reached', fix: 'Too many MFA phone calls or texts in a short time. Wait a while, or switch them to the Authenticator app.' },
  50087: { kind: 'fail', title: 'Temporary MFA service error', fix: 'A temporary problem with the MFA service. Try again in a few minutes.' },
  50076: { kind: 'interrupt', title: 'Asked for MFA', fix: "Normal: they were asked for MFA because of a policy or the location they signed in from. It's only a problem if there's no successful sign-in straight after; then look for a 500121." },
  50074: { kind: 'interrupt', title: 'Asked for MFA', fix: "Normal: strong authentication was required. It's only a problem if there's no successful sign-in straight after." },
  50079: { kind: 'interrupt', title: 'Asked to register MFA', fix: "They were sent to set up MFA. If they get stuck, check they have a phone they can use and that no policy blocks registration from where they are, or give them a Temporary Access Pass.", action: 'tap' },
  50072: { kind: 'interrupt', title: 'Asked to register MFA', fix: 'They were asked to enrol a second factor. If they never finish, help them register or issue a Temporary Access Pass.', action: 'tap' },
  53004: { kind: 'fail', title: "Can't set up MFA right now", fix: 'MFA registration was blocked, usually because the sign-in looked risky or a Conditional Access policy only allows registration from trusted locations. Check the user\'s risk, or have them register from the office.', action: 'dismissRisk' },

  53000: { kind: 'fail', title: "Device isn't compliant", fix: 'Conditional Access requires a compliant, Intune-managed device. Enrol the device, or check why it\'s non-compliant in Intune.' },
  53001: { kind: 'fail', title: 'Device must be domain-joined', fix: 'Conditional Access requires a hybrid-joined (company) device. They\'re probably on a personal device.' },
  53002: { kind: 'fail', title: 'App not approved', fix: 'Conditional Access only allows approved apps, for example Outlook instead of the phone\'s built-in mail app.' },
  53003: { kind: 'fail', title: 'Blocked by Conditional Access', fix: 'A Conditional Access policy blocked this sign-in. The policy is listed in the details below; common reasons are the country they\'re in, the device platform, or a legacy app.' },
  530032: { kind: 'fail', title: 'Blocked by a security policy', fix: 'A tenant security policy blocked the sign-in, often because of user or sign-in risk. Check the account health and the user\'s risk.', action: 'dismissRisk' },
  53011: { kind: 'fail', title: 'Blocked because of risk in their home tenant', fix: 'Their home organisation flagged the account as risky. They need to sort it out with their own IT team.' },
  50097: { kind: 'interrupt', title: 'Device authentication required', fix: 'The device was asked to prove its identity. Usually carries on by itself.' },
  50129: { kind: 'interrupt', title: 'Device needs to be registered', fix: 'The device must be workplace-joined (registered) to access this.' },
  50155: { kind: 'fail', title: 'Device authentication failed', fix: 'The device record may have been deleted or disabled in Entra. Re-register the device.' },
  135011: { kind: 'fail', title: 'Device is disabled', fix: 'The device used is disabled in Entra. Re-enable it under Devices if it should have access.' },
  1002016: { kind: 'fail', title: 'Outdated TLS version', fix: 'The device or app uses TLS 1.0 or 1.1, which Microsoft no longer accepts. Update the app or operating system.' },

  50105: { kind: 'fail', title: "Not assigned to this app", fix: 'The app requires users to be assigned. Add the user or one of their groups under Enterprise apps → the app → Users and groups.' },
  65001: { kind: 'fail', title: 'App needs consent', fix: "The app hasn't been granted permission. An admin needs to grant consent for it in Enterprise apps." },
  90094: { kind: 'fail', title: 'Admin consent required', fix: 'The app asked for permissions that need an admin to approve.' },
  700016: { kind: 'fail', title: "App doesn't exist in this tenant", fix: "The app ID isn't found here. The app may not be installed, or it's set up for a different tenant." },
  500014: { kind: 'fail', title: 'App is disabled', fix: 'The app is turned off for sign-in. Check Enterprise apps → the app → Properties → Enabled for users to sign in.' },
  500011: { kind: 'fail', title: 'Resource not found in this tenant', fix: 'The service the app is calling isn\'t set up in this tenant. Usually an app configuration problem.' },
  50011: { kind: 'fail', title: 'Redirect URL mismatch', fix: 'The app is misconfigured: its reply URL doesn\'t match its registration. The app owner needs to fix it.' },
  50194: { kind: 'fail', title: "App isn't multi-tenant", fix: "The app is only set up for its own tenant. The app owner needs to change it." },
  7000218: { kind: 'fail', title: 'App needs a secret or certificate', fix: 'The app is set up as confidential but didn\'t send credentials. The app owner needs to allow public client flows or fix its configuration.' },
  50196: { kind: 'fail', title: 'Sign-in loop detected', fix: 'The app sent too many sign-in requests in a row. Usually a misbehaving app; clearing its cache or reinstalling it helps.' },
  50000: { kind: 'fail', title: 'Temporary sign-in service problem', fix: 'A transient problem on Microsoft\'s side. Try again.' },

  50140: { kind: 'info', title: '"Stay signed in?" prompt', fix: 'Harmless: they were asked whether to stay signed in.' },
  50199: { kind: 'info', title: 'Confirmation prompt', fix: 'Harmless: a security confirmation was shown.' },
  16000: { kind: 'info', title: 'Account picker shown', fix: 'Harmless: they were asked to choose an account.' },
  16001: { kind: 'info', title: 'Account picker shown', fix: 'Harmless: they were asked to choose an account.' },
  50058: { kind: 'info', title: 'Silent sign-in found no session', fix: 'Harmless: an app tried to sign in silently and fell back to asking the user.' },
  50125: { kind: 'interrupt', title: 'Interrupted for password reset or registration', fix: 'They were sent to reset their password or register security info.' },
  50133: { kind: 'interrupt', title: 'Session expired after a password change', fix: 'Their password changed, so they have to sign in again.' },
  50173: { kind: 'interrupt', title: 'Fresh sign-in needed', fix: 'Their password changed or sessions were revoked, so apps holding old tokens must sign in again. Normal after a reset.' },
  50132: { kind: 'interrupt', title: 'Session no longer valid', fix: 'The session was revoked or the password changed. They need to sign in again.' },
  70044: { kind: 'interrupt', title: 'Session expired', fix: 'The sign-in session expired. They need to sign in again.' },
  700082: { kind: 'interrupt', title: 'Signed out after inactivity', fix: "The app hadn't been used for a long time, so its sign-in expired. They need to sign in again." },
  50089: { kind: 'interrupt', title: 'Took too long to sign in', fix: 'The sign-in page was left open too long. Try again.' },
  81010: { kind: 'info', title: 'Seamless SSO failed', fix: 'Automatic Windows sign-in didn\'t work (Kerberos ticket expired or invalid), so they were asked for a password instead. Usually harmless.' },
  81012: { kind: 'info', title: 'Seamless SSO used a different account', fix: 'The Windows account signed in to the PC differs from the one they tried to use.' },
};
const SI_KIND = { success: ['success', 'Success'], fail: ['danger', 'Failed'], interrupt: ['info', 'Interrupted'], info: ['', 'Info'] };
const SI_ACTION = { unblock: ['unlock', 'Unblock sign-in'], reset: ['key', 'Reset password'], revoke: ['zap', 'Revoke sessions'], dismissRisk: ['shield', 'Dismiss risk'], resetMfa: ['refresh', 'Reset MFA'], tap: ['zap', 'Temporary Access Pass'] };
const errorUrl = (code) => `https://login.microsoftonline.com/error?code=${encodeURIComponent(code)}`;

function explainCode(code, reason = '') {
  const c = Number(code) || 0;
  if (!c) return { code: 0, kind: 'success', title: 'Signed in', fix: '' };
  const k = SIGNIN_CODES[c];
  if (k) return { code: c, ...k };
  return { code: c, kind: 'fail', title: reason || `Error ${c}`, fix: "This code isn't in the built-in list. Microsoft's error page has the official description.", unknown: true };
}
/** "info" codes (account picker, KMSI) are shown as interruptions in the filter. */
const siKind = (ex) => (ex.kind === 'info' ? 'interrupt' : ex.kind);

function explainCard(ex, { userId = '', reason = '' } = {}) {
  const [cls, label] = SI_KIND[ex.kind] || SI_KIND.fail;
  const act = ex.action && userId && SI_ACTION[ex.action];
  return `<div class="explain ${ex.kind}">
    <h4><span class="chip ${cls}"><span class="d"></span>${label}</span>${esc(ex.title)}${ex.code ? `<span class="mono hint">AADSTS${ex.code}</span>` : ''}</h4>
    ${ex.fix ? `<p>${esc(ex.fix)}</p>` : ''}
    ${reason && reason !== ex.title ? `<p class="hint" style="margin-top:6px">Microsoft says: ${esc(reason)}</p>` : ''}
    ${ex.code || act ? `<div class="acts">
      ${act ? `<button class="btn sm primary" data-si-act="${ex.action}" data-uid="${esc(userId)}">${icon(act[0], 'sm')}${act[1]}</button>` : ''}
      ${ex.code ? `<button class="btn sm ghost" data-open="${esc(errorUrl(ex.code))}">${icon('external', 'sm')}Microsoft's description</button>` : ''}
    </div>` : ''}
  </div>`;
}

const si = { pick: null, days: 7, rows: [], status: 'all', seq: 0, everyone: true, loaded: false, note: null, limit: 0 };

async function loadSignIns() {
  const my = ++si.seq;
  si.loaded = true;
  const u = si.pick.get();
  si.everyone = !u;
  $('#si-summary').innerHTML = '';
  $('#si-table').innerHTML = '<div class="empty"><div class="spinner"></div><p>Loading sign-ins. Microsoft can take a few seconds to search the logs.</p></div>';
  if (u) loadHealth(u); else $('#si-health').innerHTML = '';
  try {
    const res = await invoke('get_sign_ins', {
      query: { userId: u?.id || null, days: si.days, failuresOnly: $('#si-failures').checked, includeNonInteractive: $('#si-background').checked, limit: u ? 500 : 1000 },
    });
    if (my !== si.seq) return;
    si.rows = res.records.map((r) => ({ ...r, ex: explainCode(r.errorCode, r.failureReason) }));
    si.note = res.note;
    si.limit = res.limit;
    drawSummary();
    drawSignIns();
  } catch (e) {
    if (my !== si.seq) return;
    si.rows = [];
    $('#si-table').innerHTML = emptyState('alert', "Couldn't load sign-in logs", String(e));
  }
}

const HEALTH_ORDER = { bad: 0, warn: 1, unknown: 2, ok: 3, info: 4 };
const HEALTH_ICON = { ok: 'check', bad: 'x', warn: 'alert', info: 'info', unknown: 'help' };
async function loadHealth(u) {
  const el = $('#si-health');
  el.innerHTML = '<div class="card card-pad"><div class="picker-msg"><span class="spinner sm"></span>Checking the account…</div></div>';
  try {
    const h = await invoke('sign_in_health', { id: u.id });
    if (si.pick.get()?.id !== u.id) return;
    const checks = [...h.checks].sort((a, b) => HEALTH_ORDER[a.level] - HEALTH_ORDER[b.level]);
    const bad = checks.filter((c) => c.level === 'bad').length;
    const warn = checks.filter((c) => c.level === 'warn').length;
    el.innerHTML = `<div class="card results">
      <div class="results-head"><h3>Account health check</h3>
        ${bad ? `<span class="chip danger"><span class="d"></span>${bad} problem${bad > 1 ? 's' : ''}</span>` : ''}
        ${warn ? `<span class="chip warn"><span class="d"></span>${warn} warning${warn > 1 ? 's' : ''}</span>` : ''}
        ${!bad && !warn ? '<span class="chip success"><span class="d"></span>Nothing wrong with the account</span>' : ''}
        <span class="spacer"></span>
        <button class="btn sm" data-si-act="reset" data-uid="${esc(u.id)}">${icon('key', 'sm')}Reset password</button>
        <button class="btn sm" data-si-act="revoke" data-uid="${esc(u.id)}">${icon('zap', 'sm')}Revoke sessions</button>
        <button class="btn sm" data-si-act="resetMfa" data-uid="${esc(u.id)}">${icon('refresh', 'sm')}Reset MFA</button>
        <button class="btn sm" data-si-act="tap" data-uid="${esc(u.id)}">${icon('zap', 'sm')}Temporary Access Pass</button>
        <button class="btn sm ghost" data-lookup="${esc(u.id)}">${icon('user', 'sm')}Open in lookup</button>
      </div>
      <div class="health-list">${checks.map((c) => `<div class="health-row ${c.level}"><div class="st">${icon(HEALTH_ICON[c.level] || 'info', 'sm')}</div>
        <div class="txt"><b>${esc(c.title)}</b>${c.detail ? `<div>${esc(c.detail)}</div>` : ''}</div>
        ${c.action && SI_ACTION[c.action] && (c.level === 'bad' || c.level === 'warn') ? `<button class="btn sm primary" data-si-act="${c.action}" data-uid="${esc(u.id)}">${icon(SI_ACTION[c.action][0], 'sm')}${SI_ACTION[c.action][1]}</button>` : ''}
      </div>`).join('')}</div></div>`;
  } catch (e) {
    if (si.pick.get()?.id === u.id) el.innerHTML = `<div class="alert error" style="margin:0 0 18px">${icon('alert', 'sm')}<div>Couldn't run the health check: ${esc(e)}</div></div>`;
  }
}

/** Groups failures by error code and spots a few common patterns. */
function drawSummary() {
  const el = $('#si-summary');
  const rows = si.rows;
  if (!rows.length) { el.innerHTML = ''; return; }
  const fails = rows.filter((r) => r.ex.kind === 'fail');
  const ok = rows.filter((r) => r.ex.kind === 'success');
  const byCode = new Map();
  for (const r of fails) {
    const g = byCode.get(r.errorCode) || { ex: r.ex, reason: r.failureReason, count: 0, last: r.time, users: new Set(), ips: new Set(), countries: new Set(), userId: r.userId };
    g.count++;
    g.users.add(r.upn);
    if (r.ip) g.ips.add(r.ip);
    if (r.location) g.countries.add(r.location.split(', ').pop());
    byCode.set(r.errorCode, g);
  }
  const groups = [...byCode.values()].sort((a, b) => b.count - a.count).slice(0, 6);

  const notes = [];
  if (!si.everyone) {
    if (!ok.length && fails.length && !$('#si-failures').checked) notes.push(['warn', `No successful sign-ins in the last ${si.days === 1 ? '24 hours' : si.days + ' days'}, only failures.`]);
    const latest = rows[0];
    if (latest && latest.ex.kind === 'success') notes.push(['ok', `Their most recent attempt (${ago(latest.time)}) succeeded, so the problem may already be fixed or limited to one app or device.`]);
    const pw = byCode.get(50126);
    if (pw && (pw.ips.size >= 4 || pw.countries.size >= 3)) notes.push(['bad', `Wrong-password attempts came from ${pw.ips.size} IP addresses in ${pw.countries.size} countries. That looks like someone else trying their password, not just the user forgetting it.`]);
    const mfa = rows.filter((r) => r.errorCode === 50074 || r.errorCode === 50076).length;
    if (mfa >= 3 && !ok.length) notes.push(['warn', 'They keep getting the MFA prompt without a successful sign-in afterwards, so they\'re probably stuck at the MFA step.']);
  }
  if (si.note) notes.push(['warn', si.note]);
  if (rows.length >= si.limit) notes.push(['info', `Showing the newest ${si.limit} events. Narrow the time range to see further back.`]);

  el.innerHTML = `<div class="card results">
    <div class="results-head"><h3>${si.everyone ? "What's failing across the tenant" : "What's going wrong"}</h3>
      <div class="stat-row"><span class="chip">${rows.length} event${rows.length === 1 ? '' : 's'}</span>
        ${fails.length ? `<span class="chip danger"><span class="d"></span>${fails.length} failed</span>` : ''}
        ${ok.length ? `<span class="chip success"><span class="d"></span>${ok.length} succeeded</span>` : ''}</div></div>
    ${notes.map(([lvl, t]) => `<div class="si-note ${lvl}">${icon(HEALTH_ICON[lvl] || 'info', 'sm')}<span>${esc(t)}</span></div>`).join('')}
    ${groups.length ? groups.map((g) => `<div class="problem">
        <div class="pcount">${g.count}<small>time${g.count > 1 ? 's' : ''}</small></div>
        <div class="txt"><b>${esc(g.ex.title)}</b> <span class="mono hint">AADSTS${g.ex.code}</span>
          <div class="hint">Last ${esc(ago(g.last))}${si.everyone ? ` · ${g.users.size} user${g.users.size > 1 ? 's' : ''}` : ''}${g.ips.size ? ` · ${g.ips.size} IP address${g.ips.size > 1 ? 'es' : ''}` : ''}</div>
          <div class="fix">${esc(g.ex.fix)}</div></div>
        <div class="acts">
          ${!si.everyone && g.ex.action && SI_ACTION[g.ex.action] ? `<button class="btn sm primary" data-si-act="${g.ex.action}" data-uid="${esc(g.userId)}">${icon(SI_ACTION[g.ex.action][0], 'sm')}${SI_ACTION[g.ex.action][1]}</button>` : ''}
          <button class="btn sm ghost" data-filter-code="${g.ex.code}">Show these</button>
        </div></div>`).join('')
      : `<div class="si-note ok">${icon('check', 'sm')}<span>No failed sign-ins in this period.</span></div>`}
  </div>`;
}

function siFiltered() {
  const f = $('#si-filter').value.trim().toLowerCase();
  return si.rows
    .map((r, i) => [r, i])
    .filter(([r]) => (si.status === 'all' || siKind(r.ex) === si.status)
      && (!f || [r.user, r.upn, r.app, r.resource, r.ip, r.location, r.device.os, r.device.browser, r.device.name, r.clientApp, r.errorCode, r.failureReason, r.ex.title]
        .some((v) => String(v ?? '').toLowerCase().includes(f))));
}

const CA_CHIP = { success: ['success', 'Passed'], failure: ['danger', 'Blocked'], notApplied: ['', 'None applied'] };
function drawSignIns() {
  const el = $('#si-table');
  if (!si.rows.length) {
    el.innerHTML = emptyState('activity', 'No sign-ins found', si.everyone
      ? 'Nothing matched in this period.'
      : "No attempts were recorded in this period. If they say they tried, check they're typing the right username, or include background sign-ins.");
    return;
  }
  const rows = siFiltered();
  const shown = rows.slice(0, 1000);
  el.innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 200px)"><table class="clickable"><thead><tr>
    <th>When</th>${si.everyone ? '<th>User</th>' : ''}<th>Result</th><th>App</th><th>What happened</th><th>Location / IP</th><th>Device</th><th>Conditional Access</th></tr></thead><tbody>
    ${shown.map(([r, i]) => {
      const [kc, kl] = SI_KIND[r.ex.kind] || SI_KIND.fail;
      const ca = CA_CHIP[r.ca] || ['', r.ca || '—'];
      const dev = [r.device.os, r.device.browser].filter(Boolean).join(' · ');
      return `<tr data-i="${i}">
        <td style="white-space:nowrap">${esc(fmtDate(r.time))}<div class="sub">${esc(ago(r.time))}${r.interactive ? '' : ' · background'}</div></td>
        ${si.everyone ? `<td>${esc(r.user)}<div class="sub">${esc(r.upn)}</div></td>` : ''}
        <td><span class="chip ${kc}"><span class="d"></span>${kl}</span></td>
        <td>${esc(r.app)}${r.resource && r.resource !== r.app ? `<div class="sub">${esc(r.resource)}</div>` : ''}</td>
        <td>${r.ex.kind === 'success'
          ? `Signed in${r.authRequirement === 'multiFactorAuthentication' ? '<div class="sub">with MFA</div>' : ''}`
          : `<b>${esc(r.ex.title)}</b><div class="sub mono">${r.errorCode}</div>`}</td>
        <td>${esc(r.location || '—')}<div class="sub mono">${esc(r.ip)}</div></td>
        <td>${esc(dev || '—')}<div class="sub">${r.device.compliant === true ? 'Compliant' : r.device.managed === true ? 'Managed' : r.device.name ? esc(r.device.name) : ''}</div></td>
        <td>${ca[1] === '—' ? '<span class="sub">—</span>' : `<span class="chip ${ca[0]}">${esc(ca[1])}</span>`}</td></tr>`;
    }).join('')}
    </tbody></table></div>
    ${rows.length > shown.length ? `<div class="hint" style="padding:12px 16px">Showing ${shown.length} of ${rows.length}. Export to see everything.</div>` : ''}
    ${!rows.length ? '<div class="hint" style="padding:16px">No sign-ins match the filter.</div>' : ''}`;
}

const yesNo = (v) => (v === true ? 'Yes' : v === false ? 'No' : '');
function ticketText(r) {
  return [
    `Sign-in ${r.ex.kind === 'success' ? 'succeeded' : 'problem'}: ${r.user} (${r.upn})`,
    `Time: ${fmtDate(r.time)} (${r.time})`,
    `App: ${r.app}${r.resource ? ' → ' + r.resource : ''}`,
    `Result: ${r.errorCode ? `AADSTS${r.errorCode} - ${r.ex.title}` : 'Success'}`,
    r.failureReason ? `Microsoft's reason: ${r.failureReason}` : '',
    r.ex.fix ? `Likely fix: ${r.ex.fix}` : '',
    `IP / location: ${r.ip} ${r.location ? '(' + r.location + ')' : ''}`,
    `Device: ${[r.device.os, r.device.browser, r.device.name].filter(Boolean).join(', ')}`,
    `Conditional Access: ${r.ca}${r.policies.filter((p) => p.result === 'failure').map((p) => ` - blocked by "${p.name}"`).join('')}`,
    `Correlation ID: ${r.correlationId}`,
    `Request ID: ${r.id}`,
  ].filter(Boolean).join('\n');
}

const POLICY_CHIP = { success: ['success', 'Applied'], failure: ['danger', 'Blocked'], reportOnlySuccess: ['info', 'Report-only: pass'], reportOnlyFailure: ['warn', 'Report-only: would block'], reportOnlyInterrupted: ['info', 'Report-only: interrupted'], notApplied: ['', 'Not applied'] };
function signInDetail(r) {
  const applied = r.policies.filter((p) => p.result && p.result !== 'notEnabled' && p.result !== 'notApplied');
  const notApplied = r.policies.filter((p) => p.result === 'notApplied').length;
  const risky = r.risk.level && r.risk.level !== 'none' && r.risk.level !== 'hidden';
  const grants = (p) => [...(p.grant || []), ...(p.session || [])].filter(Boolean).join(', ');
  openModal({
    title: `Sign-in ${fmtDate(r.time)}`,
    wide: true,
    body: `<div class="stack si-detail">
      ${explainCard(r.ex, { userId: r.userId, reason: r.failureReason })}
      <div class="section"><h4>Sign-in</h4>${kvGrid([
        ['User', `${esc(r.user)}<div class="hint">${esc(r.upn)}</div>`, true], ['App', r.app], ['Resource', r.resource !== r.app ? r.resource : ''],
        ['Client', r.clientApp], ['Type', r.interactive ? 'Interactive (the user signed in)' : 'Background (an app refreshed its sign-in)'],
        ['MFA', r.authRequirement === 'multiFactorAuthentication' ? 'Required' : r.authRequirement === 'singleFactorAuthentication' ? 'Not required' : ''],
        ['IP address', `<span class="mono">${esc(r.ip)}</span>`, true], ['Location', r.location],
        ['Additional details', r.additionalDetails],
      ])}</div>
      <div class="section"><h4>Device</h4>${kvGrid([
        ['Name', r.device.name], ['Operating system', r.device.os], ['Browser', r.device.browser],
        ['Join type', r.device.trustType], ['Compliant', yesNo(r.device.compliant)], ['Managed', yesNo(r.device.managed)],
      ])}</div>
      ${r.authDetails.length ? `<div class="section"><h4>Authentication steps</h4><div class="policy-list">${r.authDetails.map((a) => `<div class="policy-row">
        <span class="chip ${a.succeeded === true ? 'success' : a.succeeded === false ? 'danger' : ''}">${a.succeeded === true ? 'OK' : a.succeeded === false ? 'Failed' : '—'}</span>
        <div><b>${esc(a.method || 'Unknown method')}</b><div class="hint">${esc(a.detail)}</div></div></div>`).join('')}</div></div>` : ''}
      ${risky ? `<div class="section"><h4>${icon('shield', 'sm')}Risk</h4>${kvGrid([['Risk during sign-in', r.risk.level], ['State', r.risk.state], ['Detail', r.risk.detail !== 'none' ? r.risk.detail : '']])}</div>` : ''}
      <div class="section"><h4>Conditional Access <span class="count">${applied.length}</span></h4>
        ${applied.length ? `<div class="policy-list">${applied.map((p) => {
          const [c, l] = POLICY_CHIP[p.result] || ['', p.result];
          return `<div class="policy-row"><span class="chip ${c}">${esc(l)}</span><div><b>${esc(p.name)}</b>${grants(p) ? `<div class="hint">Requires: ${esc(grants(p))}</div>` : ''}</div></div>`;
        }).join('')}</div>` : '<span class="hint">No policies applied to this sign-in.</span>'}
        ${notApplied ? `<div class="hint" style="margin-top:8px">${notApplied} other polic${notApplied > 1 ? 'ies' : 'y'} didn't apply.</div>` : ''}</div>
      <div class="section"><h4>IDs for Microsoft support</h4>${kvGrid([
        ['Correlation ID', copyCell(r.correlationId), true], ['Request ID', copyCell(r.id), true],
      ])}</div>
    </div>`,
    actions: [
      { label: 'Copy JSON', value: () => { copy(JSON.stringify(r.raw, null, 2)); return undefined; } },
      { label: 'Copy for ticket', value: () => { copy(ticketText(r), 'Summary copied'); return undefined; } },
      { label: 'Close', kind: 'primary', value: null },
    ],
    onMount: (m) => m.addEventListener('click', (e) => {
      const t = e.target.closest('[data-copy],[data-open],[data-si-act]');
      if (!t) return;
      if (t.dataset.copy) copy(t.dataset.copy);
      else if (t.dataset.open) invoke('open_url', { url: t.dataset.open }).catch((err) => toast(String(err), 'error'));
      else if (t.dataset.siAct) siAction(t.dataset.siAct, t.dataset.uid);
    }),
  });
}

async function siAction(act, id) {
  if (!id) return;
  try {
    const u = await invoke('get_user_details', { id }).then((d) => d.user);
    const name = esc(u.displayName);
    if (act === 'unblock') {
      await invoke('set_account_enabled', { id, enabled: true });
      toast(`Unblocked ${u.displayName}`, 'success', { undo: () => invoke('set_account_enabled', { id, enabled: false }) });
    } else if (act === 'reset') {
      await resetPasswordModal(u);
    } else if (act === 'revoke') {
      if (!(await confirmModal({ title: 'Revoke all sessions?', body: `Signs <b>${name}</b> out of every app and device. Useful after a password reset so devices stop using the old one.`, confirm: 'Revoke sessions', danger: true }))) return;
      await invoke('revoke_sessions', { id });
      toast(`Revoked sessions for ${u.displayName}`, 'success');
    } else if (act === 'dismissRisk') {
      if (!(await confirmModal({ title: 'Dismiss user risk?', body: `Clears the Identity Protection risk on <b>${name}</b>, so risk-based policies stop blocking them. Only do this once you're sure the account is safe, for example after resetting the password.`, confirm: 'Dismiss risk', danger: true }))) return;
      await invoke('dismiss_user_risk', { id });
      toast(`Dismissed risk for ${u.displayName}`, 'success');
    } else if (act === 'resetMfa' || act === 'tap') {
      return mfaAction(act === 'resetMfa' ? 'reset' : 'tap', u); // reloads the health check itself
    } else return;
    if (si.pick.get()?.id === id) loadHealth(si.pick.get());
  } catch (e) {
    toast(String(e), 'error');
  }
}

function decodeError() {
  const raw = $('#si-code').value.trim();
  const out = $('#si-code-out');
  if (!raw) { out.innerHTML = ''; return; }
  const m = raw.match(/(?:AADSTS)?\s*(\d{4,7})/i);
  if (!m) { out.innerHTML = '<span class="hint">Couldn\'t find an error number in that. Codes look like AADSTS50126.</span>'; return; }
  out.innerHTML = explainCard(explainCode(m[1]));
}

function exportSignIns() {
  if (!si.rows.length) return toast('Load some sign-ins first', 'error');
  const rows = siFiltered().map(([r]) => r);
  saveCsv(`sign-ins-${si.everyone ? 'tenant' : slug(rows[0]?.upn || si.pick.get()?.userPrincipalName)}-${stamp()}.csv`,
    ['time', 'user', 'userPrincipalName', 'app', 'resource', 'result', 'errorCode', 'problem', 'failureReason', 'ipAddress', 'location', 'operatingSystem', 'browser', 'clientApp', 'interactive', 'conditionalAccess', 'blockingPolicies', 'correlationId', 'requestId'],
    rows.map((r) => [r.time, r.user, r.upn, r.app, r.resource, SI_KIND[r.ex.kind]?.[1] || r.ex.kind, r.errorCode, r.errorCode ? r.ex.title : '', r.failureReason, r.ip, r.location,
      r.device.os, r.device.browser, r.clientApp, r.interactive, r.ca, r.policies.filter((p) => p.result === 'failure').map((p) => p.name).join('; '), r.correlationId, r.id].map((v) => csvCell(v))));
}

function initSignIns() {
  si.pick = userPicker($('#si-picker'), {
    onChange: (u) => {
      $('#si-picker-hint').classList.toggle('hidden', !!u);
      if (!u) $('#si-failures').checked = true;
      loadSignIns();
    },
  });
  $('#si-failures').checked = true;
  $('#si-range').addEventListener('click', (e) => {
    const b = e.target.closest('[data-d]');
    if (!b) return;
    si.days = +b.dataset.d;
    $$('#si-range button').forEach((x) => x.classList.toggle('active', x === b));
    loadSignIns();
  });
  $('#si-failures').addEventListener('change', loadSignIns);
  $('#si-background').addEventListener('change', loadSignIns);
  $('#si-refresh').addEventListener('click', loadSignIns);
  $('#si-export').addEventListener('click', exportSignIns);
  $('#si-filter').addEventListener('input', drawSignIns);
  $('#si-status').addEventListener('click', (e) => {
    const b = e.target.closest('[data-f]');
    if (!b) return;
    si.status = b.dataset.f;
    $$('#si-status button').forEach((x) => x.classList.toggle('active', x === b));
    drawSignIns();
  });
  $('#si-code-go').addEventListener('click', decodeError);
  $('#si-code').addEventListener('keydown', (e) => { if (e.key === 'Enter') decodeError(); });
  $('#si-table').addEventListener('click', (e) => {
    const tr = e.target.closest('tr[data-i]');
    if (tr) signInDetail(si.rows[+tr.dataset.i]);
  });
  $('#view-signins').addEventListener('click', (e) => {
    const t = e.target.closest('[data-si-act],[data-lookup],[data-open],[data-filter-code]');
    if (!t || t.closest('#si-table')) return;
    if (t.dataset.siAct) siAction(t.dataset.siAct, t.dataset.uid);
    else if (t.dataset.lookup) { showView('lookup'); selectUser(t.dataset.lookup); }
    else if (t.dataset.open) invoke('open_url', { url: t.dataset.open }).catch((err) => toast(String(err), 'error'));
    else if (t.dataset.filterCode) {
      $('#si-filter').value = t.dataset.filterCode;
      si.status = 'all';
      $$('#si-status button').forEach((x) => x.classList.toggle('active', x.dataset.f === 'all'));
      drawSignIns();
      $('#si-table').scrollIntoView({ behavior: 'smooth', block: 'start' });
    }
  });
}

// ------------------------------------------------------------------ activity log
let auditRows = [], auditOutcome = 'all';
async function loadAudit() {
  try {
    auditRows = await invoke('read_audit', { limit: 5000 });
  } catch (e) {
    auditRows = [];
    toast(String(e), 'error');
  }
  drawAudit();
}
function auditFiltered() {
  const f = $('#audit-filter').value.trim().toLowerCase();
  return auditRows.filter((r) => (auditOutcome === 'all' || r.outcome === auditOutcome)
    && (!f || [r.tenant, r.actor, r.action, r.target, r.detail].some((v) => String(v || '').toLowerCase().includes(f))));
}
function drawAudit() {
  const rows = auditFiltered();
  const el = $('#audit-table');
  if (!auditRows.length) {
    el.innerHTML = emptyState('list', 'Nothing logged yet', 'Changes you make with Tenant Toolkit (in any tenant) are recorded here.');
    return;
  }
  const shown = rows.slice(0, 1000);
  el.innerHTML = `<div class="table-wrap" style="max-height:calc(100vh - 260px)"><table><thead><tr>
    <th>When</th><th>Outcome</th><th>Action</th><th>Target</th><th>Tenant</th><th>Admin</th><th>Details</th></tr></thead><tbody>
    ${shown.map((r) => `<tr><td style="white-space:nowrap">${esc(fmtDate(r.time))}<div class="sub">${esc(ago(r.time))}</div></td>
      <td><span class="chip ${r.outcome === 'success' ? 'success' : 'failed'}"><span class="d"></span>${r.outcome === 'success' ? 'Done' : 'Failed'}</span></td>
      <td>${esc(r.action)}</td><td class="mono">${esc(r.target)}</td><td>${esc(r.tenant)}</td><td class="sub">${esc(r.actor)}</td>
      <td class="msg">${esc(r.detail)}</td></tr>`).join('')}
    </tbody></table></div>
    ${rows.length > shown.length ? `<div class="hint" style="padding:12px 16px">Showing the latest ${shown.length} of ${rows.length}. Export to see everything.</div>` : ''}
    ${!rows.length ? '<div class="hint" style="padding:16px">No entries match the filter.</div>' : ''}`;
}

// ------------------------------------------------------------------ wiring
async function init() {
  hydrateIcons();
  try {
    app.settings = await invoke('get_settings');
  } catch {
    app.settings = {};
  }
  applyTheme(app.settings.theme || 'dark');
  document.body.classList.toggle('compact', !!app.settings.compact);
  document.addEventListener('click', (e) => {
    const b = e.target.closest('[data-saved]');
    if (b) openSaved(b.dataset.saved, b.hasAttribute('data-reveal'));
  });
  invoke('app_version').then((v) => $$('.app-version').forEach((el) => (el.textContent = `v${v}`))).catch(() => {});
  $('#login-account').value = app.settings.lastAccount || '';
  $('#login-tenant').value = app.settings.tenant || '';
  $('#login-client').value = app.settings.clientId || '';
  $('#login-client').placeholder = await invoke('default_client_id');
  $('#invite-redirect').value = app.settings.inviteRedirectUrl || '';
  if (app.settings.clientId) $('#login-form details').open = true;

  listen('progress', (e) => onProgress(e.payload));
  listen('exchange-auth', (e) => { if (e.payload?.pending) toast('Approve the Exchange Online sign-in in your browser', 'info'); });
  listen('sharepoint-auth', (e) => { if (e.payload?.pending) toast('Approve the SharePoint Online sign-in in your browser', 'info'); });
  listen('azure-auth', (e) => { if (e.payload?.pending) toast('Approve the Azure sign-in in your browser', 'info'); });
  listen('exchange-queue', () => loadExchangeQueue());
  listen('exchange-followup', (e) => {
    const p = e.payload || {};
    if (p.failed?.length) toast(`${p.user}: ${p.done?.length ? `${p.done.length} Exchange change${p.done.length > 1 ? 's' : ''} done, but ` : ''}${p.failed.join('; ')}`, 'error');
    else if (p.done?.length) toast(`${p.user}: ${p.done.join(', ')}`, 'success');
  });

  // login
  $('#login-form').addEventListener('submit', doLogin);
  $('#login-cancel').addEventListener('click', () => invoke('cancel_login'));
  $('#login-other').addEventListener('click', () => { showForm = true; renderLoginPanels(); $('#login-account').focus(); });
  $('#login-back').addEventListener('click', () => {
    if (app.adding && app.session) {
      $('#login').classList.add('hidden');
      $('#app').classList.remove('hidden');
      app.adding = false;
    } else {
      showForm = false;
      renderLoginPanels();
    }
  });
  $('#profile-list').addEventListener('click', async (e) => {
    const rm = e.target.closest('[data-remove]');
    if (rm) {
      e.stopPropagation();
      const p = app.profiles.find((x) => x.id === rm.dataset.remove);
      if (!(await confirmModal({ title: 'Forget this account?', body: `Removes <b>${esc(p?.account)}</b> (${esc(p?.tenantName)}) and its saved sign-in from this device.`, confirm: 'Forget', danger: true }))) return;
      await invoke('remove_profile', { profileId: rm.dataset.remove });
      showLogin({ adding: app.adding });
      return;
    }
    const item = e.target.closest('[data-profile]');
    if (item) loginWithProfile(item.dataset.profile);
  });

  // shell
  $$('.nav-item').forEach((b) => b.addEventListener('click', () => showView(b.dataset.view)));
  $('#theme-btn').addEventListener('click', () => {
    const t = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    applyTheme(t);
    invoke('set_theme', { theme: t });
  });
  $('#logout-btn').addEventListener('click', async () => {
    if (!(await confirmModal({ title: 'Sign out?', body: `Signs out of <b>${esc(app.session?.tenantName)}</b> and forgets the saved sign-in on this device. Other tenants stay signed in.`, confirm: 'Sign out' }))) return;
    await invoke('logout');
    location.reload();
  });
  $('#account-btn').addEventListener('click', (e) => { e.stopPropagation(); toggleAccountMenu(); });
  $('#notes-btn').addEventListener('click', (e) => { e.stopPropagation(); toggleNotes(); });
  $('#notes-panel').addEventListener('click', (e) => {
    e.stopPropagation();
    if (e.target.closest('[data-notes-clear]')) { notes.items = []; localStorage.removeItem('tt-notes'); drawNotes(); }
  });
  document.addEventListener('click', () => { if (!$('#notes-panel').classList.contains('hidden')) toggleNotes(false); });
  drawNotes();
  $('#account-menu').addEventListener('click', (e) => {
    e.stopPropagation();
    const sw = e.target.closest('[data-switch]');
    if (sw) return switchTo(sw.dataset.switch);
    if (e.target.closest('[data-add]')) { toggleAccountMenu(false); showLogin({ adding: true }); }
  });
  document.addEventListener('click', () => $('#account-menu').classList.add('hidden'));

  // lookup (the list loads once signed in)
  const q = $('#lookup-q');
  q.addEventListener('input', () => {
    clearTimeout(lookup.timer);
    const v = q.value.trim();
    if (lookup.all) { lookup.timer = setTimeout(() => showUserList(), 80); return; }
    if (v.length < 2) return;
    lookup.timer = setTimeout(() => runLookup(v), 400);
  });
  q.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter') return;
    clearTimeout(lookup.timer);
    const v = q.value.trim();
    if (!v) return lookup.all && showUserList();
    // With the full list loaded, Enter opens the first match, or asks Graph (object ID, alias) when nothing matches.
    const first = lookup.all && $('#lookup-results [data-id]');
    if (first) selectUser(first.dataset.id);
    else runLookup(v);
  });
  $('#lookup-results').addEventListener('click', (e) => {
    const pick = e.target.closest('[data-pick]');
    if (pick) {
      const u = lookup.lastRows.find((x) => x.id === pick.dataset.pick) || lookup.all?.find((x) => x.id === pick.dataset.pick);
      if (pick.checked && u) lookup.selected.set(u.id, u); else lookup.selected.delete(pick.dataset.pick);
      refreshSel();
      return;
    }
    const pickAll = e.target.closest('[data-pickall]');
    if (pickAll) {
      lookup.lastRows.forEach((u) => (pickAll.checked ? lookup.selected.set(u.id, u) : lookup.selected.delete(u.id)));
      refreshSel();
      return;
    }
    const act = e.target.closest('[data-selact]');
    if (act) { selAction(act.dataset.selact); return; }
    const f = e.target.closest('[data-filter]');
    if (f) { lookup.filter = f.dataset.filter; showUserList(); return; }
    if (e.target.closest('[data-more]')) { showUserList({ more: true }); return; }
    if (e.target.closest('[data-reload]')) { lookup.all = null; lookup.loading = null; lookupEmpty(); return; }
    if (e.target.closest('[data-density]')) { setCompact(!document.body.classList.contains('compact')); showUserList({ keep: true }); return; }
    const r = e.target.closest('[data-id]');
    if (r) selectUser(r.dataset.id);
  });
  $('#lookup-detail').addEventListener('click', (e) => {
    const t = e.target.closest('[data-copy],[data-open],[data-user],[data-act]');
    if (!t) return;
    if (t.dataset.copy) copy(t.dataset.copy);
    else if (t.dataset.open) invoke('open_url', { url: t.dataset.open }).catch((err) => toast(String(err), 'error'));
    else if (t.dataset.user) selectUser(t.dataset.user);
    else if (t.dataset.act) userAction(t.dataset.act);
  });
  $('#lookup-detail').addEventListener('click', (e) => {
    const t = e.target.closest('[data-mfa]');
    if (t && lookup.detail) mfaAction(t.dataset.mfa, lookup.detail.user, t.dataset);
    const dev = e.target.closest('[data-device]');
    if (dev) openDevice(dev.dataset.device);
    if (!lookup.detail) return;
    const u = lookup.detail.user;
    const refresh = () => selectUser(u.id, { keepScroll: true });
    const mb = e.target.closest('[data-mbx]');
    if (mb) return mailboxModal(u.userPrincipalName, u.displayName, mb.dataset.mbx);
    const hub = e.target.closest('[data-hub]');
    if (hub) return userShortcut(hub.dataset.hub, u);
    const tr = e.target.closest('[data-trace]');
    if (tr) return openTrace({ recipient: tr.dataset.trace });
    const rm = e.target.closest('[data-gremove]');
    if (rm) return removeFromGroup(rm.dataset.gremove, rm.dataset.gname, u.id, u.displayName, refresh);
    if (e.target.closest('[data-gadd]')) return addToGroupModal(u.id, u.displayName, refresh);
    const g = e.target.closest('[data-group]');
    if (g) return groupModal(g.dataset.group, refresh);
    const aa = e.target.closest('[data-app-act]');
    if (aa) {
      const a = aa.dataset.appAct;
      if (a === 'assign') return assignAppModal(u);
      if (a === 'intune') return intuneInstallModal({ kind: 'user', id: u.id, name: u.displayName, refresh });
      if (a === 'remove') return removeAppAccess(u, aa.dataset.aid, aa.dataset.aname);
    }
  });
  $('#lookup-detail').addEventListener('input', (e) => {
    if (!e.target.matches('[data-group-filter]')) return;
    const f = e.target.value.trim().toLowerCase();
    $$('.group-row', $('#lookup-detail')).forEach((r) => r.classList.toggle('hidden', f && !r.dataset.name.includes(f)));
  });

  // sign-in logs
  initSignIns();

  // devices, overview, recycle bin
  initDevices();
  initOverview();
  initReports();
  initRespond();
  initCaSwitch();
  $$('[data-ticket]').forEach((b) => b.addEventListener('click', changesModal));
  initRecycle();
  initTrace();
  initShared();
  initDls();
  initQuarantine();
  initIntune();
  initIntuneApps();
  initEntraAudit();
  initUpdates();

  // add to group
  groupPick = groupPicker($('#group-picker'));
  $('#group-users').addEventListener('input', updateGroupCount);
  $('#group-import').addEventListener('click', () => importUsersCsv($('#group-users'), updateGroupCount));
  $('#group-clear').addEventListener('click', () => { $('#group-users').value = ''; updateGroupCount(); $('#group-results').innerHTML = ''; });
  $('#group-mode').addEventListener('click', (e) => { const b = e.target.closest('[data-mode]'); if (b) setGroupMode(b.dataset.mode); });
  $('#group-validate').addEventListener('click', () => runGroup(true));
  $('#group-run').addEventListener('click', () => runGroup(false));

  // invite
  inviteGroupPick = groupPicker($('#invite-group-picker'));
  $('#invite-list').addEventListener('input', updateInviteCount);
  $('#invite-import').addEventListener('click', importInviteCsv);
  $('#invite-template').addEventListener('click', () => saveCsv('guest-invite-template.csv', ['email', 'displayName'], [['alex@fabrikam.com', 'Alex Wilber'], ['megan@northwind.com', 'Megan Bowen']]));
  $('#invite-clear').addEventListener('click', () => { $('#invite-list').value = ''; updateInviteCount(); $('#invite-results').innerHTML = ''; });
  $('#invite-send').addEventListener('change', (e) => $('#invite-msg-wrap').classList.toggle('hidden', !e.target.checked));
  $('#invite-validate').addEventListener('click', () => runInvite(true));
  $('#invite-run').addEventListener('click', () => runInvite(false));

  // create: mode
  $('#create-mode').addEventListener('click', (e) => {
    const b = e.target.closest('[data-mode]');
    if (!b) return;
    $$('#create-mode button').forEach((x) => x.classList.toggle('active', x === b));
    $('#create-single').classList.toggle('hidden', b.dataset.mode !== 'single');
    $('#create-bulk').classList.toggle('hidden', b.dataset.mode !== 'bulk');
  });

  // create: single
  copyPick = copyPicker($('#copy-picker'));
  $('#copy-summary').addEventListener('change', (e) => {
    if (e.target.matches('[data-cg]')) copyGroups[+e.target.dataset.cg].include = e.target.checked;
  });
  singleGroups = multiGroupPicker($('#single-groups'), { onChange: updateSingleSummary });
  singleShared = sharedMailboxPicker($('#single-shared'), { onChange: updateSingleSummary });
  for (const ev of ['input', 'change']) $('#view-create').addEventListener(ev, () => setTimeout(updateSingleSummary));
  singleSkus = skuList($('#single-skus'), { compact: true });
  app.skuLists.push(singleSkus);
  fval('givenName').addEventListener('input', autoFill);
  fval('surname').addEventListener('input', autoFill);
  fval('displayName').addEventListener('input', (e) => (e.target.dataset.touched = e.target.value ? '1' : ''));
  fval('alias').addEventListener('input', (e) => (e.target.dataset.touched = e.target.value ? '1' : ''));
  form().addEventListener('submit', (e) => e.preventDefault());
  $('#single-pw-show').addEventListener('click', () => {
    const p = fval('password');
    p.type = p.type === 'password' ? 'text' : 'password';
  });
  $('#single-pw-gen').addEventListener('click', async () => {
    fval('password').value = await invoke('generate_password');
    fval('password').type = 'text';
  });
  $('#single-tap').addEventListener('change', (e) => $('#single-tap-life').classList.toggle('hidden', !e.target.checked));
  $('#single-reset').addEventListener('click', resetSingle);
  $('#single-validate').addEventListener('click', () => runSingle(true));
  $('#single-run').addEventListener('click', () => runSingle(false));
  $('#single-result').addEventListener('click', (e) => {
    const t = e.target.closest('[data-copy],[data-lookup],[data-another]');
    if (!t) return;
    if (t.dataset.copy) copy(t.dataset.copy);
    else if (t.dataset.lookup) {
      showView('lookup');
      selectUser(t.dataset.lookup);
    } else resetSingle();
  });

  // create: bulk
  bulkGroups = multiGroupPicker($('#bulk-groups'));
  bulkShared = sharedMailboxPicker($('#bulk-shared'));
  $('#exq-panel').addEventListener('click', (e) => {
    const r = e.target.closest('[data-exq-retry]');
    if (r) return retryExchange(r.dataset.exqRetry ? [r.dataset.exqRetry] : []);
    const d = e.target.closest('[data-exq-dismiss]');
    if (d) return dismissExchange([d.dataset.exqDismiss], !exq.rows.find((x) => x.id === d.dataset.exqDismiss)?.failed);
    if (e.target.closest('[data-exq-clear]')) dismissExchange(exq.rows.filter((x) => x.failed).map((x) => x.id), false);
  });
  $('#msp-run').addEventListener('click', runMsp);
  $('#msp-export').addEventListener('click', exportMsp);
  $('#msp-table').addEventListener('click', (e) => {
    const o = e.target.closest('[data-msp-open]');
    if (o) { e.stopPropagation(); return switchTo(o.dataset.mspOpen); }
    const s = e.target.closest('[data-msp-sort]');
    if (s) {
      const key = s.dataset.mspSort;
      // Numbers start worst-first; names start A to Z.
      msp.sort = msp.sort.key === key ? { key, dir: -msp.sort.dir } : { key, dir: key === 'tenantName' ? 1 : key === 'score' ? 1 : -1 };
      return drawMsp();
    }
    const row = e.target.closest('[data-msp-row]');
    if (!row) return;
    const id = row.dataset.mspRow;
    if (msp.open.has(id)) msp.open.delete(id); else msp.open.add(id);
    drawMsp();
  });
  bulkSkus = skuList($('#bulk-skus'), { compact: true });
  app.skuLists.push(bulkSkus);
  const drop = $('#bulk-drop');
  drop.addEventListener('click', async () => {
    const f = await pickFile();
    if (f) loadBulkCsv(f.name, f.text);
  });
  drop.addEventListener('dragover', (e) => { e.preventDefault(); drop.classList.add('over'); });
  drop.addEventListener('dragleave', () => drop.classList.remove('over'));
  drop.addEventListener('drop', async (e) => {
    e.preventDefault();
    drop.classList.remove('over');
    const f = e.dataTransfer.files[0];
    if (f) loadBulkCsv(f.name, await f.text());
  });
  $('#bulk-template').addEventListener('click', bulkTemplate);
  ['#bulk-domain', '#bulk-usage', '#bulk-force'].forEach((s) => $(s).addEventListener('change', renderBulkPreview));
  $('#bulk-validate').addEventListener('click', () => runBulk(true));
  $('#bulk-run').addEventListener('click', () => runBulk(false));

  // licences
  licSkus = skuList($('#lic-skus'));
  app.skuLists.push(licSkus);
  $('#lic-mode').addEventListener('click', (e) => {
    const b = e.target.closest('[data-mode]');
    if (!b) return;
    licMode = b.dataset.mode;
    $$('#lic-mode button').forEach((x) => x.classList.toggle('active', x === b));
    $('#lic-run span').textContent = licMode === 'add' ? 'Assign licences' : 'Remove licences';
    $('#lic-run').classList.toggle('primary', licMode === 'add');
    $('#lic-run').classList.toggle('danger', licMode === 'remove');
  });
  $('#lic-users').addEventListener('input', updateLicCount);
  $('#lic-import').addEventListener('click', () => importUsersCsv($('#lic-users'), updateLicCount));
  $('#lic-clear').addEventListener('click', () => { $('#lic-users').value = ''; updateLicCount(); $('#lic-results').innerHTML = ''; });
  $('#lic-refresh').addEventListener('click', async () => { await loadSkus(); toast('Licence counts refreshed', 'success'); });
  $('#lic-validate').addEventListener('click', () => runLicenses(true));
  $('#lic-run').addEventListener('click', () => runLicenses(false));

  // offboarding
  offPick = userPicker($('#off-picker'), { onChange: onOffUser });
  renderOffSteps();
  $('#off-steps').addEventListener('change', syncOoo);
  offDelPick = userPicker($('#off-del-who'), { placeholder: 'Who gets access…' });
  $('#off-delegate').addEventListener('change', syncOffDelegate);
  $('#off-run').addEventListener('click', runOffboard);
  $('#off-mode').addEventListener('click', (e) => { const b = e.target.closest('[data-mode]'); if (b && !offBulk.running) setOffMode(b.dataset.mode); });
  $('#off-list').addEventListener('input', updateOffCount);
  $('#off-import').addEventListener('click', () => importUsersCsv($('#off-list'), updateOffCount));
  $('#off-clear').addEventListener('click', () => { $('#off-list').value = ''; offBulk.checked = null; $('#off-checked').innerHTML = ''; updateOffCount(); });
  $('#off-check').addEventListener('click', checkOffList);

  // activity log
  $('#audit-filter').addEventListener('input', drawAudit);
  $('#audit-outcome').addEventListener('click', (e) => {
    const b = e.target.closest('[data-f]');
    if (!b) return;
    auditOutcome = b.dataset.f;
    $$('#audit-outcome button').forEach((x) => x.classList.toggle('active', x === b));
    drawAudit();
  });
  $('#audit-refresh').addEventListener('click', loadAudit);
  $('#audit-folder').addEventListener('click', () => invoke('open_audit_folder').catch((e) => toast(String(e), 'error')));
  $('#audit-export').addEventListener('click', () => {
    const rows = auditFiltered();
    saveCsv(`tenant-toolkit-activity-${stamp()}.csv`, ['time', 'tenant', 'tenantId', 'actor', 'action', 'target', 'outcome', 'detail'],
      rows.map((r) => ['time', 'tenant', 'tenantId', 'actor', 'action', 'target', 'outcome', 'detail'].map((k) => csvCell(r[k]))));
  });

  // Stop the webview navigating away if a file is dropped outside the drop zone.
  window.addEventListener('dragover', (e) => e.preventDefault());
  window.addEventListener('drop', (e) => e.preventDefault());

  // ---- start: resume an open session (after a reload), else restore the saved sign-in
  const cur = await invoke('current_session').catch(() => null);
  if (cur) {
    enterApp(cur);
    return restoreAfterSwitch(cur);
  }
  await showLogin();
  const last = app.profiles.find((p) => p.id === app.settings.lastProfile && p.remember);
  if (last) {
    setLoginWaiting(true);
    try {
      enterApp(await invoke('switch_profile', { profileId: last.id, interactiveOk: false }));
    } catch (e) {
      setLoginWaiting(false);
      showLoginError(`Couldn't restore the saved sign-in for ${last.account}: ${e}. Click the account to sign in again.`);
    }
  } else {
    ($('#login-form').classList.contains('hidden') ? $('.profile-item') : $('#login-account').value ? $('#login-btn') : $('#login-account'))?.focus();
  }
}

init();
