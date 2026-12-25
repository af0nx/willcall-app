// The picture of the league, drawn on this computer with the page's own letters. It has names and numbers, and nothing an AI wrote.
const W = 1200, H = 675, wine = '#5c1029', gold = '#ffc94a', pink = '#f3d3dc', paper = '#fff', ink = '#1f0f15', soft = '#6b545e';
const box = () => document.querySelector('canvas[data-card]');
/** One line that fits, a little smaller if it has to be, and cut with three dots if that isn't enough. */
function line(c, text, x, y, wide, weight, size, face, least = size * 0.6) {
  const set = (n) => { c.font = `${weight} ${n}px ${face}, sans-serif`; };
  let n = size; for (set(n); n > least && c.measureText(text).width > wide; set(n)) n -= 1;
  let t = text; while (t && c.measureText(t).width > wide) t = t.slice(0, -2).trimEnd() + '…';
  c.fillText(t, x, y); return c.measureText(t).width;
}
/** The title on two lines at most, as big as it goes. */
function title(c, text, x, y, wide) {
  for (let n = 78; n >= 44; n -= 2) {
    c.font = `800 ${n}px Display, sans-serif`; const rows = ['']; for (const w of text.split(' ')) { const t = `${rows.at(-1)} ${w}`.trim(); if (c.measureText(t).width <= wide || !rows.at(-1)) rows[rows.length - 1] = t; else rows.push(w); }
    if (rows.length === 1 || (rows.length === 2 && n <= 60) || n === 44) { rows.slice(0, 2).forEach((r, i) => c.fillText(r, x, y + n * 0.8 + i * n)); return y + rows.slice(0, 2).length * n; }
  }
}
/** The page's ticket, small. */
function mark(c, x, y, s) { c.save(); c.translate(x, y); c.scale(s / 48, s / 48); c.fillStyle = gold; c.fill(new Path2D('M4 5H44V24L34.5 44L24 26L13.5 44L4 24Z')); c.fillStyle = wine; for (const i of [9.5, 16.75, 24, 31.25, 38.5]) { c.beginPath(); c.arc(i, 13, 1.9, 0, 7); c.fill(); } c.restore(); }
async function draw() {
  const el = box(); if (!el || el.done === el.dataset.card) return; el.done = el.dataset.card;
  const d = JSON.parse(el.dataset.card), c = el.getContext('2d'); await Promise.all(['800 40px Display', '700 30px Text', '450 20px Text'].map((f) => document.fonts.load(f).catch(() => {})));
  c.textBaseline = 'alphabetic'; c.textAlign = 'left'; c.fillStyle = wine; c.fillRect(0, 0, W, H);
  c.fillStyle = '#fff'; const low = title(c, d.title, 60, 44, 1080); c.fillStyle = pink; line(c, d.under, 60, low + 36, 1080, 450, 25, 'Text');
  // The ticket: paper, with a bite out of each side where it tears.
  const top = low + 62, end = H - 88, tall = end - top, n = d.rows.length, step = Math.min(66, (tall - 24) / n);
  c.fillStyle = paper; c.beginPath(); c.roundRect(60, top, 1080, tall, 14); c.fill(); c.fillStyle = wine; for (const x of [60, 1140]) { c.beginPath(); c.arc(x, top + tall / 2, 15, 0, 7); c.fill(); }
  c.strokeStyle = '#d9c3cb'; c.lineWidth = 2; c.setLineDash([2, 8]); c.lineCap = 'round'; c.beginPath(); c.moveTo(818, top + 14); c.lineTo(818, end - 14); c.stroke(); c.setLineDash([]);
  const size = Math.min(34, step * 0.62), start = top + (tall - step * n) / 2;
  d.rows.forEach((r, i) => {
    // Before a game is over nobody has a place, and the names move up to the edge.
    const y = start + step * (i + 0.5) + size * 0.34, first = r.place === '1', x = r.place ? 156 : 96; c.textAlign = 'left'; c.fillStyle = first ? '#a06f00' : soft; line(c, r.place, 96, y, 50, 800, size * 1.15, 'Display'); c.fillStyle = ink; line(c, r.name, x, y, 636 - x, first ? 700 : 550, size, 'Text');
    c.textAlign = 'right'; c.fillStyle = soft; line(c, r.record, 786, y, 130, 450, size * 0.8, 'Text'); c.fillStyle = ink; line(c, r.money, 974, y, 140, 800, size * 1.15, 'Display'); c.fillStyle = r.up > 0 ? '#0a7547' : r.up < 0 ? '#b8330f' : soft; line(c, r.gain, 1110, y, 126, 650, size * 0.8, 'Text');
  });
  c.textAlign = 'left'; c.fillStyle = '#fff'; line(c, d.luck, 60, H - 48, 850, 550, 21, 'Text'); c.fillStyle = pink; line(c, d.code ? `${d.foot}. ${d.code}` : d.foot, 60, H - 20, 850, 450, 18, 'Text');
  mark(c, 962, H - 70, 46); c.fillStyle = '#fff'; line(c, 'Willcall', 1016, H - 36, 130, 850, 37, 'Display');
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
