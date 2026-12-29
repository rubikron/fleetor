/* Shell, playback, state and the inspector. The views live in drafts.js. */
const Q = new URLSearchParams(location.search);
const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
const S = {
  draft: ['a', 'b'].includes(Q.get('draft')) ? Q.get('draft') : 'a',
  theme: Q.get('theme') === 'light' ? 'light' : 'dark',
  t: Math.min(RUN.length, Math.max(0, parseFloat(Q.get('t')) || 0)),
  view: Q.get('view') === 'chat' ? 'chat' : 'fleet',
  playing: !(Q.get('paused') === '1' || reduced),
  select: null, answers: {}, extra: [], landed: false, hold: null, holdLeft: 0, whole: Q.get('whole') === '1', to: 'orch',
};
(() => {
  const s = Q.get('select');
  if (!s) return;
  if (s.startsWith('part:')) S.select = { type: 'part', id: s.slice(5) };
  else if (s.startsWith('thread:')) S.select = { type: 'thread', id: s.slice(7) };
  else if (RUN.harness[s]) { S.select = { type: 'seat', id: s }; S.to = s; }
})();

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
const who = (n) => n === 'user' ? 'you' : n === 'all' ? 'everyone' : n;
const prose = (s) => s;
const num = (n) => n.replace('worker-', '');
const partOf = (id) => RUN.parts.find((p) => p.id === id);
const mmss = (t) => Math.floor(t / 60) + ':' + String(Math.floor(t % 60)).padStart(2, '0');

/* ---- state at time t ---- */
function fold(t) {
  const st = { t, seats: {}, tasks: {}, msgs: [], receipts: [], merging: false, handoff: false, changes: [] };
  const seat = (n) => ({ name: n, harness: RUN.harness[n], task: null, status: n === 'orch' ? 'holding the goal' : 'reading the order', drift: false, history: [] });
  ['orch', 1, 2, 3, 4, 5, 6, 7, 8].forEach((n) => { const k = n === 'orch' ? n : 'worker-' + n; st.seats[k] = seat(k); });
  RUN.tasks.forEach((x) => { st.tasks[x.id] = { ...x, owner: null, state: 'open' }; });
  const close = (s, at) => { const h = s.history[s.history.length - 1]; if (h && h.to == null) h.to = at; };
  const all = S.extra.length ? RUN.events.concat(S.extra).sort((a, b) => a.t - b.t) : RUN.events;
  for (const e of all) {
    if (e.t > t + 1e-6) break;
    if (e.hidden) continue;
    const s = e.who && st.seats[e.who], k = e.task && typeof e.task === 'number' ? st.tasks[e.task] : null;
    switch (e.k) {
      case 'msg': {
        let text = e.text;
        if (e.answer === 'privacy') text = RUN.privacy[S.answers.privacy || 'confirm'][0];
        if (e.reply === 'privacy') text = RUN.privacy[S.answers.privacy || 'confirm'][1];
        const side = e.from === 'user' || e.from === 'orch' ? e.to : e.from;
        const sd = st.seats[side];
        const part = e.part || (e.task && st.tasks[e.task].part) || (sd && sd.task && st.tasks[sd.task].part) || null;
        st.msgs.push({ ...e, text, part, th: e.th || e.id });
        break;
      }
      case 'claim': close(s, e.t); s.task = e.task; s.status = 'working'; k.owner = e.who; k.state = 'doing'; s.history.push({ from: e.t, to: null, task: e.task, state: 'doing' }); break;
      case 'add': st.tasks[e.task.id] = { ...e.task, owner: null, state: 'open', isNew: true }; st.changes.push({ t: e.t, add: e.task.id, by: e.by }); break;
      case 'drop': k.state = 'dropped'; st.changes.push({ t: e.t, drop: e.task, by: e.who }); if (s && s.task === e.task) { close(s, e.t); s.task = null; s.status = 'changing the split'; } break;
      case 'rename': Object.assign(k, { name: e.name, short: e.short, files: e.files }); st.changes.push({ t: e.t, rename: e.task }); break;
      case 'join': st.seats[e.who] = seat(e.who); break;
      case 'drift': s.drift = true; break;
      case 'undrift': s.drift = false; break;
      case 'check': {
        st.receipts.push({ ...e, part: k ? k.part : null });
        if (!k) { s.status = e.code ? 'order check failed' : 'order check passed'; break; }
        const h = s.history[s.history.length - 1];
        if (e.code) { k.state = 'failed'; s.status = 'check failed'; close(s, e.t); s.history.push({ from: e.t, to: null, task: e.task, state: 'failed' }); }
        else { k.state = 'passed'; s.status = 'check passed'; if (h && h.task === e.task) { close(s, e.t); s.history.push({ from: e.t, to: e.t + 4.5, task: e.task, state: 'passed' }); } }
        break;
      }
      case 'merge': k.state = 'merged'; if (k.owner && st.seats[k.owner].task === k.id) st.seats[k.owner].status = 'merged'; break;
      case 'merging': st.merging = true; st.seats.orch.status = 'merging finished work'; break;
      case 'handoff': st.handoff = true; st.seats.orch.status = 'handed off to you'; break;
    }
  }
  const asked = t >= 70 && t < 71.5;
  if (asked) st.seats['worker-6'].status = 'waiting on you';
  if (st.seats['worker-6'].drift) st.seats['worker-6'].status = 'drifting from goal';
  if (t >= 37 && t < 39.5) st.seats['worker-5'].status = 'asking worker-1';
  if (t >= 47.5 && t < 49) st.seats['worker-3'].status = 'asking for a teammate';
  if (t >= 52 && t < 54) st.seats['worker-4'].status = 'asking for a teammate';
  st.workers = Object.keys(st.seats).filter((n) => n !== 'orch');
  st.urgent = (n) => ['check failed', 'waiting on you', 'drifting from goal'].includes(st.seats[n].status);
  return st;
}
const moment = (t) => { let i = 0; RUN.moments.forEach((m, j) => { if (t >= m.t) i = j; }); return i; };
const involves = (m, n) => m.from === n || m.to === n;

