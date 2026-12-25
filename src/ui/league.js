// The picture of the league, drawn on this computer: the same ticket as the app's other pictures, with everyone's face on it. It has names and numbers, and nothing an AI wrote.
import { say, frame, paper, face, stamp } from '/ui/picture.js';
const INK = '#1f0f15', MUT = '#6b545e', DISPLAY = 'Display, Impact, sans-serif', TEXT = 'Text, system-ui, sans-serif';
const box = () => document.querySelector('canvas[data-card]');
/** The words on as many lines as they need. */
function split(c, text, wide) { const l = ['']; for (const w of text.split(' ')) { const t = `${l.at(-1)} ${w}`.trim(); if (c.measureText(t).width <= wide || !l.at(-1)) l[l.length - 1] = t; else l.push(w); } return l; }
/** The same number of lines, all about as long, so the last one isn't a word on its own. */
function even(c, text, wide) { let l = split(c, text, wide); for (let w = wide - 20, n; w > wide / 3 && (n = split(c, text, w)).length === l.length; w -= 20) l = n; return l; }
/** The title, as big as it goes in the room there is. */
function title(c, text, x, y, wide, tall) {
  for (let n = 132; ; n -= 4) { const font = `800 ${n}px ${DISPLAY}`; c.font = font; const l = split(c, text, wide); if (n > 44 && (l.length * n * 1.02 > tall || l.some((t) => c.measureText(t).width > wide))) continue; even(c, text, wide).slice(0, 4).forEach((t, i) => say(c, t, x, y + n * 0.8 + i * n * 1.02, font, INK, 'left', wide)); return; }
}
/** One line in one size, smaller if it doesn't fit, and cut with three dots if that isn't enough. */
function line(c, text, x, y, wide, weight, size, color) { let n = size; do c.font = `${weight} ${n}px ${DISPLAY}`; while (c.measureText(text).width > wide && --n > size * 0.7); say(c, text, x, y, c.font, color, 'left', wide); }
async function draw() {
  const el = box(); if (!el || el.done === el.dataset.card) return; el.done = el.dataset.card;
  const d = JSON.parse(el.dataset.card), c = el.getContext('2d'); await Promise.all([`800 80px Display`, `850 80px Display`, `450 30px Text`, `650 30px Text`].map((f) => document.fonts.load(f))).catch(() => {});
  // The table above the tear, and under it what it's worth. The fewer players, the bigger the title.
  const x = 110, end = 970, tear = 1078, n = d.rows.length, each = Math.min(146, 580 / n), top = tear - 28 - each * n;
  frame(c, d); paper(c, 54, 158, 972, 1100, tear); say(c, d.head, x, 234, `650 32px ${TEXT}`, MUT); say(c, d.when, end, 234, `450 30px ${TEXT}`, MUT, 'right'); title(c, d.line, x, 268, end - x, top - 268 - 26);
  d.rows.forEach((r, i) => {
    // Before a game is over nobody has a place, and the faces move up to the edge.
    const mid = top + each * (i + 0.5), s = Math.min(108, each * 0.82), two = each > 100, at = x + (r.place ? 56 : 0), name = at + s + 22; if (r.place) say(c, r.place, x, mid + s * 0.2, `800 ${Math.min(56, s * 0.6)}px ${DISPLAY}`, r.place === '1' ? '#a06f00' : MUT); face(c, r.face, at, mid - s / 2, s);
    const m = say(c, r.money, end, mid + Math.min(62, s * 0.7) * 0.35, `800 ${Math.min(62, s * 0.7)}px ${DISPLAY}`, r.up > 0 ? '#0a7547' : r.up < 0 ? '#b8330f' : INK, 'right'), left = end - m - 26 - name;
    // With room to spare the record goes under the name. Without it, next to the money.
    if (two) { line(c, r.name, name, mid + 1, left, 800, 52, INK); say(c, r.record, name, mid + 40, `450 30px ${TEXT}`, MUT); } else { const w = say(c, r.record, end - m - 26, mid + s * 0.17, `450 ${Math.min(32, s * 0.48)}px ${TEXT}`, MUT, 'right'), size = Math.min(50, s * 0.66); line(c, r.name, name, mid + size * 0.35, left - w - 20, 800, size, INK); }
  });
  c.font = `450 29px ${TEXT}`; const l = even(c, d.luck, 520).slice(0, 3); l.forEach((t, i) => say(c, t, x, tear + 58 + i * 37, `450 29px ${TEXT}`, INK)); say(c, d.code, x, 1230, `450 23px ${TEXT}`, MUT); c.font = `850 50px ${DISPLAY}`; stamp(c, d.stamp, end - c.measureText(d.stamp.toUpperCase()).width / 2 - 8, tear + 62, 50);
}
const toast = (t, bad) => { const p = document.createElement('p'); p.textContent = t; if (bad) p.className = 'bad'; p.onclick = () => p.remove(); document.querySelector('#say').append(p); setTimeout(() => p.remove(), 6000); };
const png = (el) => new Promise((ok, no) => el.toBlob((b) => (b ? ok(b) : no(Error('empty'))), 'image/png'));
function save(el) { return png(el).then((b) => { const a = document.createElement('a'); a.href = URL.createObjectURL(b); a.download = JSON.parse(el.dataset.card).file; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 60000); }); }
document.addEventListener('click', async (e) => {
  const b = e.target.closest('[data-shot]'), el = box(); if (!b || !el) return; await draw();
  try { if (b.dataset.shot === 'copy') { await navigator.clipboard.write([new ClipboardItem({ 'image/png': png(el) })]); toast('Copied. Paste it anywhere.'); } else await save(el); } catch { try { await save(el); toast('This browser can’t copy pictures, so it’s in your downloads.'); } catch { toast('This browser can’t make the picture. A screenshot of the table works too.', true); } }
});
// The page puts a new table in when something changes, and that one has to be drawn too.
new MutationObserver(draw).observe(document.body, { childList: true, subtree: true });
draw();
