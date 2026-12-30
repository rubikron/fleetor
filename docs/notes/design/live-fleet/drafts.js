/* The two views (Map and Timeline): view (full), mini (sidebar) and optional per-frame work. */
const fresh = (st, m, s = 6) => st.t - m.t <= s;
const curPart = (st, n) => { const k = st.tasks[st.seats[n].task]; return k ? k.part : null; };
const lastMsg = (st, f) => { for (let i = st.msgs.length - 1; i >= 0; i--) if (f(st.msgs[i])) return st.msgs[i]; };
const talking = (st) => { const m = st.msgs[st.msgs.length - 1]; return m && fresh(st, m, 3) ? m : null; };
const said = (st, m, cls, key, empty) => m
  ? `<button class="said ${cls}${fresh(st, m) ? '' : ' old'}${m.kind === 'drift' ? ' drift' : ''}${q(st, { msg: m })}" data-key="${key}" data-act="thread" data-id="${m.th}"><b>${esc(who(m.from))} to ${esc(who(m.to))}</b><span>${esc(prose(m.text))}</span></button>`
  : `<p class="said ${cls} none" data-key="${key}">${empty}</p>`;
const miniSaid = (st) => { const m = st.msgs[st.msgs.length - 1]; return m ? `<span class="msaid"><b>${m.from === 'user' ? 'you' : m.from} to ${m.to === 'user' ? 'you' : m.to === 'all' ? 'everyone' : m.to}</b><span>${esc(m.gist || 'Message')}</span></span>` : '<span class="msaid"><span>Waiting for your goal.</span></span>'; };

/* ---------- A. Map ---------- */
function seatCard(st, n) {
  const x = st.seats[n], k = st.tasks[x.task], t = talking(st);
  const talk = t && involves(t, n) ? ' talk' : '';
  return `<button class="seat${talk}${sel('seat', n)}${q(st, { seat: n })}" data-key="s-${n}" data-flip="${n}" data-seat="${n}" data-act="seat" data-id="${n}">
    <span class="r1"><b>${who(n)}</b><span class="hn">${x.harness}</span></span>
    <span class="r2">${k ? esc(k.name) : n === 'orch' ? 'Holds your goal' : 'No task yet'}</span>
    <span class="r3${st.urgent(n) ? ' hot' : ''}">${x.status}</span></button>`;
}
const viewA = (st) => {
  const free = st.workers.filter((n) => !curPart(st, n));
  const top = lastMsg(st, (m) => m.to === 'orch' || m.to === 'user' || m.from === 'user' || m.from === 'orch');
  const regions = RUN.parts.map((p) => {
    const here = st.workers.filter((n) => curPart(st, n) === p.id);
    const tasks = Object.values(st.tasks).filter((k) => k.part === p.id && k.state !== 'dropped');
    const done = tasks.filter((k) => k.state === 'merged').length;
    const m = lastMsg(st, (x) => x.part === p.id && x.kind !== 'backbrief') || lastMsg(st, (x) => x.part === p.id);
    const changed = st.changes.filter((c) => st.t - c.t < 6 && ((c.add && st.tasks[c.add].part === p.id) || (c.drop && st.tasks[c.drop].part === p.id)));
    return `<div class="region${sel('part', p.id)}${q(st, { part: p.id })}" data-key="p-${p.id}">
      <button class="rhead" data-act="part" data-id="${p.id}" data-key="h-${p.id}"><b>${p.name}</b><span>${done} of ${tasks.length} merged</span></button>
      <div class="bar">${tasks.map((k) => `<i class="${k.state}"></i>`).join('')}</div>
      <p class="chg">${changed.map((c) => c.drop ? `Dropped: ${st.tasks[c.drop].name}` : `New: ${st.tasks[c.add].name}`).join('. ')}</p>
      <div class="seats">${here.map((n) => seatCard(st, n)).join('') || '<p class="vacant">Nobody here now</p>'}</div>
      ${said(st, m, 'rsaid', 'm-' + p.id, 'No talk yet')}</div>`;
  }).join('');
  return `<div class="map" data-key="map"><svg class="wires" data-key="wires" aria-hidden="true"></svg>
    <div class="hq" data-key="hq">
      <div class="you${talking(st) && involves(talking(st), 'user') ? ' talk' : ''}" data-seat="user" data-key="you"><b>You</b><span>${st.handoff ? 'land it when ready' : 'set the goal'}</span></div>
      ${seatCard(st, 'orch')}
      ${said(st, top, 'hsaid', 'hsaid', 'Tell the fleet what you want.')}
    </div>
    ${free.length ? `<div class="free" data-key="free"><span class="mute">Choosing a task</span>${free.map((n) => seatCard(st, n)).join('')}</div>` : ''}
    <div class="regions" data-key="regions">${regions}</div></div>`;
};
let wireKey = '';
function wiresA(st) {
  const map = document.querySelector('.view-a .map'); if (!map || !st) return;
  const svg = map.querySelector('.wires'), box = map.getBoundingClientRect();
  const at = (n) => { const e = map.querySelector(`[data-seat="${n}"]`); if (!e) return null; const r = e.getBoundingClientRect(); return [r.left - box.left + r.width / 2, r.top - box.top + r.height / 2]; };
  const list = st.msgs.filter((m) => m.to !== 'all' && S.t - m.t < 3.5 && (!S.select || lit(st, { msg: m }))).slice(-3);
  let html = '';
  for (const m of list) {
    const a = at(m.from), b = at(m.to); if (!a || !b) continue;
    const mx = (a[0] + b[0]) / 2 + (b[1] - a[1]) * 0.12, my = (a[1] + b[1]) / 2 - (b[0] - a[0]) * 0.12;
    const u = reduced ? 1 : Math.min(1, Math.max(0, (S.t - m.t) / 1.4));
    const x = (1 - u) * (1 - u) * a[0] + 2 * u * (1 - u) * mx + u * u * b[0], y = (1 - u) * (1 - u) * a[1] + 2 * u * (1 - u) * my + u * u * b[1];
    html += `<path d="M${a} Q${mx},${my} ${b}"/>${u < 1 ? `<circle cx="${x}" cy="${y}" r="5"/>` : ''}`;
  }
  if (html !== wireKey || !svg.firstChild) { svg.innerHTML = html; wireKey = html; }
}
const miniA = (st) => {
  const t = talking(st);
  const tag = (n) => `<i class="${t && involves(t, n) ? 'talk ' : ''}${st.urgent(n) ? 'urgent' : ''}">${num(n)}</i>`;
  const free = st.workers.filter((n) => !curPart(st, n));
  return `<span class="ma">${RUN.parts.map((p) => `<span class="mr"><span>${p.short}</span><span class="nums">${st.workers.filter((n) => curPart(st, n) === p.id).map(tag).join('')}</span></span>`).join('')}</span>
    <span class="mfree">${free.length ? 'Choosing' + free.map(tag).join('') : st.workers.filter(st.urgent).map((n) => `<span class="hot">${num(n)}: ${st.seats[n].status}</span>`)[0] || 'Numbers are workers'}</span>${miniSaid(st)}`;
};

