// A made-up Polymarket US on this computer: accounts, balances, a book with a line, fees, and the names and shapes of their documentation.
// It checks everything it's sent, keeps honest books, and misbehaves when told to. It never talks to the real exchange.
import http from 'node:http'; import crypto from 'node:crypto';

// Whole numbers everywhere: prices in 0.0001 dollars, shares in 0.01, so money is in 0.000001 dollars and nothing is ever rounded by accident.
const P = (x) => Math.round(x * 1e4), Q = (x) => Math.round(x * 100), cash = (n, d = 6) => ({ value: (n / 1e6).toFixed(d), currency: 'USD' }), px = (n) => ({ value: (n / 1e4).toFixed(4), currency: 'USD' }), qty = (n) => (n / 100).toFixed(2);
/** To the cent, halves to the even one. */
const even = (n) => { const c = n / 1e4, f = Math.floor(c), r = c - f; return 1e4 * (Math.abs(r - .5) < 1e-9 ? f + f % 2 : Math.round(c)); };
const FIELDS = ['marketSlug', 'type', 'price', 'quantity', 'tif', 'intent', 'manualOrderIndicator', 'synchronousExecution', 'maxBlockTime', 'goodTillTime', 'participateDontInitiate'];

export async function exchange({ port, pace = 1 } = {}) {
  const M = {}, E = {}, A = {}, O = {}, faults = [], seen = [], plans = []; let n = 0, peak = 0;
  const X = { M, A, O, faults, seen, /* refuse with a 400, or with an order that has a name and was then rejected */ named: true, down: false, /* like the real one, when set: seconds it hands out the same copy of a book, and requests for single markets it takes in 10 seconds */ copies: 0, few: 0, /* where a page on GitHub sends whoever asks for the newest version of Willcall, and with what status */ newest: null, /* the public prices: how many ms late, not at all, and how far its clock is from ours */ slow: 0, dark: false, clock: 0, refused: 0, get peak() { return peak; } };
  const fault = (t) => { faults.push(t); return t; }, id = () => 'ORD' + String(++n).padStart(9, '0');

  /* ---------- markets ---------- */
  /** bids and asks: [price, shares] of everyone who isn't our customer. */
  X.game = (lg, name, away, home, start, bids, asks, { tick = .01, min = .01, /* what else the feed says about each team: letters, colors, anything */ kit = {} } = {}) => {
    const slug = 'aec-' + name, side = (t, long, o) => ({ long, description: t, team: { name: 'City ' + t, alias: t, ordering: o, record: '10-18', ...kit[o] } });
    (E[lg] ??= []).push({ slug: name, title: away + ' vs. ' + home, startTime: new Date(start).toISOString(), markets: [{ slug, orderPriceMinTickSize: tick, minimumTradeQty: min, feeCoefficient: .11, marketSides: [side(away, true, 'away'), side(home, false, 'home')] }] });
    M[slug] = { slug, tick: P(tick), min: Q(min), state: 'MARKET_STATE_OPEN', settle: null, last: P(asks[0]?.[0] ?? .5), lastQty: 0, shares: 100000 }; X.crowd(slug, bids, asks); return M[slug];
  };
  /** Other people's orders change. Ours keep their price, and go to the front of it if they were ahead of `ahead`. */
  X.crowd = (slug, bids, asks) => { const m = M[slug], own = (l) => (l || []).filter((x) => x.o), put = (l, mine, up) => [...l.map(([p, q]) => ({ p: P(p), q: Q(q), o: null })), ...mine].sort((a, b) => up * (a.p - b.p)); if (bids) m.bids = put(bids, own(m.bids), -1); if (asks) m.asks = put(asks, own(m.asks), 1); };
  const levels = (l) => { const o = []; for (const x of l) if (o.at(-1)?.p === x.p) o.at(-1).q += x.q; else o.push({ p: x.p, q: x.q }); return o.map((x) => ({ px: px(x.p), qty: qty(x.q) })); };
  /** Someone sells to the buyers in line (or buys from the sellers), up to this many shares and down to this price. */
  X.trade = (slug, side, price, shares) => walk(slug, side === 'sell' ? 'ASK' : 'BID', P(price), Q(shares), null);
  function walk(slug, side, limit, left, o) {
    const m = M[slug], l = side === 'BID' ? m.asks : m.bids, fits = (p) => side === 'BID' ? p <= limit : p >= limit;
    while (left > 0 && l.length && fits(l[0].p)) {
      const x = l[0], k = Math.min(left, x.q); x.q -= k; left -= k; if (!x.q) l.shift();
      [m.last, m.lastQty] = [x.p, k]; m.shares += k; if (x.o) fill(x.o, k, x.p, false); if (o) fill(o, k, x.p, true);
    }
    return left;
  }

  /* ---------- accounts ---------- */
  /** Someone who put money in and made a key at polymarket.us/developer. */
  X.account = (usd) => { const k = crypto.generateKeyPairSync('ed25519'), j = k.privateKey.export({ format: 'jwk' }), a = { id: crypto.randomUUID(), secret: Buffer.concat([Buffer.from(j.d, 'base64url'), Buffer.from(j.x, 'base64url')]).toString('base64'), pub: k.publicKey, cash: usd * 1e6, pos: {}, keys: {}, acts: [], revoked: false }; A[a.id] = a; return a; };
  /** The same person makes a new key. The old one stops working. */
  X.rekey = (a) => { const b = X.account(0); delete A[b.id]; A[a.id] = { revoked: true }; [a.id, a.secret, a.pub, a.revoked] = [b.id, b.secret, b.pub, false]; A[a.id] = a; };
  /** An order they place by themselves, in the exchange's own app. The price is the long side's. */
  X.app = (a, slug, intent, price, shares, now) => create(a, { marketSlug: slug, type: 'ORDER_TYPE_LIMIT', price: { value: price.toFixed(2), currency: 'USD' }, quantity: shares, intent: 'ORDER_INTENT_' + intent, manualOrderIndicator: 'MANUAL_ORDER_INDICATOR_MANUAL', ...(now ? { tif: 'TIME_IN_FORCE_IMMEDIATE_OR_CANCEL', synchronousExecution: true, maxBlockTime: '5' } : { tif: 'TIME_IN_FORCE_GOOD_TILL_DATE', goodTillTime: new Date(Date.now() + 864e5).toISOString().slice(0, 19) + 'Z', participateDontInitiate: true }) }, { 'idempotency-key': 'app-' + ++n }).d.id;
  X.move = (a, usd) => { a.cash += usd * 1e6; a.acts.unshift({ type: usd > 0 ? 'ACTIVITY_TYPE_ACCOUNT_DEPOSIT' : 'ACTIVITY_TYPE_ACCOUNT_WITHDRAWAL', accountBalanceChange: { transactionId: id(), status: 'ACCOUNT_BALANCE_CHANGE_STATUS_COMPLETED', amount: cash(Math.abs(usd) * 1e6), createTime: new Date().toISOString() } }); };
  const each = (o) => o.long ? o.p : 1e4 - o.p, open = (o) => /NEW|PARTIALLY/.test(o.state), of = (a) => Object.values(O).filter((o) => o.a === a);
  const margin = (a) => Object.values(a.pos).reduce((s, p) => s + Math.max(0, -p.net) * 1e4, 0), tied = (a, slug) => of(a).filter((o) => open(o) && o.buy && (!slug || o.slug === slug)).reduce((s, o) => s + (o.q - o.cum) * each(o), 0);
  function hold(a, slug, d, p, side = 1) {
    const x = a.pos[slug] ??= { net: 0, cost: 0, fee: 0, slug }, same = x.net * d >= 0, was = Math.abs(x.net);
    if (!same) x.fee *= Math.max(0, was - Math.abs(d)) / was;
    x.cost = same ? x.cost + Math.abs(d) * (d > 0 ? p : 1e4 - p) * side : Math.round(x.cost * Math.max(0, was - Math.abs(d)) / was); x.net += d; a.cash -= d * p; if (!x.net) delete a.pos[slug];
  }
  function fill(o, k, p, taker) {
    const was = { cost: 0, fee: 0, ...o.a.pos[o.slug] }; o.cum += k; o.sum += k * p; hold(o.a, o.slug, o.side === 'BID' ? k : -k, p); let fee = 0; const is = o.a.pos[o.slug] || { cost: 0, fee: 0 }, /* what the shares sold had cost */ basis = o.buy ? null : { cost: was.cost - is.cost, fee: was.fee - is.fee };
    if (taker) { const e = .0695 * k * p * (1 - p / 1e4); o.exact += e; fee = Math.max(0, Math.min(even(e), even(o.exact) - o.fee)); o.fee += fee; o.a.cash -= fee; if (o.buy && o.a.pos[o.slug]) o.a.pos[o.slug].fee += fee; }
    o.state = 'ORDER_STATE_' + (o.cum === o.q ? 'FILLED' : 'PARTIALLY_FILLED'); o.a.acts.unshift({ type: 'ACTIVITY_TYPE_TRADE', o, k, p, fee, basis, trade: { id: 'T' + ++n, marketSlug: o.slug, state: 'TRADE_STATE_CLEARED', createTime: new Date().toISOString(), price: px(p), qtyDecimal: qty(k), isAggressor: taker } });
  }
  const leave = (o, state) => { if (!open(o)) return; o.state = 'ORDER_STATE_' + state; const m = M[o.slug]; m.bids = m.bids.filter((x) => x.o !== o); m.asks = m.asks.filter((x) => x.o !== o); };
  /** Cancel a trade after the fact: shares and money go back, fee too. */
  X.void = (a, i = 0) => { const t = a.acts.filter((x) => x.trade)[i], d = t.o.side === 'BID' ? -t.k : t.k; t.trade.state = 'TRADE_STATE_BUSTED'; const x = a.pos[t.o.slug]; hold(a, t.o.slug, d, t.p); /* a canceled sale gives the shares back at what they had cost */ if (t.basis) { const y = a.pos[t.o.slug]; y.cost += t.basis.cost - t.k * (d > 0 ? t.p : 1e4 - t.p); y.fee += t.basis.fee; } else if (x) x.fee = Math.max(0, x.fee); a.cash += t.fee; };
  X.settle = (slug, v) => { const m = M[slug]; m.state = 'MARKET_STATE_TERMINATED'; m.settle = v; m.last = P(v); for (const o of Object.values(O)) if (o.slug === slug) leave(o, 'EXPIRED'); for (const a of Object.values(A)) if (a.pos?.[slug]) { a.cash += a.pos[slug].net * P(v); delete a.pos[slug]; } m.bids = []; m.asks = []; };
  /** A game gets a new time. */
  X.start = (name, t) => { for (const l of Object.values(E)) for (const e of l) if (e.slug === name) e.startTime = new Date(t).toISOString(); };
  /** A game being played, the way their lists say it: the score with the visitors first, the part of the game and what's left of it. */
  X.play = (name, score, period, elapsed = '', ended = false) => { for (const l of Object.values(E)) for (const e of l) if (e.slug === name) Object.assign(e, { score, period, elapsed, live: !ended, ended }); };
  X.cancelAll = () => { for (const o of Object.values(O)) leave(o, 'CANCELED'); };
  X.leave = leave; X.open = (a) => of(a).filter(open); X.orders = of;
  /** The truth about one account, in dollars and shares. */
  X.books = (a) => ({ free: (a.cash - tied(a) - margin(a)) / 1e6, tied: tied(a) / 1e6, held: Object.fromEntries(Object.values(a.pos).map((p) => [p.slug, p.net / 100])), /* fees included */ paid: Object.fromEntries(Object.values(a.pos).map((p) => [p.slug, (p.cost + p.fee) / 1e6])), cash: a.cash / 1e6, line: of(a).filter(open).length });

  /* ---------- trouble ---------- */
  /** The next `times` requests of one account, of a kind (order, cancel, look, line, money, held, trades) go wrong:
   *  'silent' never gets there, 'deaf' gets there and never answers, 'broken' gets there and hangs up, a number answers with that status without doing it,
   *  'then500' does it and answers 500, 'aborted' answers 409, 'unsure' does it and says it isn't sure, { late: ms } gets there after this long, { fill: shares } trades only this many. */
  X.trouble = (a, kind, what, times = 1) => { for (let i = 0; i < times; i++) plans.push([kind, what, a]); };
  const trouble = (kind, a) => { const i = plans.findIndex((p) => p[0] === kind && p[2] === a); return i < 0 ? null : plans.splice(i, 1)[0][1]; };

  /* ---------- orders ---------- */
  function create(a, b, h, few) {
    const no = (s, code, message, reason) => ({ s, d: { code, message, details: reason ? [{ reason }] : [] } }), m = M[b.marketSlug], key = h['idempotency-key'];
    for (const k of Object.keys(b)) if (!FIELDS.includes(k)) return no(400, 3, fault('a field they don’t have: ' + k));
    if (!key || key.length > 255) return no(400, 3, fault('no idempotency key'));
    const was = a.keys[key]; if (was) { if (was.body !== JSON.stringify(b)) return no(400, 3, fault('one key for two different orders: ' + key)); was.times++; return { s: 200, d: was.d }; }
    if (!m) return no(400, 3, 'ORD_REJECT_REASON_UNKNOWN_MARKET');
    const now = b.tif === 'TIME_IN_FORCE_IMMEDIATE_OR_CANCEL', gtd = b.tif === 'TIME_IN_FORCE_GOOD_TILL_DATE', p = P(+b.price?.value), q = Q(b.quantity), [, act, sd] = /^ORDER_INTENT_(BUY|SELL)_(LONG|SHORT)$/.exec(b.intent) || [];
    if (b.type !== 'ORDER_TYPE_LIMIT' || !act || !(now || gtd)) return no(400, 3, fault('not an order we know: ' + JSON.stringify(b)));
    if (typeof b.price.value !== 'string' || !/^0\.\d{2,6}$/.test(b.price.value) || b.price.currency !== 'USD' || p < 100 || p > 9900 || p % m.tick) return no(400, 3, fault('a price off the steps: ' + JSON.stringify(b.price)), 'ORD_REJECT_REASON_INVALID_PRICE_INCREMENT');
    if (typeof b.quantity !== 'number' || q <= 0 || Math.abs(b.quantity * 100 - q) > 1e-6 || q % m.min || String(b.quantity).length > 12) return no(400, 3, fault('shares off the steps: ' + b.quantity), 'ORD_REJECT_REASON_INCORRECT_QUANTITY');
    if (!/^MANUAL_ORDER_INDICATOR_(MANUAL|AUTOMATIC)$/.test(b.manualOrderIndicator)) return no(400, 3, fault('who placed it?'));
    if (now && (b.synchronousExecution !== true || !(+b.maxBlockTime <= 5) || typeof b.maxBlockTime !== 'string' || b.participateDontInitiate)) return no(400, 3, fault('an odd order for right now: ' + JSON.stringify(b)));
    if (gtd && (!/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/.test(b.goodTillTime) || Date.parse(b.goodTillTime) <= Date.now() || b.participateDontInitiate !== true || b.synchronousExecution)) return no(400, 3, fault('an odd order in line: ' + JSON.stringify(b)));
    const buy = act === 'BUY', long = sd === 'LONG', side = buy === long ? 'BID' : 'ASK', net = a.pos[m.slug]?.net || 0, own = long ? net : -net;
    if (buy && own < 0 && key.startsWith('wc-')) return no(400, 3, fault('this would sell the other side first'));
    if (!buy && q > own - of(a).filter((o) => open(o) && !o.buy && o.slug === m.slug).reduce((s, o) => s + o.q - o.cum, 0)) return no(400, 3, fault('selling more than they have'), 'ORD_REJECT_REASON_INSUFFICIENT_CREDIT_LIMIT');
    if (key.startsWith('wc-') && of(a).some((o) => open(o) && o.slug === m.slug && o.key.startsWith('wc-'))) fault('two of our orders at once in one market');
    const o = { id: id(), a, key, slug: m.slug, buy, long, side, p, q, cum: 0, sum: 0, exact: 0, fee: 0, state: 'ORDER_STATE_NEW', tif: b.tif, till: gtd ? Date.parse(b.goodTillTime) : null, manual: /_MANUAL$/.test(b.manualOrderIndicator), at: Date.now() };
    const refuse = (reason, text = '') => { if (!X.named) return no(400, 9, text || reason, reason); o.state = 'ORDER_STATE_REJECTED'; O[o.id] = o; return done([{ id: 'X' + ++n, type: 'EXECUTION_TYPE_REJECTED', orderRejectReason: reason, text }]); };
    const done = (executions) => { const d = { id: o.id, executions }; a.keys[key] = { body: JSON.stringify(b), d, times: 1 }; return { s: 200, d }; };
    if (m.state !== 'MARKET_STATE_OPEN') return refuse('ORD_REJECT_REASON_EXCHANGE_CLOSED');
    if (buy && q * each(o) > a.cash - margin(a) - tied(a, m.slug)) return refuse('ORD_REJECT_REASON_INSUFFICIENT_CREDIT_LIMIT');
    const best = (side === 'BID' ? m.asks : m.bids)[0], cross = best && (side === 'BID' ? best.p <= p : best.p >= p);
    if (cross && best.o?.a === a) return refuse('ORD_REJECT_REASON_EXCHANGE_OPTION', 'SELF_MATCH');
    if (gtd && cross) return refuse('ORD_REJECT_REASON_EXCHANGE_OPTION', 'POST_ONLY_WOULD_CROSS');
    O[o.id] = o; if (now) { walk(m.slug, side, p, few ? Math.min(q, Q(few)) : q, o); if (o.cum < q) o.state = 'ORDER_STATE_CANCELED'; return done([{ id: 'X' + ++n, type: o.cum ? 'EXECUTION_TYPE_FILL' : 'EXECUTION_TYPE_CANCELED' }]); }
    const l = side === 'BID' ? m.bids : m.asks, up = side === 'BID' ? -1 : 1, i = l.findIndex((x) => up * (x.p - p) > 0); l.splice(i < 0 ? l.length : i, 0, { p, q, o }); return done([]);
  }
  /** One order the way v2 shows it: always the long side's price, and nothing about who opened or closed what. */
  const show = (o) => ({ id: o.id, marketSlug: o.slug, side: o.side, type: 'LIMIT', price: px(o.p), quantity: qty(o.q), cumQuantity: qty(o.cum), leavesQuantity: qty(open(o) ? o.q - o.cum : 0), time_in_force: o.till ? 'GTD' : 'IOC', good_till_time_ms: String(o.till ?? 0), state: o.state, commissionNotionalTotalCollected: cash(o.fee), avgPx: px(o.cum ? o.sum / o.cum : 0), insert_time_ms: String(o.at), create_time_ms: String(o.at), last_transact_time_ms: String(Date.now()) });
  const page = (l, u) => { const c = +(u.searchParams.get('cursor') || 0), k = +(u.searchParams.get('limit') || 100); return [l.slice(c, c + k), { nextCursor: c + k < l.length ? String(c + k) : '', eof: c + k >= l.length }]; };

  const copy = {}, book = (b) => JSON.stringify({ marketData: { bids: levels(b.bids), offers: levels(b.asks), state: b.state, stats: { lastTradePx: px(b.last), lastTradeQty: qty(b.lastQty), sharesTraded: qty(b.shares), notionalTraded: px(1e4) } } });
  const srv = http.createServer(async (q, r) => {
    const u = new URL(q.url, 'http://x'), path = u.pathname, t = Date.now(); let m, raw = ''; q.on('error', () => {}); r.on('error', () => {}); try { for await (const c of q) raw += c; } catch { return; }
    const j = (o, s = 200) => { if (r.destroyed) return; r.writeHead(s, { 'content-type': 'application/json' }); r.end(JSON.stringify(o)); };
    seen.push({ t, m: q.method, path, body: raw && JSON.parse(raw), key: q.headers['idempotency-key'] }); const k = seen.filter((x) => x.t > t - 1000 * pace).length; peak = Math.max(peak, k); if (k > 25) { fault('more than 25 requests in a second'); return j({ status: 429, message: 'Too Many Requests' }, 429); }
    for (const o of Object.values(O)) if (o.till && t >= o.till) leave(o, 'EXPIRED');

    /* what everyone can see */
    r.setHeader('date', new Date(t + X.clock).toUTCString());
    if (/leagues|markets?\/|events/.test(path) && !q.headers['x-pm-access-key']) { if (X.slow) await new Promise((x) => setTimeout(x, X.slow)); if (X.dark) return j({ message: 'maintenance' }, 503); }
    if (q.method === 'GET' && (m = /^\/v2\/leagues\/(\w+)\/events/.exec(path))) return j({ events: (E[m[1]] || []).map((e) => ({ ...e, markets: e.markets.map((x) => ({ ...x, bestBidQuote: px(M[x.slug].bids[0]?.p ?? 0), bestAskQuote: px(M[x.slug].asks[0]?.p ?? 1e4) })) })) });
    if (path === '/releases/latest' && X.newest) { r.writeHead(X.newest.s ?? 302, X.newest.to ? { location: X.newest.to } : {}); return r.end(); }
    if (path === '/v1/events') return j({ events: [] });
    if (path === '/v1/price-history') return j({ history: [] });
    if (m = /^\/v1\/market\/slug\/([\w.-]+)$/.exec(path)) { const b = M[m[1]]; return b ? j({ market: { slug: b.slug, orderPriceMinTickSize: b.tick / 1e4, minimumTradeQty: b.min / 100 } }) : j({}, 404); }
    if (X.few && path.startsWith('/v1/markets/') && seen.filter((x) => x.t > t - 1e4 * pace && x.path.startsWith('/v1/markets/')).length > X.few) { X.refused++; r.writeHead(429, { 'content-type': 'text/plain', 'retry-after': '10' }); return r.end('error code: 1015\n'); }
    if (X.copies && (m = /^\/v1\/markets\/([\w.-]+)\/book/.exec(path)) && M[m[1]]) { const old = copy[m[1]], c = old && t - old.t < X.copies * 1000 * pace ? old : (copy[m[1]] = { t, body: book(M[m[1]]) }); r.writeHead(200, { 'content-type': 'application/json', age: Math.floor((t - c.t) / 1000 / pace), 'cache-control': `public, max-age=${X.copies}` }); return r.end(c.body); }
    if (m = /^\/v1\/markets\/([\w.-]+)\/(book|settlement)/.exec(path)) { const b = M[m[1]]; if (!b) return j({}, 404); if (m[2] === 'settlement') return b.settle == null ? j({}, 404) : j({ settlement: b.settle }); r.writeHead(200, { 'content-type': 'application/json' }); return r.end(book(b)); }

    /* what needs a key */
    const h = q.headers, a = A[h['x-pm-access-key']], ts = h['x-pm-timestamp'], kind = /cancel$/.test(path) ? 'cancel' : path === '/v1/orders' && q.method === 'POST' ? 'order' : /^\/v2\/order\//.test(path) ? 'look' : path === '/v2/orders/open' ? 'line' : /balances$/.test(path) ? 'money' : /positions$/.test(path) ? 'held' : /activities$/.test(path) ? 'trades' : null;
    if (!kind && path.startsWith('/v1/incentives')) return j({}, 401); // the list of rewards wants a key, like the real one
    if (!kind) { fault(`nothing to call there: ${q.method} ${path}`); return j({}, 404); }
    if (X.down) return j({ message: 'maintenance' }, 503);
    if (!a || a.revoked) return j({ code: 16, message: 'invalid API key ' + h['x-pm-access-key'] }, 401);
    const good = () => { try { return crypto.verify(null, Buffer.from(ts + q.method + path), a.pub, Buffer.from(h['x-pm-signature'], 'base64')); } catch { return false; } };
    if (!(Math.abs(t - ts) < 30000)) { fault('the clock is off'); return j({ message: 'timestamp' }, 401); }
    if (!good()) { fault('a wrong signature for ' + q.method + ' ' + path); return j({ message: 'signature' }, 401); }
    const w = trouble(kind, a), b = raw ? JSON.parse(raw) : null; let out;
    if (w === 'silent') return;
    if (w?.late) await new Promise((x) => setTimeout(x, w.late));
    if (typeof w === 'number') return j({ status: w, message: w === 429 ? 'Too Many Requests' : 'Service Unavailable' }, w);
    if (w === 'aborted') return j({ code: 10, message: 'ABORTED' }, 409);
    if (kind === 'order') { out = create(a, b, h, w?.fill); }
    else if (kind === 'cancel') { const o = O[/^\/v1\/order\/([^/]+)\/cancel$/.exec(path)?.[1]]; if (!o || o.a !== a) out = { s: 404, d: { message: 'order not found' } }; else if (b?.marketSlug !== o.slug) { fault('canceling without the market'); out = { s: 400, d: {} }; } else { if (!o.key.startsWith('wc-')) fault('canceling someone’s own order'); if (w?.fill) walk(o.slug, o.side === 'BID' ? 'ASK' : 'BID', o.p, M[o.slug][o.side === 'BID' ? 'bids' : 'asks'].filter((x) => !x.o && (o.side === 'BID' ? x.p >= o.p : x.p <= o.p)).reduce((s, x) => s + x.q, 0) + Q(w.fill), null); out = open(o) ? (leave(o, 'CANCELED'), { s: 200, d: {} }) : { s: 400, d: { message: 'order is not open' } }; } }
    else if (kind === 'look') { const o = O[path.slice(10)]; out = o && o.a === a ? { s: 200, d: { order: show(o) } } : { s: 404, d: { message: 'order not found' } }; }
    else if (kind === 'line') out = { s: 200, d: { orders: of(a).filter(open).map(show) } };
    else if (kind === 'money') { const free = a.cash - tied(a) - margin(a); out = { s: 200, d: { balances: [{ currency: 'USD', currentBalance: a.cash / 1e6, buyingPower: free / 1e6, assetNotional: 0, assetAvailable: 0, openOrders: tied(a) / 1e6, unsettledFunds: 0, marginRequirement: margin(a) / 1e6, pendingCredit: 0 }] } }; }
    else if (kind === 'held') { const [l, c] = page(Object.values(a.pos), u); out = { s: 200, d: { positions: Object.fromEntries(l.map((p) => { const e = Object.values(E).flat().find((e) => 'aec-' + e.slug === p.slug), sell = of(a).filter((o) => open(o) && !o.buy && o.slug === p.slug).reduce((s, o) => s + o.q - o.cum, 0); return [p.slug, { netPosition: String(Math.round(p.net / 100)), netPositionDecimal: qty(p.net), qtyAvailableDecimal: qty(Math.abs(p.net) - sell), cost: cash(p.cost), cashValue: cash(0), expired: false, marketMetadata: { slug: p.slug, title: e?.title ?? M[p.slug].title ?? p.slug, outcome: (e ? e.title.split(' vs. ') : M[p.slug].team ?? ['Yes', 'No'])[p.net > 0 ? 0 : 1], eventSlug: e?.slug ?? '' } }]; })), ...c } }; }
    else { const want = u.searchParams.get('types'), s = u.searchParams.get('marketSlug'), [l, c] = page(a.acts.filter((x) => (!want || x.type === want) && (!s || x.trade?.marketSlug === s)), u); out = { s: 200, d: { activities: l.map((x) => ({ type: x.type, ...(x.trade ? { trade: x.trade } : { accountBalanceChange: x.accountBalanceChange }) })), ...c } }; }
    if (w === 'deaf' || w?.late) return;
    if (w === 'broken') return q.socket.destroy();
    if (w === 'then500') return j({ message: 'internal' }, 500);
    if (w === 'unsure') return j({ code: 14, message: 'unavailable', details: [{ reason: 'ORDER_OUTCOME_UNKNOWN' }] }, 400);
    j(out.d, out.s);
  });
  srv.on('clientError', (_, s) => s.destroy()); await new Promise((r) => srv.listen(port, '127.0.0.1', r)); X.close = () => { srv.closeAllConnections(); srv.close(); };
  return X;
}