/* Is this thing part of the current selection? Everything is when nothing is selected. */
function lit(st, o) {
  const s = S.select;
  if (!s) return true;
  if (s.type === 'seat') {
    if (o.seat) return o.seat === s.id || st.msgs.some((m) => involves(m, s.id) && involves(m, o.seat));
    if (o.msg) return involves(o.msg, s.id);
    if (o.part) return Object.values(st.tasks).some((k) => k.owner === s.id && k.part === o.part);
    if (o.task) return o.task.owner === s.id;
  }
  if (s.type === 'part') {
    if (o.seat) { const k = st.seats[o.seat] && st.tasks[st.seats[o.seat].task]; return !!k && k.part === s.id; }
    if (o.msg) return o.msg.part === s.id;
    if (o.part) return o.part === s.id;
    if (o.task) return o.task.part === s.id;
  }
  if (s.type === 'thread') {
    const th = st.msgs.filter((m) => m.th === s.id);
    if (o.seat) return th.some((m) => involves(m, o.seat));
    if (o.msg) return o.msg.th === s.id;
    if (o.part) return th.some((m) => m.part === o.part);
    if (o.task) return th.some((m) => m.part === o.task.part);
  }
  return true;
}
const q = (st, o) => lit(st, o) ? '' : ' quiet';
const sel = (type, id) => S.select && S.select.type === type && S.select.id === id ? ' sel' : '';

