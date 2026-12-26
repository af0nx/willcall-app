// The ticket in a conversation, or the games to pick from. The app writes every word on them, and here they only ever go in as text.
// It talks to the program it's in and to nobody else. It asks how the bet is doing while someone can see it, sells after a second press, and never bets.
const root = document.documentElement, { name, version, pace } = root.dataset, wait = (secs) => secs * 1000 * pace, $ = (is) => document.querySelector(`[data-is=${is}]`);

/* ---------- the program it's in ---------- */
let host = null, count = 0; const waiting = new Map();
const send = (m) => parent.postMessage({ jsonrpc: '2.0', ...m }, '*');
/** Asks for something. `secs`: how long an answer may take. Without it, as long as it wants. */
const ask = (method, params, secs) => new Promise((yes, no) => { const id = ++count; waiting.set(id, [yes, no]); send({ id, method, params }); if (secs) setTimeout(() => { if (waiting.delete(id)) no(Error('No answer')); }, wait(secs)); });
/** One of the app's own tools, the same ones their agent has. */
const use = (tool, args, secs = 20) => (host?.serverTools ? ask('tools/call', { name: tool, arguments: args }, secs) : Promise.reject(Error('No tools')));
const hears = {
  ping: () => ({}),
  'ui/notifications/tool-input': (p) => { input = p.arguments ?? {}; if (!now) $('card').classList.toggle('games', !input.market); },
  'ui/notifications/tool-result': (r) => { result = r; if (host || card(r)) read(r); },
  'ui/notifications/tool-cancelled': () => { if (!now) quiet(input?.market ? 'That was stopped. Ask for your account to see if anything was bought.' : 'That was stopped.'); },
  'ui/notifications/host-context-changed': (c) => dress(c),
  'ui/resource-teardown': () => { ended = true; clearTimeout(timer); },
};
addEventListener('message', ({ source, data: m }) => {
  if (source !== parent || m?.jsonrpc !== '2.0') return;
  if (m.method === undefined) { const w = waiting.get(m.id); waiting.delete(m.id); if (m.error) w?.[1](Error('Refused')); else w?.[0](m.result ?? {}); return; }
  const f = Object.hasOwn(hears, m.method) ? hears[m.method] : null, r = f?.(m.params ?? {});
  if (m.id !== undefined) send(f ? { id: m.id, result: r ?? {} } : { id: m.id, error: { code: -32601, message: 'Not here' } });
});
/** The chat's colors and letters. Only names of that kind, because each one becomes a style of this page. */
function dress(c) {
  if (['light', 'dark'].includes(c.theme)) root.style.colorScheme = c.theme;
  for (const [k, v] of Object.entries(c.styles?.variables ?? {})) if (/^--(color|font|border)-[a-z0-9-]+$/.test(k) && typeof v === 'string') root.style.setProperty(k, v);
  for (const [k, v] of Object.entries(c.safeAreaInsets ?? {})) if (/^(top|right|bottom|left)$/.test(k)) root.style.setProperty(`--safe-${k}`, `${Math.max(0, +v || 0)}px`);
}
let size = '', soon = 0;
/** The frame is as high as the ticket, and hears about it only when that changes. By a timer, because a frame that's out of sight is never drawn. Before it has a size there's nothing to say. */
const grow = () => { clearTimeout(soon); soon = setTimeout(() => { const height = Math.ceil(document.body.getBoundingClientRect().height), k = `${innerWidth} ${height}`; if (host && innerWidth && height && k !== size) { size = k; send({ method: 'ui/notifications/size-changed', params: { width: innerWidth, height } }); } }); };

