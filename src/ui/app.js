// The app draws every page. This file sends buttons and forms, asks for the passkey, and keeps the page fresh.
import { soft } from '/ui/night.js';
const $ = (s, a = document) => a.querySelector(s), $$ = (s, a = document) => [...a.querySelectorAll(s)];
function say(text, bad, stay) { const p = document.createElement('p'); p.textContent = text; if (bad) { p.className = 'bad'; p.setAttribute('role', 'alert'); } p.onclick = () => p.remove(); $('#say').append(p); if (!stay) setTimeout(() => p.remove(), Math.max(5000, text.length * 75)); return p; }

/* ---------- passkeys ---------- */
const raw = (s) => Uint8Array.from(atob(s.replaceAll('-', '+').replaceAll('_', '/')), (c) => c.charCodeAt(0));
const text = (b) => btoa(String.fromCharCode(...new Uint8Array(b))).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
const list = (l) => l.map((id) => ({ type: 'public-key', id: raw(id) }));
function plain(e) { throw Error({ NotAllowedError: 'No passkey was used. Nothing changed.', AbortError: 'No passkey was used. Nothing changed.', InvalidStateError: 'You already have a passkey here.', SecurityError: 'Passkeys only work when this page is open as localhost.', NotSupportedError: 'This browser can’t make a passkey. Try Chrome, Edge or Safari.' }[e.name] || 'This browser couldn’t use a passkey. Try Chrome, Edge or Safari.'); }
const can = () => { if (!window.PublicKeyCredential) throw Error('This browser can’t use passkeys. Try Chrome, Edge or Safari.'); };
/** A yes to one exact thing. What it's for is inside the question, so it can't be used for anything else. */
async function prove(q) {
  can(); const c = await navigator.credentials.get({ publicKey: { challenge: raw(q.challenge), rpId: q.rp, allowCredentials: list(q.have), userVerification: 'required', timeout: 120000 } }).catch(plain), a = c.response;
  return text(new TextEncoder().encode(JSON.stringify({ id: text(c.rawId), client: text(a.clientDataJSON), auth: text(a.authenticatorData), sig: text(a.signature) })));
}
async function make() {
  can(); const q = await send('/api/passkey/new', {});
  const c = await navigator.credentials.create({ publicKey: { challenge: raw(q.challenge), rp: q.rp, user: { ...q.user, id: raw(q.user.id) }, pubKeyCredParams: [-7, -257].map((alg) => ({ type: 'public-key', alg })), authenticatorSelection: { residentKey: 'preferred', userVerification: 'required' }, excludeCredentials: list(q.have), attestation: 'none', timeout: 240000 } }).catch(plain), a = c.response;
  return send('/api/passkey/add', { id: text(c.rawId), client: text(a.clientDataJSON), auth: text(a.getAuthenticatorData()), alg: a.getPublicKeyAlgorithm(), key: text(a.getPublicKey()) });
}

/* ---------- buttons and forms ---------- */
async function send(url, data, yes) {
  const r = await fetch(url, { method: 'POST', headers: { 'content-type': 'application/json', ...(yes ? { 'x-passkey': yes } : {}) }, body: JSON.stringify(data), signal: AbortSignal.timeout(25000) }).catch(() => { throw Error('We didn’t get an answer, so we can’t say if that went through. Look at your account before you try again.'); }), j = await r.json().catch(() => ({}));
  if (r.ok) return j;
  if (j.prove && !yes) return send(url, data, await prove(j.prove));
  throw Error(j.error || (r.status < 500 ? 'Check what you typed and try again.' : 'Something broke here. Look at your account before you try again.'));
}
const kinds = { num: (v) => (v === '' ? undefined : +v), cents: (v) => (v === '' ? undefined : +v / 100) };
function body(el) {
  const o = JSON.parse(el.dataset.body || '{}');
  if (el.matches('form')) for (const f of el.elements) { if (!f.dataset.j || (f.type === 'radio' && !f.checked)) continue; const [k, kind] = f.dataset.j.split(':'), v = f.value.trim(), x = kind ? kinds[kind](v.replace(/[$,¢]/g, '')) : v; if (x !== undefined && x !== '') o[k] = x; }
  return o;
}
function sure(t, b) { const d = $('#ask'); $('p', d).textContent = t; $('.go', d).textContent = b.textContent.trim(); d.returnValue = ''; d.showModal(); return new Promise((r) => d.addEventListener('close', () => r(d.returnValue === 'yes'), { once: true })); }
/** The program is gone, so nothing on this page works anymore. */
function over() { const h = document.createElement('h1'), p = document.createElement('p'), d = document.createElement('div'); h.textContent = 'Willcall is closed'; h.tabIndex = -1; p.textContent = 'You can close this window. Open Willcall again whenever you like: your account is saved on this computer.'; d.className = 'stack'; d.append(h, p); $('#main').replaceChildren(d); for (const x of $$('.bar nav, footer')) x.remove(); $('#say').replaceChildren(); h.focus(); }
/** Once, however many times it's pressed. */
async function act(el, go) {
  if (el.busy) return; const b = el.matches('form') ? $('[type=submit]', el) : el;
  if (el.dataset.ask && !(await sure(el.dataset.ask, b))) return;
  el.busy = true; b.setAttribute('aria-busy', 'true');
  try { const j = await go(), yes = el.dataset.do?.startsWith('/api/yes/'); if (j.say && !yes) say(j.say); if (j.go) { location.href = j.go; return; } if (el.matches('form')) { el.used = false; if ('clear' in el.dataset) el.reset(); } if (el.dataset.do !== '/api/quit') { await fresh(true); /* the ticket on the page says the same, so then it's only said out loud */ if (yes && j.say) say(j.say).classList.toggle('sr', !!$('main .tk')); } else { closed = true; over(); } } catch (e) { say(e.message, true); if (el.dataset.do?.startsWith('/api/yes/')) fresh(true); } finally { el.busy = false; b.removeAttribute('aria-busy'); }
}
document.addEventListener('click', (e) => {
  const b = e.target.closest('button'); if (!b) return;
  if ('passkey' in b.dataset) act(b, make); else if (b.dataset.copy) navigator.clipboard.writeText(b.dataset.copy).then(() => say('Copied.'), () => say('Select the text and copy it.', true)); else if (b.dataset.do) act(b, () => send(b.dataset.do, body(b)));
});
document.addEventListener('submit', (e) => { const f = e.target; if (f.dataset.do) { e.preventDefault(); if ('notify' in f.dataset && window.Notification?.permission === 'default') Notification.requestPermission().catch(() => {}); act(f, () => send(f.dataset.do, body(f))); } });
document.addEventListener('input', (e) => { if (e.target.form?.dataset.do) e.target.form.used = true; });