/* ---- morph: update in place so focus and transitions survive ---- */
function morph(el, html) {
  const tpl = document.createElement(el.namespaceURI.includes('svg') ? 'div' : el.tagName);
  tpl.innerHTML = html;
  patchKids(el, tpl);
}
function patchKids(a, b) {
  const keyed = new Map();
  [...a.childNodes].forEach((n) => { if (n.nodeType === 1 && n.dataset.key) keyed.set(n.dataset.key, n); });
  let at = a.firstChild;
  [...b.childNodes].forEach((n) => {
    const key = n.nodeType === 1 && n.dataset.key;
    let m = key ? keyed.get(key) : (at && at.nodeType === n.nodeType && at.nodeName === n.nodeName && !(at.dataset && at.dataset.key) ? at : null);
    if (m && m.nodeName !== n.nodeName) m = null;
    if (!m) { a.insertBefore(n, at); return; }
    if (m !== at) a.insertBefore(m, at); else at = at.nextSibling;
    patch(m, n);
  });
  while (at) { const next = at.nextSibling; a.removeChild(at); at = next; }
}
function patch(a, b) {
  if (a.nodeType !== 1) { if (a.nodeValue !== b.nodeValue) a.nodeValue = b.nodeValue; return; }
  [...a.attributes].forEach((x) => { if (!b.hasAttribute(x.name)) a.removeAttribute(x.name); });
  [...b.attributes].forEach((x) => { if (a.getAttribute(x.name) !== x.value) a.setAttribute(x.name, x.value); });
  if (a.nodeName === 'INPUT') return;
  patchKids(a, b);
  if (a.nodeName === 'SELECT') a.value = S.to;
}

/* ---- inspector ---- */
function msgRow(st, m, key) {
  return `<button class="mrow${m.kind === 'drift' ? ' drift' : ''}" data-key="${key}-${m.id}" data-act="thread" data-id="${m.th}"><span class="mh">${esc(who(m.from))} to ${esc(who(m.to))}<span>${mmss(m.t)}</span></span><span>${esc(prose(m.text))}</span></button>`;
}
function receiptRow(r) {
  return `<div class="rcpt"><code>${esc(r.cmd)}</code><span class="${r.code ? 'hot' : ''}">${r.code ? 'Check failed' : 'Check passed'}, exit ${r.code}, commit ${r.commit}</span>${r.note ? `<span class="mute">${esc(r.note)}</span>` : ''}</div>`;
}
function thread(st, msgs, key) {
  return msgs.length ? `<div class="thread">${msgs.map((m) => msgRow(st, m, key)).join('')}</div>` : '<p class="mute">No messages yet.</p>';
}
function inspector(st) {
  const s = S.select;
  let head = '', body = '';
  const close = '<button class="ctl" data-act="close" data-key="close">Close</button>';
  if (s && s.type === 'seat' && st.seats[s.id]) {
    const n = s.id, x = st.seats[n], k = st.tasks[x.task], p = k && partOf(k.part);
    head = `<h3>${esc(who(n))}</h3>${close}`;
    body = `<dl><dt>Harness</dt><dd>${x.harness}</dd>
      <dt>Now</dt><dd class="${st.urgent(n) ? 'hot' : ''}">${esc(x.status)}</dd>
      <dt>Task</dt><dd>${k ? esc(k.name) : n === 'orch' ? 'Keeps your goal in view' : 'None claimed yet'}</dd>
      <dt>Why</dt><dd>${p ? `${p.name}: ${p.end}` : esc(RUN.goal)}</dd>
      <dt>Files</dt><dd>${k ? k.files.map((f) => `<code>${f}</code>`).join(' ') : 'None'}</dd></dl>
      ${st.receipts.filter((r) => r.who === n).map(receiptRow).join('')}
      <h4>Conversation</h4>${thread(st, st.msgs.filter((m) => involves(m, n)), 'i')}`;
  } else if (s && s.type === 'part') {
    const p = partOf(s.id), tasks = Object.values(st.tasks).filter((k) => k.part === p.id);
    const on = st.workers.filter((n) => st.seats[n].task && st.tasks[st.seats[n].task].part === p.id);
    head = `<h3>${p.name}</h3>${close}`;
    body = `<p>${p.end}</p><h4>On it now</h4><div class="chips">${on.map((n) => `<button class="ctl" data-act="seat" data-id="${n}" data-key="i-${n}">${n}</button>`).join('') || '<span class="mute">Nobody</span>'}</div>
      <h4>Tasks</h4>${tasks.map((k) => `<div class="tline"><span class="${k.state === 'dropped' ? 'struck' : ''}">${esc(k.name)}</span><span class="${k.state === 'failed' ? 'hot' : 'mute'}">${stateWord(k)}</span></div>`).join('')}
      <h4>Receipts</h4>${st.receipts.filter((r) => r.part === p.id).map(receiptRow).join('') || '<p class="mute">None yet.</p>'}
      <h4>Conversation</h4>${thread(st, st.msgs.filter((m) => m.part === p.id), 'i')}`;
  } else if (s && s.type === 'thread') {
    head = `<h3>Thread</h3>${close}`;
    body = thread(st, st.msgs.filter((m) => m.th === s.id), 'i');
  } else {
    head = '<h3>Messages</h3><span class="mute">newest first</span>';
    body = thread(st, st.msgs.slice(-12).reverse(), 'l');
  }
  const opts = ['orch', ...st.workers].map((n) => `<option value="${n}"${n === S.to ? ' selected' : ''}>${who(n)}</option>`).join('');
  return `<div class="ihead">${head}</div><div class="ibody" data-key="body-${s ? s.type + s.id : 'log'}">${body}</div>
    <form class="compose" data-key="compose"><label for="to">You, to</label><select class="ctl" id="to" data-key="to">${opts}</select>
    <input class="ctl" id="say" data-key="say" aria-label="Your message" placeholder="${S.to === 'orch' ? 'Also support Apple Pay' : 'What are you doing?'}" autocomplete="off"><button class="ctl" type="submit" data-key="send">Send</button></form>`;
}
function stateWord(k) {
  return { open: 'open', doing: 'being built', failed: 'check failed', passed: 'check passed', merged: 'merged', dropped: 'dropped' }[k.state];
}

