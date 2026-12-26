// Takes a list of bets from the clipboard or a file to the app on this same computer, byte by byte, because only the bytes say what a file really is.
const MOST = 8 << 20;
const why = (f, text) => { const p = f.querySelector('.bad'); p.textContent = text; p.hidden = !text; if (text) { const d = f.closest('details'); if (d) d.open = true; p.scrollIntoView({ block: 'nearest' }); } };
async function bring(f, what) {
  if (f.busy) return; why(f, ''); if (!what.size) return why(f, 'There’s nothing in it. Paste your bets, one in each line.'); if (what.size > MOST) return why(f, 'That’s more than 8 MB, which is a lot of bets. Bring it in parts.');
  const b = f.querySelector('[type=submit]'); f.busy = true; b.setAttribute('aria-busy', 'true');
  try {
    const r = await fetch(f.dataset.bring, { method: 'POST', headers: { 'content-type': 'application/octet-stream' }, body: what, signal: AbortSignal.timeout(60000) }).catch(() => { throw Error('Willcall isn’t answering, or that file moved. Nothing changed. Try once more.'); }), j = await r.json().catch(() => ({}));
    if (!r.ok) throw Error(j.error || 'We couldn’t read that. Nothing changed.'); location.href = j.go;
  } catch (e) { why(f, e.message); } finally { f.busy = false; b.removeAttribute('aria-busy'); }
}
const form = (e) => e.target.closest?.('[data-bring]');
document.addEventListener('submit', (e) => { const f = form(e); if (f) { e.preventDefault(); bring(f, new Blob([f.elements.list.value])); } });
document.addEventListener('change', (e) => { const f = form(e); if (f && e.target.type === 'file' && e.target.files[0]) { bring(f, e.target.files[0]); e.target.value = ''; } });
// A file dropped a little beside the box would open in place of the page, so the whole page takes it.
const file = (e) => e.dataTransfer?.types.includes('Files') && document.querySelector('[data-bring]');
for (const on of ['dragenter', 'dragover']) document.addEventListener(on, (e) => { const f = file(e); if (f) { e.preventDefault(); f.classList.add('over'); } });
document.addEventListener('dragleave', (e) => { if (!e.relatedTarget) document.querySelector('[data-bring].over')?.classList.remove('over'); });
document.addEventListener('drop', (e) => { const f = file(e); if (!f) return; e.preventDefault(); f.classList.remove('over'); if (e.dataTransfer.files[0]) bring(f, e.dataTransfer.files[0]); });