/* ---------- B. Timeline ---------- */
const viewB = (st, el) => {
  const width = el.clientWidth || 800, narrow = width < 560, names = narrow ? 90 : 116;
  const W = width - names - 2, win = S.whole ? RUN.length : narrow ? 22 : 36, px = W / win;
  const x0 = S.whole ? 0 : Math.max(0, st.t - win * 0.84);
  const X = (t) => (t - x0) * px;
  const rows = ['user', 'orch', ...st.workers], H = 46;
  const y = (n) => rows.indexOf(n) * H + 34;
  const spanFor = (n) => {
    let h = n === 'orch' ? [{ from: 0.5, to: 3.5, label: 'Draft the order' }, { from: 80, to: null, label: 'Merge and check', alt: 'Merge' }].filter((s) => s.from <= st.t)
      : n === 'user' ? [] : st.seats[n].history.map((s) => ({ ...s, label: (s.state === 'failed' ? 'Failed: ' : s.state === 'passed' ? 'Passed: ' : '') + st.tasks[s.task].short, alt: s.state === 'passed' ? 'Passed' : s.state === 'failed' ? 'Failed' : null, k: st.tasks[s.task] }));
    return h.map((s, i) => {
      const a = Math.max(0, X(s.from)), b = Math.min(W, X(Math.min(s.to ?? st.t, h[i + 1]?.from ?? st.t, st.t)));
      if (b - a < 13) return '';
      const fits = (t) => t && t.length * 6 + 8 <= b - a;
      const text = fits(s.label) ? s.label : fits(s.alt) ? s.alt : '';
      if (s.state === 'passed' && !text) return '';
      const act = s.k ? `data-act="part" data-id="${s.k.part}"` : 'data-act="seat" data-id="orch"';
      return `<button class="span ${s.state || ''}${s.k ? q(st, { task: s.k }) : q(st, { seat: 'orch' })}" data-key="sp-${n}-${s.from}-${i}" ${act} style="left:${a}px;width:${b - a - 1}px" title="${esc(s.k ? s.k.name : s.label)}" aria-label="${esc(n + ': ' + s.label)}">${esc(text)}</button>`;
    }).join('');
  };
  const vis = st.msgs.filter((m) => X(m.t) >= 4 && X(m.t) <= W + 1);
  let lines = '';
  const marks = {}, edge = {};
  for (const m of vis) {
    /* markers in one lane never touch: a later one moves right */
    const x = Math.max(X(m.t), (edge[m.from] ?? -99) + 12, (edge[m.to] ?? -99) + 12), from = rows.indexOf(m.from) < 0 ? null : m.from, to = rows.indexOf(m.to) < 0 ? null : m.to;
    const dim = lit(st, { msg: m }) ? '' : ' quiet';
    const mark = (n, cls, label) => { (marks[n] ||= []).push(`<button class="mk ${cls}${dim}${m.kind === 'drift' ? ' drift' : ''}${sel('thread', m.th)}" style="left:${x}px" data-key="mk-${m.id}-${cls}" data-act="thread" data-id="${m.th}" title="${esc(who(m.from) + ' to ' + who(m.to) + ': ' + m.text)}" aria-label="${esc(label)}"></button>`); };
    edge[m.from] = x; if (to) edge[to] = x;
    mark(from, m.to === 'all' ? 'all' : 'from', `Message from ${who(m.from)} to ${who(m.to)} at ${mmss(m.t)}`);
    if (to) { mark(to, 'to', `Received by ${who(m.to)} at ${mmss(m.t)}`); lines += `<path class="${dim}${fresh(st, m, 3) ? ' new' : ''}" d="M${x},${y(from)}V${y(to)}"/>`; }
  }
  const ticks = RUN.moments.map((m, i) => X(m.t) >= 0 && X(m.t) <= W - 16 ? `<span style="left:${X(m.t)}px">${i + 1}</span>` : '').join('');
  const recent = st.msgs.filter((m) => m.kind !== 'backbrief' || fresh(st, m, 5)).slice(-3).reverse();
  return `<div class="tl" data-key="tl" style="--names:${names}px">
    <div class="tlbar" data-key="bar"><span class="seg"><button class="ctl${S.whole ? '' : ' on'}" data-act="whole" data-v="0" data-key="w0">Follow now</button><button class="ctl${S.whole ? ' on' : ''}" data-act="whole" data-v="1" data-key="w1">Whole run</button></span><span class="key"><i class="mk from"></i>sends<i class="mk to"></i>receives<i class="mk all"></i>to everyone</span></div>
    <div class="ticks" data-key="ticks">${ticks}</div>
    <div class="lanes" data-key="lanes" style="height:${rows.length * H}px">
      <svg data-key="svg" style="left:${names}px;width:${W}px;height:${rows.length * H}px">${lines}<line x1="${Math.min(W - 1, X(st.t))}" x2="${Math.min(W - 1, X(st.t))}" y1="0" y2="${rows.length * H}" class="now"/></svg>
      ${rows.map((n) => {
        const p = st.seats[n] && curPart(st, n);
        return `<div class="lane" data-key="l-${n}">${n === 'user' ? '<div class="lname"><b>you</b></div>'
          : `<button class="lname${sel('seat', n)}${q(st, { seat: n })}" data-act="seat" data-id="${n}" data-key="n-${n}"><b>${who(n)}</b><span class="${st.urgent(n) ? 'hot' : ''}">${st.urgent(n) ? { 'check failed': 'check failed', 'waiting on you': 'needs you', 'drifting from goal': 'drifting' }[st.seats[n].status] : narrow && p ? partOf(p).short : st.seats[n].harness}</span></button>`}
          <div class="track">${spanFor(n)}${(marks[n] || []).join('')}</div></div>`;
      }).join('')}
    </div>
    <div class="recent" data-key="recent">${[0, 1, 2].map((i) => said(st, recent[i], 'tsaid', 't' + i, '')).join('')}</div></div>`;
};
const miniB = (st) => {
  const win = 30, x0 = Math.max(0, st.t - win), pct = (t) => Math.max(0, Math.min(100, (t - x0) / win * 100));
  const t = talking(st);
  return `<span class="mb">${['orch', ...st.workers].map((n) => {
    const p = n !== 'orch' && curPart(st, n);
    const spans = st.seats[n].history.map((h) => { const a = pct(h.from), b = pct(Math.min(h.to ?? st.t, st.t)); return b - a > 0.5 ? `<i class="${h.state}" style="left:${a}%;width:${b - a}%"></i>` : ''; }).join('');
    const ticks = st.msgs.filter((m) => m.t >= x0 && involves(m, n)).map((m) => `<u style="left:${Math.min(98, pct(m.t))}%"></u>`).join('');
    return `<span class="ml${t && involves(t, n) ? ' talk' : ''}"><span>${n === 'orch' ? 'orch' : num(n)}</span><span class="mt">${spans}${ticks}</span><span class="${st.urgent(n) ? 'hot' : ''}">${n === 'orch' ? (st.merging ? 'Merging' : 'Goal') : st.urgent(n) ? { 'check failed': 'Failed', 'waiting on you': 'Asks you', 'drifting from goal': 'Drifting' }[st.seats[n].status] : p ? partOf(p).short : 'Choosing'}</span></span>`;
  }).join('')}</span>${miniSaid(st)}`;
};

const DRAFTS = {
  a: { view: viewA, mini: miniA, after: wiresA, frame: wiresA },
  b: { view: viewB, mini: miniB },
};