/* ---- the strip: what is happening, and anything that needs you ---- */
function strip(st) {
  const ask = S.hold || Object.keys(RUN.asks).find((id) => S.t >= RUN.asks[id].at && S.t < RUN.asks[id].at + 0.5);
  if (ask) {
    const a = RUN.asks[ask];
    return `<p><b class="hot">Needs you.</b> ${esc(a.title)}${S.hold && S.playing ? ` <span class="mute">The sample answers in ${Math.ceil(S.holdLeft)} s.</span>` : ''}</p>
      <div class="acts">${a.options.map(([v, l], i) => `<button class="ctl${i ? '' : ' primary'}" data-act="answer" data-id="${ask}" data-v="${v}" data-key="ans-${v}">${l}</button>`).join('')}</div>`;
  }
  if (st.handoff) {
    return S.landed ? '<p><b>Landed on trunk by you.</b> The run is over.</p><div class="acts"><button class="ctl" data-act="replay" data-key="replay">Play again</button></div>'
      : '<p><b class="hot">Needs you.</b> The merged work passed the check. Only you can land it.</p><div class="acts"><button class="ctl primary" data-act="land" data-key="land">Land to trunk</button></div>';
  }
  const i = moment(st.t);
  return `<p><b>${RUN.moments[i].name}.</b> ${esc(prose(RUN.moments[i].say))}</p><div class="acts count">${st.workers.length} workers, ${Object.values(st.tasks).filter((k) => k.state === 'merged').length} of ${Object.values(st.tasks).filter((k) => k.state !== 'dropped').length} tasks merged</div>`;
}

