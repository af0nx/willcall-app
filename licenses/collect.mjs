// Writes the license of every library inside the app: node licenses/collect.mjs > licenses/LIBRARIES.txt
import { execFileSync } from 'node:child_process'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { dirname, join } from 'node:path'
const all = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], { maxBuffer: 1 << 28 }))
const texts = new Map()
for (const p of all.packages.filter(p => p.name !== 'willcall')) {
  const dir = dirname(p.manifest_path), who = `${p.name} ${p.version} (${p.license ?? 'see below'})${p.repository ? ', ' + p.repository : ''}`
  const files = readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|copyright)/i.test(f) && statSync(join(dir, f)).isFile())
  if (!files.length) texts.set('', [...texts.get('') ?? [], who])
  for (const f of files) { const t = readFileSync(join(dir, f), 'utf8').trim(); texts.set(t, [...texts.get(t) ?? [], who]) }
}
console.log('Willcall is built with these libraries. Each one keeps its own license.')
for (const [t, who] of texts) console.log(`\n${'='.repeat(80)}\n${[...new Set(who)].join('\n')}\n\n${t || 'These name their license above and come without a copy of it.'}`)
