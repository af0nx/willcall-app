// A pretend chat that draws cards, written from the specification of MCP Apps (2026-01-26). The chat is a page, the card is in a frame inside a frame, each with an address of its own, and the card can reach nobody but the chat.
// It writes down everything the card says and complains when one speaks out of turn. Tools go to a real agent of the app. `cards.mjs` uses it, in the Chrome of `browser.mjs`.
import http from 'node:http'; import fs from 'node:fs';
const sleep = (t) => new Promise((r) => setTimeout(r, t));
/** What a chat has to allow a card that asked for nothing, and no more. A frame written in place has the policy of the page it's in. */
const POLICY = "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; media-src 'self' data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'self'";
const COLORS = { '--color-background-primary': 'light-dark(#ffffff, #2c2c30)', '--color-background-secondary': 'light-dark(#f3f3f5, #222225)', '--color-background-tertiary': 'light-dark(#fafafb, #18181b)', '--color-text-primary': 'light-dark(#17171a, #f7f7f8)', '--color-text-secondary': 'light-dark(#55555e, #b9b9c2)', '--color-text-success': 'light-dark(#1b6e3c, #6fcf97)', '--color-text-danger': 'light-dark(#a3271c, #ff9d8f)', '--color-border-secondary': 'light-dark(#17171a4d, #f7f7f84d)', '--color-border-tertiary': 'light-dark(#17171a26, #f7f7f826)', '--font-sans': 'system-ui, sans-serif', '--border-radius-md': '8px' };