/* ---------- what the app said ---------- */
let input = null, result = null, heard = null, now = null, away = '', mode = '', busy = false, ended = false, fresh = false, drawn = false;
const words = (r) => (Array.isArray(r?.content) ? r.content : []).filter((c) => c?.type === 'text').map((c) => String(c.text)).join('\n');
/** The data next to the words. Some programs only pass it on as text. */
function card(r) { const ok = (d) => (typeof d?.card === 'string' ? d : null), d = ok(r?.structuredContent); if (d || !r) return d; try { return ok(JSON.parse(words(r))); } catch { return null; } }
async function read(r) {
  const d = card(r), said = words(r); if (d) { take(d); return; }
  if (r.isError) { if (!now) quiet(!input?.market ? 'That didn’t work, so there’s nothing to show.' : input.amount_usd === undefined ? 'Nothing was sold.' : 'Nothing was bought, so there’s no ticket.'); return; }
  // This program kept the data and passed on the words, so the ticket asks for the rest. Some say the same thing again after every answer.
  if (said === heard) return; heard = said; const by = input?.market ? { market: String(input.market), said } : { ticket: 'games' };
  for (let i = 0; i < 3 && said === heard; i++) { if (await look(by)) return; if (!host?.serverTools || ended) break; await new Promise((r) => setTimeout(r, wait(2))); }
  if (said === heard) { now = null; quiet(said); }
}
/** Draws it, unless what's drawn is newer. */
function take(d) {
  if (d.card === 'closed') { stale(String(d.text)); return; }
  const other = d.ticket !== now?.ticket; if (!['ticket', 'games'].includes(d.card) || (!other && !(d.at > now.at))) return;
  if (other) { mode = ''; fresh = Date.now() - d.made < 20000; drawn = false; } if (other || away) say(''); now = d; away = ''; draw(); plan();
}
/** No news anymore: it stays as it was, and says when that was. */
function stale(why) { if (!now) return; away = `${why} This is how it was on ${new Date(now.at).toLocaleString('en-US', { timeZone: 'America/New_York', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })}.`; mode = ''; say(away); draw(); }

/* ---------- looking again ---------- */
let timer = 0, miss = 0, looks = 0, seen = false;
/** Asks the app how it's doing. True: a ticket came, and it's still the one that was asked about. */
async function look(by) {
  const about = () => (by ? heard : now?.ticket), was = about(); clearTimeout(timer); looks++; const d = card(await use('ticket_now', by ?? { ticket: was }).catch(() => null)), good = !!d && d.card !== 'closed';
  if (about() !== was) return false; miss = good ? 0 : miss + 1; if (d) take(d); else if (miss > 2) stale('No news since then.'); plan(); return good;
}
/** Only while someone can see it, only as often as the app says, and it gives up by itself. */
function plan() {
  clearTimeout(timer); if (!now?.again || mode || busy || ended || !seen || document.hidden || miss > 2 || looks > 500 || !host?.serverTools) return;
  timer = setTimeout(look, Math.max(miss * wait(5), wait(now.again) - Math.max(0, Date.now() - now.at)));
}
const back = () => { if (miss > 2) miss = 2; plan(); };
new IntersectionObserver((l) => { seen = l.at(-1).isIntersecting; back(); }).observe($('card')); document.addEventListener('visibilitychange', back);