/* ---- shell ---- */
const $ = (s) => document.querySelector(s);
const root = () => $('#root');
function frame() {
  const transport = `<div class="transport"><button class="ctl" id="play"></button><input type="range" id="scrub" min="0" max="${RUN.length}" step="0.5" aria-label="Time in the run"><span class="mono" id="clock"></span></div>
    <nav class="moments" id="moments" aria-label="Jump to a moment"></nav>
    <div class="strip" id="strip" aria-live="polite"></div>
    <div class="stage"><section id="view" class="view-${S.draft}" aria-label="Fleet view"></section><aside id="insp" aria-label="Details"></aside></div>`;
  return `<div class="win"><div class="side"><div class="stop"><span class="lights"><i></i><i></i><i></i></span><span class="wm">fleetor</span></div>
      <div class="sbody"><div class="item proj">online-shop</div><div class="item">Home</div><div class="item">New fleet</div>
      <div class="sect">Fleets</div>
      <div class="fleet on"><div class="item"><span>${RUN.title}</span><span class="end" id="sneed"></span></div><button id="mini" data-act="open" aria-label="Open the fleet view"></button></div>
      <div class="item"><span>Search indexing</span><span class="end">Tue</span></div><div class="item"><span>Flaky test sweep</span><span class="end">Dec 18</span></div>
      <div class="sect">Views</div><div class="item">Tasks</div><div class="item">Feed</div><div class="item">Integration</div><div class="item">Scoreboard</div></div></div>
    <div class="main"><div class="stop"><b>${RUN.title}</b><span class="mute mono">sample data</span><span class="grow"></span><button class="ctl">Stop fleet</button></div>
      <div class="tabs"><button class="tab${S.view === 'chat' ? ' on' : ''}" data-act="chat">orch</button><button class="tab${S.view === 'fleet' ? ' on' : ''}" data-act="open">Fleet</button></div>
      <div class="pad">${S.view === 'chat' ? '<div class="chat" id="chat"></div>' : transport}</div></div></div>`;
}
let flip = new Map();
function render() {
  const st = fold(S.t);
  S.st = st;
  document.documentElement.dataset.theme = S.theme;
  const view = $('#view');
  if (view) {
    flip = new Map([...view.querySelectorAll('[data-flip]')].map((e) => [e.dataset.flip, e.getBoundingClientRect()]));
    view.className = 'view-' + S.draft;
    if (view.dataset.draft !== S.draft) { view.innerHTML = ''; view.dataset.draft = S.draft; }
    morph(view, DRAFTS[S.draft].view(st, view));
    if (!reduced) view.querySelectorAll('[data-flip]').forEach((e) => {
      const a = flip.get(e.dataset.flip); if (!a) return;
      const b = e.getBoundingClientRect(), dx = a.left - b.left, dy = a.top - b.top;
      if (Math.abs(dx) + Math.abs(dy) > 4) e.animate([{ transform: `translate(${dx}px,${dy}px)` }, { transform: 'none' }], { duration: 350, easing: 'ease-out' });
    });
    morph($('#insp'), inspector(st));
    morph($('#strip'), strip(st));
    $('#play').textContent = S.playing ? 'Pause' : 'Play';
    $('#scrub').value = S.t;
    $('#clock').textContent = `${mmss(S.t)} / ${mmss(RUN.length)}`;
    morph($('#moments'), RUN.moments.map((m, i) => `<button class="ctl${moment(S.t) === i ? ' on' : ''}" data-act="jump" data-id="${i}" data-key="m${i}"${moment(S.t) === i ? ' aria-current="step"' : ''}>${i + 1}. ${m.name}</button>`).join(''));
    DRAFTS[S.draft].after && DRAFTS[S.draft].after(st, view);
  }
  if ($('#mini')) {
    morph($('#mini'), DRAFTS[S.draft].mini(st));
    const need = S.hold || (st.handoff && !S.landed) || (S.t >= 70 && S.t < 71.5);
    $('#sneed').innerHTML = need ? '<span class="hot">needs you</span>' : 'running';
  }
  if ($('#chat')) morph($('#chat'), st.msgs.filter((m) => m.from === 'user' || m.to === 'user' || m.from === 'orch').map((m) => m.from === 'user' ? `<div class="me">${esc(m.text)}</div>` : `<div class="ag"><span class="mute">${esc(who(m.from))} to ${esc(who(m.to))}</span><p>${esc(prose(m.text))}</p></div>`).join('') || '<p class="mute">Nothing yet.</p>');
}
function rebuild() {
  root().innerHTML = frame();
  for (const [k, v] of [['draft', S.draft], ['theme', S.theme]]) document.querySelectorAll(`[data-set="${k}"]`).forEach((b) => b.setAttribute('aria-pressed', b.dataset.v === v));
  render();
}