/** The middle frame: it puts the card in a frame that has no address at all, and passes everything on, both ways. */
const between = () => {
  let card; const n = location.hash.slice(1), up = document.referrer; const say = (m) => parent.postMessage(m, '*');
  addEventListener('message', ({ source, data: m }) => {
    if (source === parent && m?.method === 'ui/notifications/sandbox-resource-ready') { card = document.createElement('iframe'); card.name = 'card-' + n; card.setAttribute('sandbox', m.params.sandbox); card.srcdoc = m.params.html; document.body.append(card); }
    else if (source === parent) card?.contentWindow.postMessage(m, '*'); else if (source === card?.contentWindow) say(m);
  });
  say({ jsonrpc: '2.0', method: 'ui/notifications/sandbox-proxy-ready', params: { up } });
};
/** The chat itself. `chat.cards[i]` has all the card said, what was wrong with it, and what it asked for. */
const page = (COLORS, OTHER) => {
  const cards = [], all = { openLinks: {}, serverTools: {}, message: { text: {} }, updateModelContext: { text: {} } }, sleep = (t) => new Promise((r) => setTimeout(r, t));
  const context = (c) => ({ theme: c.o.theme, styles: { variables: COLORS }, displayMode: 'inline', availableDisplayModes: ['inline', 'fullscreen'], containerDimensions: { width: c.o.width, maxHeight: 6000 }, locale: 'en-US', timeZone: 'America/New_York', platform: 'desktop', ...c.o.context });
  const send = (c, m) => c.frame.contentWindow.postMessage({ jsonrpc: '2.0', ...m }, OTHER), note = (c, method, params) => send(c, { method, params });
  /** What came of the tool, the way this chat passes it on: whole, only the words, or the data as if it were words. */
  const passed = (c, r) => { const { structuredContent: d, ...rest } = structuredClone(r); return c.o.pass === 'words' ? rest : c.o.pass === 'text' && d ? { ...rest, content: [{ type: 'text', text: JSON.stringify(d) }] } : r; };
  const give = (c, r) => note(c, 'ui/notifications/tool-result', passed(c, r)), tell = (c) => { note(c, 'ui/notifications/tool-input', { arguments: c.o.input ?? {} }); if (c.o.result) give(c, c.o.result); };
  const does = {
    'ui/initialize': async (c, p) => { if (p?.protocolVersion !== '2026-01-26' || !p.appInfo?.name || !p.appInfo?.version || !p.appCapabilities) c.wrong.push(['hello', p]); if (c.o.early) tell(c); if (c.o.slow) await sleep(c.o.slow); return { protocolVersion: '2026-01-26', hostInfo: { name: 'pretend-chat', version: '1' }, hostCapabilities: c.o.can ?? all, hostContext: context(c) }; },
    'tools/call': async (c, p) => { if (!(c.o.can ?? all).serverTools) c.wrong.push(['a tool nobody offered', p]); c.calls.push(p); if (c.o.refuse?.includes('tools')) return null; const r = await fetch('/call', { method: 'POST', body: JSON.stringify(p) }).then((r) => r.json()); if (c.o.again) setTimeout(() => tell(c), 5); return r.result && passed(c, r.result); },
    'ui/open-link': async (c, p) => { if (!(c.o.can ?? all).openLinks) c.wrong.push(['a link nobody offered', p]); c.links.push(p.url); return c.o.refuse?.includes('links') ? { isError: true } : {}; },
    'ui/message': async (c, p) => { if (!(c.o.can ?? all).message) c.wrong.push(['a message nobody offered', p]); c.said.push(p); return c.o.refuse?.includes('message') ? { isError: true } : {}; },
    'ui/update-model-context': async (c, p) => { c.context.push(p); return {}; },
  };
  addEventListener('message', async ({ source, origin, data: m }) => {
    const c = cards.find((c) => c.frame.contentWindow === source); if (!c || origin !== OTHER) return;
    if (m.method === 'ui/notifications/sandbox-proxy-ready') { c.html = 1; note(c, 'ui/notifications/sandbox-resource-ready', { html: c.o.html, sandbox: 'allow-scripts allow-forms' }); return; }
    c.log.push(m); if (m.jsonrpc !== '2.0') c.wrong.push(['not the protocol', m]);
    if (m.method === undefined) { c.asks.get(m.id)?.(m); return; }
    // The card says hello, hears back, says it's ready, and only then anything else.
    const step = m.method === 'ui/initialize' ? 0 : m.method === 'ui/notifications/initialized' ? 1 : 2; if (step !== Math.min(c.step, 2)) c.wrong.push(['out of turn', m.method, c.step]); if (step < 2) c.step = step === 0 ? .5 : 2;
    if (c.o.mute) return;
    if (m.method === 'ui/notifications/initialized') { if (!c.o.early) { await sleep(c.o.later ?? 0); tell(c); } return; }
    if (m.method === 'ui/notifications/size-changed') { if (!(m.params.height > 0 && m.params.width > 0)) c.wrong.push(['size', m.params]); c.frame.style.height = m.params.height + 'px'; return; }
    if (m.id === undefined) { c.wrong.push(['nobody knows', m.method]); return; }
    const f = does[m.method]; if (!f) c.wrong.push(['nobody knows', m.method]); const r = f ? await f(c, m.params) : null; if (step === 0) c.step = 1; send(c, r ? { id: m.id, result: r } : { id: m.id, error: { code: -32000, message: 'Denied' } });
  });
  window.chat = {
    cards, open(o) { const c = { o: { width: 700, theme: 'light', ...o }, log: [], wrong: [], calls: [], links: [], said: [], context: [], asks: new Map(), step: 0 }, f = document.createElement('iframe'); f.sandbox = 'allow-scripts allow-same-origin'; f.style.width = c.o.width + 'px'; f.src = `${OTHER}/#${cards.length}`; c.frame = f; cards.push(c); document.documentElement.style.colorScheme = c.o.theme; document.querySelector('main').append(f); f.scrollIntoView({ block: 'center' }); return cards.length - 1; },
    give: (i, r) => give(cards[i], r), note: (i, method, params) => note(cards[i], method, params), ask: (i, method, params = {}) => new Promise((r) => { const id = 'chat-' + Math.random(); cards[i].asks.set(id, r); send(cards[i], { id, method, params }); }),
    /** Someone who isn't the chat, talking to the card. */
    stranger: (i, m) => cards[i].frame.contentWindow.frames[0].postMessage({ jsonrpc: '2.0', ...m }, '*'),
  };
};
const doc = (title, style, f, ...args) => `<!doctype html><html lang="en"><meta charset="utf-8"><title>${title}</title><link rel="icon" href="data:,"><style>${style}</style><body><main></main><script>(${f})(${args.map((x) => JSON.stringify(x)).join()})</script>`;

