// Draws a picture people can post: a ticket with a few numbers on it. Everything happens in this browser, and nothing is sent anywhere.
// `frame`, `paper`, `face`, `wrap` and `stamp` know nothing about weeks or agents, so another picture can use them too. The league's does.
const INK = '#1f0f15', MUT = '#6b545e', VELVET = '#5c1029', GOLD = '#ffc94a', UP = '#0a7547', DOWN = '#b8330f', DISPLAY = 'Display, Impact, sans-serif', TEXT = 'Text, system-ui, sans-serif';
export const say = (c, text, x, y, font, color, side = 'left', most) => { c.font = font; c.fillStyle = color; c.textAlign = side; c.textBaseline = 'alphabetic'; let t = text; if (most && c.measureText(t).width > most) { while (t.length > 1 && c.measureText(t + '…').width > most) t = t.slice(0, -1); t = t.trimEnd() + '…'; } c.fillText(t, x, y); return c.measureText(t).width; };
/** A ticket with its corners punched out, and two bites where it tears. */
export function paper(c, x, y, w, h, tear, r = 28, color = '#fff8f5') {
  c.save(); c.beginPath(); c.moveTo(x + r, y); c.lineTo(x + w - r, y); c.arc(x + w, y, r, Math.PI, Math.PI / 2, true); c.lineTo(x + w, tear - r); c.arc(x + w, tear, r, -Math.PI / 2, Math.PI / 2, true); c.lineTo(x + w, y + h - r); c.arc(x + w, y + h, r, -Math.PI / 2, Math.PI, true);
  c.lineTo(x + r, y + h); c.arc(x, y + h, r, 0, -Math.PI / 2, true); c.lineTo(x, tear + r); c.arc(x, tear, r, Math.PI / 2, -Math.PI / 2, true); c.lineTo(x, y + r); c.arc(x, y, r, Math.PI / 2, 0, true); c.closePath(); c.fillStyle = color; c.fill();
  c.strokeStyle = '#d9b9c2'; c.lineWidth = 5; c.lineCap = 'round'; c.setLineDash([0, 17]); c.beginPath(); c.moveTo(x + r + 22, tear); c.lineTo(x + w - r - 14, tear); c.stroke(); c.restore();
}
/** The same face as on the pages: shapes in a square of 48, and maybe letters. */
export function face(c, f, x, y, size) {
  c.save(); c.translate(x, y); c.scale(size / 48, size / 48); for (const [color, d] of f.s) { c.fillStyle = color; c.fill(new Path2D(d)); }
  if (f.w) { c.font = `800 ${f.w.length < 3 ? 25 : f.w.length === 3 ? 22 : 17}px ${DISPLAY}`; c.fillStyle = f.i; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(f.w, 24, 25.5); } c.restore();
}
/** Text on as many lines as it takes, smaller if that's more than `most`. Gives back where the last line is. */
export function wrap(c, text, x, y, w, size, most, color = INK) {
  for (; ; size -= 4) { c.font = `800 ${size}px ${DISPLAY}`; const l = ['']; for (const t of text.split(' ')) { const s = (l.at(-1) + ' ' + t).trim(); if (c.measureText(s).width <= w || !l.at(-1)) l[l.length - 1] = s; else l.push(t); }
    if (l.length > most && size > 36) continue; c.fillStyle = color; c.textAlign = 'left'; c.textBaseline = 'alphabetic'; l.forEach((s, i) => c.fillText(s, x, y + size * .8 + i * size * 1.02)); return y + size * .8 + (l.length - 1) * size * 1.02; }
}
/** A rubber stamp, a little crooked, with its middle at x and y. */
export function stamp(c, text, x, y, size = 50, color = '#9c1c43') {
  c.save(); c.translate(x, y); c.rotate(-.13); c.globalAlpha = .88; c.font = `850 ${size}px ${DISPLAY}`; const w = c.measureText(text.toUpperCase()).width + size * .9, h = size * 1.55; c.strokeStyle = color; c.lineWidth = size * .11; c.beginPath(); c.roundRect(-w / 2, -h / 2, w, h, size * .22); c.stroke(); c.lineWidth = size * .04; c.beginPath(); c.roundRect(-w / 2 + size * .17, -h / 2 + size * .17, w - size * .34, h - size * .34, size * .12); c.stroke();
  c.fillStyle = color; c.textAlign = 'center'; c.textBaseline = 'middle'; c.fillText(text.toUpperCase(), 0, size * .05); c.restore();
}
/** The biggest size, up to `size`, at which the text fits. */
const fit = (c, text, w, size) => { for (; size > 40; size -= 6) { c.font = `850 ${size}px ${DISPLAY}`; if (c.measureText(text).width <= w) break; } return size; };
/** What every picture has around the ticket: the awning, our name, and that the money is made up. `p`: `app`, `me`, the face of whoever posts it, and `top` and `low` for a picture that isn't about practice. */
export function frame(c, p) {
  const W = 1080, H = 1350, x = 54; c.fillStyle = VELVET; c.fillRect(0, 0, W, H); c.fillStyle = '#430b1e'; for (let i = 0; i <= W; i += 45) { c.beginPath(); c.arc(i, 0, 22.5, 0, Math.PI); c.fill(); }
  c.save(); c.translate(x + 2, 62); c.scale(1.35, 1.35); c.fillStyle = GOLD; c.fill(new Path2D('M4 5H44V24L34.5 44L24 26L13.5 44L4 24Z')); c.fillStyle = VELVET; for (let i = 0; i < 5; i++) { c.beginPath(); c.arc(9.5 + i * 7.25, 13, 1.9, 0, 7); c.fill(); } c.restore();
  say(c, p.app, x + 80, 116, `850 62px ${DISPLAY}`, '#fff'); say(c, p.top ?? 'Practice money, real prices', W - x, 112, `600 30px ${TEXT}`, '#f3d3dc', 'right'); say(c, p.low ?? 'None of this is real money. Prices from Polymarket US.', x, H - 38, `450 28px ${TEXT}`, '#f3d3dc'); face(c, p.me, W - x - 56, H - 78, 56);
}
/** The whole thing, 1080 by 1350. */
export function draw(c, p) {
  const W = 1080, H = 1350, x = 54, w = W - 2 * x, top = 158, h = H - top - 92, in_ = x + 56, wide = w - 112, n = p.rows.length, each = Math.min(128, (p.big ? 450 : 660) / Math.max(n, 1)), tear = top + h - 92 - n * each - 40;
  frame(c, p); paper(c, x, top, w, h, tear); say(c, p.head, in_, top + 76, `650 32px ${TEXT}`, MUT); say(c, p.when, W - in_, top + 76, `450 30px ${TEXT}`, MUT, 'right');
  const y = wrap(c, p.line, in_, top + 112, wide, p.big ? 78 : 104, p.big ? 3 : 4); if (p.big) {
    // Over the stamp when there's room, and next to it when the rows leave little.
    const gap = tear - y, over = fit(c, p.big, wide, Math.min(290, (gap - 175) * 1.05)), beside = fit(c, p.big, wide - 420, Math.min(200, gap - 50)), s = Math.max(over, beside); say(c, p.big, in_ - 6, over < beside ? y + gap / 2 + 10 + s * .37 : y + 62 + s * .8, `850 ${s}px ${DISPLAY}`, p.up ? UP : DOWN); }
  p.rows.forEach((r, i) => { const t = tear + 38 + i * each, s = Math.min(100, each - 18); face(c, r.face, in_, t, s); const m = say(c, r.c, W - in_, t + s * .72, `800 ${s * .68}px ${DISPLAY}`, r.up ? UP : DOWN, 'right'); say(c, r.a, in_ + s + 24, t + s * .44, `800 ${s * .56}px ${DISPLAY}`, INK, 'left', wide - m - s - 60); say(c, r.b, in_ + s + 24, t + s * .92, `450 ${s * .36}px ${TEXT}`, MUT, 'left', wide - m - s - 60); });
  say(c, p.foot, in_, top + h - 40, `450 29px ${TEXT}`, MUT, 'left', wide); stamp(c, p.stamp, W - in_ - 150, tear - 74, 50);
}
/** Draws it on the page's canvas, and makes its buttons work. */
export async function start(canvas, paint = draw, p = JSON.parse(canvas.dataset.picture)) {
  const file = () => new Promise((r) => canvas.toBlob(r, 'image/png')), $ = (s) => document.querySelector(s), told = (t, bad) => { const l = $('#say'), x = document.createElement('p'); x.textContent = t; if (bad) x.className = 'bad'; l.append(x); setTimeout(() => x.remove(), 5000); };
  await Promise.all([`800 80px Display`, `850 80px Display`, `450 30px Text`, `650 30px Text`].map((f) => document.fonts.load(f))).catch(() => {}); paint(canvas.getContext('2d'), p); canvas.dataset.ready = 'yes';
  $('[data-picture-save]').onclick = async () => { const a = document.createElement('a'), u = URL.createObjectURL(await file()); a.href = u; a.download = `${p.app} ${p.name}`.toLowerCase().replace(/[^a-z0-9]+/g, '-') + '.png'; a.click(); setTimeout(() => URL.revokeObjectURL(u), 60000); told('Saved with your downloads.'); };
  // Safari wants the promise itself, and not the picture a moment later.
  $('[data-picture-copy]').onclick = () => Promise.resolve().then(() => navigator.clipboard.write([new ClipboardItem({ 'image/png': file() })])).then(() => told('Copied. Paste it where you like.'), () => told('This browser can’t copy pictures. Save it instead.', true));
}