/* ---------- the money, point by point ---------- */
document.addEventListener('pointermove', (e) => {
  const f = e.target.closest?.('.money'); for (const x of $$('.money.on')) if (x !== f) { x.classList.remove('on'); $('.read', x).textContent = x.now; } if (!f) return;
  const b = $('.plot', f).getBoundingClientRect(), at = (e.clientX - b.left) / b.width, l = JSON.parse(f.dataset.money), p = l.reduce((a, c) => Math.abs(c[0] - at) < Math.abs(a[0] - at) ? c : a), t = $('.read', f);
  f.now ??= t.textContent; t.textContent = p[1]; $('.cross', f).setAttribute('d', `M${p[0] * 1000} 0V100`); f.classList.add('on');
});

/* ---------- keeping the page fresh ---------- */
let last = Date.now(), closed = false, lost = null;
/** The same button or link on the new page, so the keyboard stays where it was. */
function spot(el, main) { if (!el || !main.contains(el)) return null; const l = $$('a, button, summary', main).filter((x) => same(x, el)); return [el.cloneNode(), l.indexOf(el)]; }
const same = (a, b) => a.tagName === b.tagName && a.dataset.do === b.dataset.do && a.dataset.body === b.dataset.body && a.getAttribute('href') === b.getAttribute('href');
async function fresh(now) {
  const main = $('#main'); if (!now && ($('dialog[open]') || $('[aria-busy]', main))) return;
  try {
    const r = await fetch(location.href, { signal: AbortSignal.timeout(10000) }), d = new DOMParser().parseFromString(await r.text(), 'text/html'), m = $('main', d); last = Date.now();
    if (lost) { lost.remove(); lost = null; main.classList.remove('stale'); }
    if (m && m.innerHTML !== main.innerHTML) { const f = spot(document.activeElement, main); soft(main, m, now); name = d.title; if (!$('#told')?.key) document.title = name; if (f && !(main.contains(document.activeElement) && same(document.activeElement, f[0]))) $$('a, button, summary', main).filter((x) => same(x, f[0]))[f[1]]?.focus(); }
  } catch { last = Date.now(); if (!lost) { main.classList.add('stale'); lost = say('Willcall isn’t answering, so this page is old. If you closed it, open it again.', true, true); } }
}
setInterval(() => { const s = +$('#main').dataset.live; if (s && !closed && !document.hidden && Date.now() - last > s * 1000) { last = Date.now(); fresh(); } }, 500);

/* ---------- “Tell me when” ---------- */
let name = document.title;
/** At the top of the page, in its title, and once from the browser itself if they allowed it. */
async function told() {
  const box = $('#told'); if (!box || closed) return; let l; try { const r = await fetch('/told', { signal: AbortSignal.timeout(8000) }); if (!r.ok) return; l = await r.json(); } catch { return; }
  const key = l.map((x) => x.id).join(); if (key === box.key) return; box.key = key; document.title = l.length ? `(${l.length}) ${l[0].text}` : name;
  box.replaceChildren(...l.map((x) => { const p = document.createElement('p'), a = document.createElement('a'), b = document.createElement('button'); a.href = x.go; a.textContent = x.text; b.type = 'button'; b.className = 'btn small'; b.textContent = 'Got it'; b.onclick = () => send(`/api/alerts/${x.id}/remove`, {}).then(told, (e) => say(e.message, true)); p.append(a, b); return p; }));
  let old = []; try { old = JSON.parse(localStorage.told || '[]'); localStorage.told = JSON.stringify(l.map((x) => x.id)); } catch {} if (window.Notification?.permission === 'granted') for (const x of l) if (!old.includes(x.id)) try { new Notification('Willcall', { body: x.text, tag: x.id }); } catch {}
}
told(); setInterval(told, 10000);
