// The first page's touch: the page changes without blinking, what happened shows once, and the keyboard finds the search.
const $$ = (s, a = document) => [...a.querySelectorAll(s)], still = matchMedia('(prefers-reduced-motion: reduce)');
const key = (n) => n.dataset?.key, alike = (a, b) => a.nodeName === b.nodeName && key(a) === key(b) && (a.id ?? '') === (b.id ?? '');
/** Classes we put on something while it moves. The next version of the page doesn't know them. */
const MOVES = ['now', 'went-up', 'went-down'];
function dress(a, b) {
  for (const { name, value } of [...b.attributes]) { if (name === 'open') continue; const v = name === 'class' ? [value, ...MOVES.filter((c) => a.classList.contains(c))].join(' ') : value; if (a.getAttribute(name) !== v) a.setAttribute(name, v); }
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name) && !['open', 'aria-busy'].includes(name)) a.removeAttribute(name);
}
function flash(el, by) { el.classList.remove('went-up', 'went-down'); void el.offsetWidth; const c = by > 0 ? 'went-up' : 'went-down'; el.classList.add(c); setTimeout(() => el.classList.remove(c), 1300); }
/** Turns `a` into `b`, touching only what changed. What's open stays open, and a form someone is filling in is left alone. `sent`: they just pressed something, so only what they typed elsewhere stays. */
function melt(a, b, sent) {
  if (a.nodeType !== 1) { if (a.data !== b.data) a.data = b.data; return; }
  // What's drawn on it is gone when it changes, so whoever draws gets a new one.
  if (a.nodeName === 'CANVAS' && !a.isEqualNode(b)) { a.replaceWith(b); return; }
  if (a.isEqualNode(b) || (a.matches('form') && (a.used || (!sent && a.contains(document.activeElement))))) return;
  if (a.dataset.n && b.dataset.n && a.dataset.n !== b.dataset.n) flash(a, b.dataset.n - a.dataset.n);
  // One they closed stays closed, until the program has a new reason to open it.
  if (a.nodeName === 'DETAILS') { if (b.open && !a.meant) a.open = true; a.meant = b.open; }
  dress(a, b); let at = a.firstChild;
  for (const n of [...b.childNodes]) {
    let o = at; while (o && !alike(o, n)) o = o.nextSibling;
    if (!o) { a.insertBefore(n, at); continue; }
    if (key(n) && o !== at) a.insertBefore(o, at); else { while (at !== o) { const x = at.nextSibling; at.remove(); at = x; } at = at.nextSibling; }
    melt(o, n, sent);
  }
  while (at) { const x = at.nextSibling; at.remove(); at = x; }
}
/** The page's next version. Whoever passes someone in a list is seen doing it. */
export function soft(main, next, sent) {
  const rows = () => new Map($$('.crew [data-key]', main).map((x) => [key(x), x.offsetTop])), was = rows(), order = [...was.keys()].join(); melt(main, next, sent); const is = rows();
  if (!still.matches && order !== [...is.keys()].join()) for (const x of $$('.crew [data-key]', main)) { const d = (was.get(key(x)) ?? is.get(key(x))) - is.get(key(x)); if (d) x.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], { duration: 480, easing: 'cubic-bezier(.2, .7, .2, 1)' }); }
  moments();
}
/** What the browser remembers of a moment: a number, so nothing about anyone's bets stays there after they delete the program and its folder. */
const mark = (x) => [...x.dataset.once].reduce((n, c) => Math.imul(n, 31) + c.codePointAt() | 0, 7);
/** What's new gets its one second, the first time it's seen and never again. */
export function moments() {
  let old = []; try { old = JSON.parse(localStorage.once || '[]'); } catch {} const l = $$('[data-once]').filter((x) => !old.includes(mark(x))); if (!l.length) return;
  for (const x of l) x.classList.add('now'); try { localStorage.once = JSON.stringify([...old, ...l.map(mark)].slice(-200)); } catch {}
}
moments();

/* ---------- small things ---------- */
for (const d of $$('details')) d.meant = d.open;
/** Something folded opens for whoever was sent there. */
function sent() { let x; try { x = document.getElementById(decodeURIComponent(location.hash.slice(1))); } catch {} if (x?.matches('details')) { x.open = true; x.scrollIntoView(); } }
sent(); addEventListener('hashchange', sent);
document.querySelector('.bar nav [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'center' });
document.addEventListener('keydown', (e) => { if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey || e.target.closest?.('input, select, textarea, dialog')) return; e.preventDefault(); const s = document.querySelector('main [name=q]'); if (s) { s.focus(); s.select(); } else location.href = '/markets?find'; });
if (location.search === '?find') document.querySelector('main [name=q]')?.focus();
const p = document.querySelector('canvas[data-picture]'); if (p) import('/ui/picture.js').then((m) => m.start(p));
if (document.querySelector('[data-bring]')) import('/ui/bring.js');
const q = document.querySelector('canvas[data-verdict]'); if (q) import('/ui/verdict.js').then((m) => m.show(q));