/* ---------- drawing ---------- */
/** The only way anything gets on the ticket. */
const put = (is, text) => { const x = $(is), t = String(text ?? ''); x.hidden = !t; if (x.textContent !== t) x.textContent = t; return x; };
const say = (text, quietly) => { const x = $('told'); x.textContent = text; x.classList.toggle('sr', !!quietly); $('foot').hidden = !!text && !quietly; };
const make = (tag, kind, text = '') => { const x = document.createElement(tag); x.className = kind; x.textContent = text; return x; };
const part = (x) => `${(Math.min(1, Math.max(0, +x || 0)) * 100).toFixed(1)}%`;
/** Shapes and colors, and nothing that isn't one. */
function face(f) {
  const el = (tag, at) => { const x = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const k in at) x.setAttribute(k, at[k]); return x; }, s = el('svg', { class: 'face', viewBox: '0 0 48 48', 'aria-hidden': 'true' }), color = (c) => (/^#[0-9a-f]{6}$/.test(c) ? c : '#5c1029');
  for (const [c, d] of f.s) if (/^M[0-9a-z .-]{1,600}$/i.test(d)) s.append(el('path', { fill: color(c), d })); s.append(el('path', { class: 'rim', d: f.s[0][1] }));
  const w = [...String(f.w)].slice(0, 4), t = el('text', { x: 24, y: 24.5, fill: color(f.i) }); t.style.fontSize = `${w.length < 3 ? 25 : w.length === 3 ? 22 : 17}px`; t.textContent = w.join(''); s.append(t); return s;
}
/** Both teams, or the question. Only the score changes, so only the score is drawn again. */
function sides(l) {
  const box = $('sides'), key = JSON.stringify(l.map((x) => [x.name, x.ours, x.face.w]));
  if (box.key !== key) { box.key = key; box.replaceChildren(...l.map((x) => { const p = make('p', `side${x.ours ? ' ours' : ''}${x.asks ? ' asks' : ''}${x.name.length > 22 ? ' long' : ''}`), n = make('span', 'nm', x.name); if (x.ours) n.append(make('span', 'sr', ', your pick')); p.append(face(x.face), n, make('b', 'pt')); return p; })); }
  l.forEach((x, i) => { const b = box.children[i].lastChild, t = String(x.points ?? ''); if (b.textContent === t) return; b.classList.remove('bump'); if (b.textContent && t) { void b.offsetWidth; b.classList.add('bump'); } b.textContent = t; });
}
function draw() {
  if (now.card === 'games') { list(); return; } const d = now, main = $('card'), stamp = $('stamp'), lands = d.stamp && stamp.hidden && (fresh || drawn); drawn = true; main.className = `${['bet', 'line', 'done'].includes(d.kind) ? d.kind : 'done'}${d.live && !away ? ' live' : ''}${fresh ? ' print' : ''}`; main.removeAttribute('aria-busy');
  for (const k of ['when', 'label', 'stamp', 'text', 'note']) put(k, d[k]); put('why', d.why && `“${d.why}”`); put('lead', d.lead).className = d.good === true ? 'good' : d.good === false ? 'bad' : ''; if (lands || !d.stamp) stamp.classList.toggle('land', !!d.stamp);
  sides(d.sides); for (const k of ['top', 'big', 'low']) put(k, d.stub[k]).classList.toggle('long', String(d.stub[k]).length > 7); $('odds').hidden = !d.odds; $('line').hidden = !d.line;
  if (d.odds) { $('at').style.width = part(d.odds.at); $('need').style.left = part(d.odds.need); put('left', d.odds.left); put('right', d.odds.right); }
  if (d.line) { $('spot').style.setProperty('--n', Math.min(1, Math.max(0, +d.line.at || 0))); put('ahead', d.line.text); } $('foot').textContent = d.foot; press();
}
/** The next games. A press says in the chat what they'd have typed, and their agent does the rest. Drawn again only when something changed, so a keyboard stays where it was. */
function list() {
  const box = $('list'), main = $('card'), can = !!host?.message && now.open === true && !away; main.className = 'games'; main.removeAttribute('aria-busy'); put('none', now.text); $('foot').textContent = `${can && now.games.length ? `${now.press} ` : ''}${now.foot}`;
  const key = JSON.stringify([can, now.games]); if (box.key !== key) { box.key = key; box.replaceChildren(...now.games.map((g) => { const li = make('li', 'game'), two = make('div', 'two'); li.append(make('p', g.live ? 'at live' : 'at', g.when), two); for (const s of g.sides) { const b = make(can ? 'button' : 'div', 'team'); b.append(face(s.face), make('span', 'nm', s.name), make('span', 'pays', s.pays), make('b', 'chip', s.price)); if (can) { b.type = 'button'; b.onclick = (e) => { if (e.isTrusted && !twice()) tell(s.says); }; } two.append(b); } return li; })); } grow();
}
/** Two buttons at most. “Yes” isn't where they just pressed, so pressing twice by accident keeps the bet. */
function press() {
  const a = $('a'), b = $('b'), sure = mode === 'sure', does = now.sell ? now.sell.press : now.leave ? 'Leave the line' : '', on = (x, text) => { x.hidden = !text || !!away; if (text && x.textContent !== text) x.textContent = text; };
  on(a, sure ? 'Yes, cash out' : host?.openLinks && /^https?:\/\//.test(now.url) && 'See it'); on(b, sure ? 'Keep it' : host?.serverTools && does); $('row').hidden = a.hidden && b.hidden; grow();
}
function quiet(text) { const main = $('card'); main.className = 'quiet'; main.removeAttribute('aria-busy'); say(text); grow(); }

/* ---------- what they press ---------- */
let minute = 0, pressed = 0;
/** A finger that slips presses twice, and means it once. */
const twice = () => { const last = pressed; pressed = Date.now(); return pressed - last < 800; };
/** One thing at a time, however often it's pressed. */
async function once(f) { if (busy) return; busy = true; clearTimeout(minute); $('row').setAttribute('aria-busy', 'true'); try { await f(); } finally { busy = false; $('row').removeAttribute('aria-busy'); if (now) draw(); plan(); } }
const keep = () => { clearTimeout(minute); mode = ''; say(''); draw(); plan(); };
async function visit() { if (twice()) return; const r = await ask('ui/open-link', { url: now.url }).catch(() => ({ isError: true })); if (r.isError) say(`That didn’t open. Open ${name} from its icon to see it.`); }
/** Their agent didn't see that press, so it's told, for the next time they talk. */
const hear = (what, t) => { if (host.updateModelContext) ask('ui/update-model-context', { content: [{ type: 'text', text: `The customer pressed “${what}” on their ticket. ${t}` }] }).catch(() => {}); };
/** What it's worth right now, before they say yes. That price is good for a minute. */
const sure = () => once(async () => { if (!(await look())) { if (!away) say('The price didn’t come. Try again in a moment.'); } else if (now.sell) { mode = 'sure'; say(now.sell.sure); minute = setTimeout(keep, wait(60)); } });
const sell = () => once(async () => {
  mode = ''; const r = await use('practice_cash_out', { market: now.market, pick: now.side, why: 'You pressed “Cash out” on the ticket.' }, 40).catch(() => null), t = words(r), done = r && !r.isError;
  say(r ? t : 'It may have gone through, so look before you try again.', done); if (done) hear('Cash out', t); await look();
});
const tell = (text) => once(async () => { const r = await ask('ui/message', { role: 'user', content: [{ type: 'text', text }] }, 60).catch(() => null); say(!r ? 'Look at the chat to see if it went.' : r.isError ? `That wasn’t sent. You can type it: ${text}` : 'It goes on in the chat.'); });
const leave = () => once(async () => { const r = await use('leave_line', { order: now.ticket }).catch(() => null), t = words(r); say(!r ? 'It may have left the line, so look before you try again.' : r.isError ? t : ''); if (r && !r.isError) hear('Leave the line', t); await look(); });
$('a').onclick = (e) => { if (e.isTrusted) (mode === 'sure' ? sell : visit)(); }; $('b').onclick = (e) => { if (e.isTrusted) (mode === 'sure' ? keep : now.sell ? sure : leave)(); };

/* ---------- hello ---------- */
// The typeface comes with the page, because a card may not fetch one.
try { const f = new FontFace('Display', Uint8Array.from(atob($('letters').textContent), (c) => c.charCodeAt(0)), { weight: '100 900' }); document.fonts.add(f); f.load().then(grow, () => {}); } catch {}
new ResizeObserver(grow).observe(document.body);
const alone = () => { if (!now) quiet('This can’t be drawn here. The chat has it in words.'); };
ask('ui/initialize', { protocolVersion: '2026-01-26', appInfo: { name, version }, appCapabilities: { availableDisplayModes: ['inline'] } }).then((r) => {
  host = r.hostCapabilities ?? {}; dress(r.hostContext ?? {}); send({ method: 'ui/notifications/initialized', params: {} }); if (!now && $('card').className === 'quiet') { $('card').className = 'wait'; say('On its way'); } if (result) read(result); if (now) { press(); plan(); } grow();
}, alone);
setTimeout(() => { if (!host) alone(); }, wait(10));
