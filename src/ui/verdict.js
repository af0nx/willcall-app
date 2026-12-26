// Draws “Was I good, or lucky?” for real bets: the verdict in big letters, and a hundred coins. The ticket and the frame are the ones every picture has.
import { frame, paper, say, start, wrap } from '/ui/picture.js';
const INK = '#1f0f15', MUT = '#6b545e', GOLD = '#ffc94a', EDGE = '#b07a00', UP = '#0a7547', DOWN = '#b8330f', DISPLAY = 'Display, Impact, sans-serif', TEXT = 'Text, system-ui, sans-serif';
/** A coin. The gold ones did as well as the person. */
function coin(c, x, y, r, on) { c.beginPath(); c.arc(x, y, r, 0, 7); c.fillStyle = on ? GOLD : '#f3e4e9'; c.fill(); c.lineWidth = r * .16; c.strokeStyle = on ? EDGE : '#d9b9c2'; c.stroke(); if (on) { c.beginPath(); c.arc(x, y, r * .62, 0, 7); c.lineWidth = r * .1; c.stroke(); } }
/** 1080 by 1350, like the others. */
function draw(c, p) {
  const W = 1080, H = 1350, x = 54, w = W - 2 * x, top = 158, h = H - top - 92, in_ = x + 56, wide = w - 112, tear = top + h - 150;
  frame(c, { ...p, top: 'Real bets', low: 'It only knows the bets I brought.' }); paper(c, x, top, w, h, tear); say(c, p.head, in_, top + 78, `650 36px ${TEXT}`, MUT);
  const y = wrap(c, p.word, in_, top + 108, wide, p.coins === null ? 210 : 176, p.coins === null ? 3 : 2);
  const z = wrap(c, p.line, in_, y + 40, wide, 58, 2, MUT);
  if (p.coins !== null) { const from = z + 46, tall = tear - 46 - from, cols = tall < 330 ? 20 : tall < 470 ? 17 : 15, rows = Math.ceil(100 / cols), step = Math.min(wide / cols, tall / rows), left = in_ + (wide - step * cols) / 2; for (let i = 0; i < 100; i++) coin(c, left + (i % cols + .5) * step, from + (Math.floor(i / cols) + .5) * step + (tall - rows * step) / 2, step * .39, i < p.coins); }
  const m = p.made ? say(c, p.made, W - in_, tear + 88, `850 76px ${DISPLAY}`, p.up ? UP : DOWN, 'right') : 0;
  say(c, p.bets, in_, tear + 80, `800 ${m ? 50 : 60}px ${DISPLAY}`, INK, 'left', wide - m - 30); say(c, p.foot, in_, tear + 122, `450 29px ${TEXT}`, MUT, 'left', wide);
}
export const show = (canvas) => start(canvas, draw, JSON.parse(canvas.dataset.verdict));