/** `ws`: the address of a Chrome that's running. `ask`: how a program asks the app something, over its own line. */
export async function chat({ port, ws, ask }) {
  const calls = [], C = { ask, calls, errors: [] }, OTHER = `http://localhost:${port + 1}`, serve = (p, h, f) => new Promise((r) => { const s = http.createServer(f); s.listen(p, h, () => r(s)); });
  const one = await serve(port, '127.0.0.1', async (q, r) => {
    if (q.method !== 'POST') { r.setHeader('content-type', 'text/html'); r.end(doc('A pretend chat', 'body { margin: 0; background: light-dark(#fafafb, #18181b) } main { display: grid; gap: 24px; padding: 20px; justify-items: start } iframe { border: 0; height: 60px }', page, COLORS, OTHER)); return; }
    let b = ''; for await (const x of q) b += x; const p = JSON.parse(b), a = await C.ask('tools/call', p).catch(() => ({ error: {} })); calls.push({ ...p, said: a.result?.content?.[0]?.text, at: Date.now() }); r.end(JSON.stringify({ result: a.result }));
  });
  const two = await serve(port + 1, 'localhost', (q, r) => { r.setHeader('content-type', 'text/html'); r.setHeader('content-security-policy', POLICY); r.end(doc('Between', ':root { color-scheme: light dark } html, body, main { margin: 0; height: 100% } main { display: none } iframe { border: 0; width: 100%; height: 100%; display: block }', between)); });

  /* eyes and hands: a window of its own, and everything that runs in its frames, wherever Chrome puts them */
  const S = new WebSocket(ws), wait = new Map(), rooms = []; let n = 0; await new Promise((r) => { S.onopen = r; });
  const cdp = (method, params = {}, sessionId) => new Promise((r, x) => { const id = ++n; wait.set(id, [r, x]); S.send(JSON.stringify({ id, method, params, sessionId })); });
  const watch = (s) => Promise.all([cdp('Runtime.enable', {}, s), cdp('Log.enable', {}, s), cdp('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }, s)]).catch(() => {});
  S.onmessage = (m) => {
    const d = JSON.parse(m.data), p = d.params; if (d.id) { const w = wait.get(d.id); wait.delete(d.id); d.error ? w[1](Error(d.error.message)) : w[0](d.result); return; }
    if (d.method === 'Target.attachedToTarget' && d.sessionId) watch(p.sessionId); if (d.method === 'Runtime.executionContextCreated') rooms.push({ s: d.sessionId, id: p.context.id }); if (d.method === 'Runtime.executionContextDestroyed') { const i = rooms.findIndex((r) => r.s === d.sessionId && r.id === p.executionContextId); if (i >= 0) rooms.splice(i, 1); }
    if (d.method === 'Runtime.exceptionThrown') C.errors.push(p.exceptionDetails.exception?.description ?? p.exceptionDetails.text); if (d.method === 'Log.entryAdded' && p.entry.level === 'error') C.errors.push(p.entry.text); if (d.method === 'Runtime.consoleAPICalled' && p.type === 'error') C.errors.push(p.args.map((a) => a.value ?? a.description).join(' '));
  };
  const { targetId } = await cdp('Target.createTarget', { url: 'about:blank', newWindow: true }), top = (await cdp('Target.attachToTarget', { targetId, flatten: true })).sessionId; await watch(top); await cdp('Page.enable', {}, top);
  const evaluate = async (f, args, s, contextId) => { const r = await cdp('Runtime.evaluate', { expression: `(${f})(...${JSON.stringify(args)})`, awaitPromise: true, returnByValue: true, contextId }, s); if (r.exceptionDetails) throw Error(r.exceptionDetails.exception?.description ?? 'it failed'); return r.result.value; };
  /** The page of the chat. */
  C.top = (f, ...args) => evaluate(f, args, top);
  /** Inside a card, as if we were in it. Nobody else can be. */
  C.js = async (i, f, ...args) => { for (let t = 0; t < 100; t++) { for (const r of [...rooms]) if (await evaluate((n) => window.name === n && !!document.body, ['card-' + i], r.s, r.id).catch(() => false)) return evaluate(f, args, r.s, r.id); await sleep(50); } throw Error('there’s no card ' + i); };
  C.start = async (width = 760, height = 1000) => { await cdp('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 0, mobile: false }, top); rooms.length = 0; await cdp('Page.navigate', { url: `http://127.0.0.1:${port}/` }, top); for (let i = 0; i < 100 && !(await C.top(() => !!window.chat).catch(() => 0)); i++) await sleep(50); };
  /** A tool was used in the conversation, and this is its card. `o`: what's odd about this chat. */
  C.open = async (o = {}) => { C.html ??= (await C.ask('resources/read', { uri: o.uri ?? (await C.ask('resources/list')).result.resources[0].uri })).result.contents[0].text; return C.top((o) => window.chat.open(o), { html: C.html, ...o }); };
  /** Uses a tool the way the program of the chat does, and opens its card. */
  C.use = async (name, input, o) => { const r = await C.ask('tools/call', { name, arguments: input }); return { r: r.result, i: await C.open({ input, result: r.result, ...o }) }; };
  C.card = (i) => C.top((i) => { const { log, wrong, calls, links, said, context, frame } = window.chat.cards[i]; return { log, wrong, calls, links, said, context, height: frame.offsetHeight }; }, i);
  /** What it says to a person, without the letters in the faces. */
  C.text = (i) => C.js(i, () => { const l = [...document.querySelectorAll('svg')]; for (const s of l) s.style.display = 'none'; const t = document.body.innerText; for (const s of l) s.style.display = ''; return t.replace(/\s+/g, ' ').replace(/ ([.,])/g, '$1').trim(); });
  /** Until the card says that, and what it said last. */
  C.until = async (i, ok, ms = 15000) => { let t = ''; for (const end = Date.now() + ms; Date.now() < end; await sleep(60)) { t = await C.text(i).catch(() => ''); if (ok.test(t)) break; } return t; };
  /** A real press, on the button that says that, once the frame is high enough to show it. `times`: twice, for a hand that slips. */
  C.tap = async (i, text, times = 1) => {
    // The typeface arrives and the card moves, or it grows and a slow computer's window learns of it late, and then a press lands beside the button. So it's pressed once it has stood still with the pointer on it, like a person would.
    const find = () => C.js(i, (text) => { const b = [...document.querySelectorAll('button')].find((b) => b.innerText.replace(/\s+/g, ' ').includes(text) && b.offsetParent && b.parentNode.getAttribute('aria-busy') !== 'true'), r = b?.getBoundingClientRect(); return r && r.bottom <= innerHeight + 1 ? { x: r.x + r.width / 2, y: r.y + r.height / 2, over: b.matches(':hover') } : null; }, text);
    let b, was, to; for (let t = 0; t < 150; t++) {
      b = await find(); if (b && was && b.over && Math.hypot(b.x - was.x, b.y - was.y) < 1) break; was = b;
      if (b) { const f = await C.top((i, y) => { const f = window.chat.cards[i].frame, at = f.getBoundingClientRect().y + y; if (at < 30 || at > innerHeight - 30) scrollBy(0, at - innerHeight / 2); const r = f.getBoundingClientRect(); return [r.x, r.y]; }, i, b.y); to = { x: f[0] + b.x, y: f[1] + b.y }; await cdp('Input.dispatchMouseEvent', { type: 'mouseMoved', ...to }, top); } await sleep(60);
    }
    if (!b?.over) throw Error(`no button “${text}” ${b ? 'that anyone can press ' : ''}on: ${await C.text(i)}`);
    for (let k = 1; k <= times; k++) for (const type of ['mousePressed', 'mouseReleased']) await cdp('Input.dispatchMouseEvent', { type, ...to, button: 'left', clickCount: k }, top);
  };
  C.key = async (key) => { for (const type of ['keyDown', 'keyUp']) await cdp('Input.dispatchKeyEvent', { type, key, code: key, windowsVirtualKeyCode: { Enter: 13, Tab: 9 }[key], text: key === 'Enter' && type === 'keyDown' ? '\r' : undefined }, top); };
  /** The card as it is in the conversation, with a bit of the chat around it. */
  C.shot = async (i, file, more = 20) => { await sleep(900); const clip = await C.top((i, more) => { scrollTo(0, 0); const r = window.chat.cards[i].frame.getBoundingClientRect(); return { x: Math.max(0, r.x - more), y: Math.max(0, r.y - more), width: r.width + 2 * more, height: r.height + 2 * more, scale: 1 }; }, i, more); fs.writeFileSync(file, Buffer.from((await cdp('Page.captureScreenshot', { clip }, top)).data, 'base64')); };
  C.cdp = (method, params) => cdp(method, params, top);
  C.close = async () => { await cdp('Target.closeTarget', { targetId }).catch(() => {}); S.close(); one.close(); two.close(); one.closeAllConnections(); two.closeAllConnections(); };
  return C;
}
