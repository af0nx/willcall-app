// Gives this project another name, in every file at once. It changes nothing outside this folder: README.md says where else a name gets taken.
// Usage: node packaging/rename.mjs "Fair Price" fair-price someone/fair-price
import { spawnSync } from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path'; import { mine, names } from './names.mjs';
const [title = '', id = '', repo = ''] = process.argv.slice(2), top = path.dirname(import.meta.dirname);
// They end up in file names, addresses and lines people paste in a terminal, so only plain letters and digits, with one space or dash between words.
if (!/^(?=.{2,30}$)[A-Z][A-Za-z0-9]*( [A-Za-z0-9]+)*$/.test(title) || !/^(?=.{2,30}$)[a-z][a-z0-9]*(-[a-z0-9]+)*$/.test(id) || !/^[A-Za-z0-9][A-Za-z0-9-]*\/[A-Za-z0-9][\w.-]*$/.test(repo)) { console.error('Usage: node packaging/rename.mjs "Fair Price" fair-price someone/fair-price'); process.exit(2); }
const to = names(title, id, repo), swap = new Map(['repo', 'winget', 'registry', 'env', 'title', 'id'].map((k) => [mine[k], to[k]])), find = new RegExp([...swap.keys()].map((x) => x.replace(/[.\\/]/g, '\\$&')).join('|'), 'g'); let changed = 0;
const git = spawnSync('git', ['ls-files', '-coz', '--exclude-standard'], { cwd: top, encoding: 'utf8' }); if (git.status) { console.error('This needs the folder to be a Git repository.'); process.exit(1); }
for (const f of new Set(git.stdout.split('\0').filter(Boolean))) {
  const p = path.join(top, f); if (!fs.existsSync(p)) continue; const was = fs.readFileSync(p); if (was.includes(0)) continue; // a picture
  let t = was.toString().replace(find, (x) => swap.get(x)); if (f === 'Cargo.lock') t = sorted(t);
  if (t !== was.toString()) { fs.writeFileSync(p, t); changed++; }
}
/** Cargo wants its list in order, and we’re in it. */
function sorted(lock) { const [head, ...l] = lock.replaceAll('\r\n', '\n').split('\n[[package]]\n').map((x) => x.trimEnd()), called = (x) => /^name = "(.+)"/.exec(x)[1], [us] = l.splice(l.findIndex((x) => called(x) === id && !x.includes('\nsource = ')), 1), at = l.findIndex((x) => called(x) > id); l.splice(at < 0 ? l.length : at, 0, us); return [head, ...l].join('\n\n[[package]]\n') + '\n'; }
console.log(`${mine.title} is ${title} now, in ${changed} files. Look at them with git diff. Then:

1. If the logo is a letter of the old name, draw another one: MARK and ICON in src/pages.rs, and icon-192.png and the two icon.png.
2. Build it, and run the tests in CONTRIBUTING.md.
3. Film it again, because the film and the preview show the name: node tests/film.mjs docs
4. Give the repository its new name on GitHub, and see packaging/README.md for the other places.

The app keeps its files in a folder with its name, and the keys of an AI league under its name too, so it starts without them. Your old bets are still in the old folder.`);