/* ---- playback ---- */
function seek(t) { S.t = Math.min(RUN.length, Math.max(0, t)); S.hold = null; if (S.t < 80) S.landed = false; render(); }
function answer(id, v) {
  S.answers[id] = v; S.hold = null;
  S.t = Math.max(S.t, RUN.asks[id].at + 0.5); S.playing = !reduced; render();
}
let last = 0, shown = -1;
function tick(now) {
  const dt = last ? Math.min(0.1, (now - last) / 1000) : 0; last = now;
  if (S.playing) {
    if (S.hold) {
      S.holdLeft -= dt;
      if (S.holdLeft <= 0) answer(S.hold, RUN.asks[S.hold].options[0][0]);
      else if (Math.ceil(S.holdLeft) !== shown) { shown = Math.ceil(S.holdLeft); render(); }
    } else {
      const next = S.t + dt;
      const ask = Object.keys(RUN.asks).find((id) => S.t < RUN.asks[id].at && next >= RUN.asks[id].at);
      if (ask) { S.t = RUN.asks[ask].at; S.hold = ask; S.holdLeft = 8; render(); }
      else {
        const stepped = Math.floor(next * 2) !== Math.floor(S.t * 2);
        S.t = Math.min(RUN.length, next);
        if (S.t >= RUN.length) S.playing = false;
        if (stepped || S.t >= RUN.length) render();
      }
    }
  }
  DRAFTS[S.draft].frame && DRAFTS[S.draft].frame(S.st);
  requestAnimationFrame(tick);
}

/* ---- viewer messages ---- */
function send(to, text) {
  const st = S.st, x = st.seats[to], k = x && st.tasks[x.task];
  const th = 'you' + S.extra.length, part = k ? k.part : null;
  const reply = to === 'orch'
    ? (/\?$/.test(text) ? `${st.workers.length} workers are on it. ${Object.values(st.tasks).filter((y) => y.state === 'merged').length} tasks are merged so far.` : `That changes the order, so it comes to you as an amendment to accept or reject. Nothing changes until you do.`)
    : k ? `I am on "${k.name}" in ${k.files[0]}, for ${partOf(k.part).name}. Status: ${x.status}.` : 'I have not claimed a task yet. I am reading the order.';
  S.extra.push({ t: S.t, k: 'msg', from: 'user', to, text, th, part, id: th + 'a' });
  const r = { t: S.t, k: 'msg', from: to, to: 'user', text: reply, th, part, id: th + 'b', hidden: true };
  S.extra.push(r);
  S.select = { type: 'thread', id: th };
  render();
  setTimeout(() => { r.hidden = false; r.t = Math.max(r.t, S.t); render(); }, 900);
}

document.addEventListener('click', (ev) => {
  const set = ev.target.closest('[data-set]');
  if (set) { S[set.dataset.set] = set.dataset.v; rebuild(); return; }
  if (ev.target.id === 'play') { if (!S.playing && S.t >= RUN.length) seek(0); S.playing = !S.playing; render(); return; }
  const el = ev.target.closest('[data-act]');
  if (!el) return;
  const { act, id, v } = el.dataset;
  if (act === 'seat' || act === 'part' || act === 'thread') {
    S.select = S.select && S.select.type === act && S.select.id === id && !el.closest('#insp') ? null : { type: act, id };
    if (act === 'seat') S.to = id;
  } else if (act === 'close') S.select = null;
  else if (act === 'jump') { const m = RUN.moments[+id]; S.select = null; seek(m.t + [3.5, 7.5, 6.5, 5, 4.7, 8.5, 1, 1.5, 1, 8.5][+id]); return; }
  else if (act === 'answer') { answer(id, v); return; }
  else if (act === 'land') S.landed = true;
  else if (act === 'replay') { S.landed = false; S.extra = []; S.answers = {}; S.select = null; S.playing = true; seek(0); return; }
  else if (act === 'whole') S.whole = v === '1';
  else if (act === 'open' || act === 'chat') { S.view = act === 'open' ? 'fleet' : 'chat'; rebuild(); return; }
  render();
});
document.addEventListener('input', (ev) => { if (ev.target.id === 'scrub') { S.playing = false; seek(+ev.target.value); } });
document.addEventListener('change', (ev) => { if (ev.target.id === 'to') { S.to = ev.target.value; render(); } });
document.addEventListener('submit', (ev) => {
  ev.preventDefault();
  const i = $('#say'); send(S.to, i.value.trim() || i.placeholder); i.value = '';
});
document.addEventListener('keydown', (ev) => { if (ev.key === 'Escape' && S.select) { S.select = null; render(); } });
addEventListener('resize', () => render());
addEventListener('DOMContentLoaded', () => { rebuild(); requestAnimationFrame(tick); });
