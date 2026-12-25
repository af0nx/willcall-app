// What this program is called and where its code lives, for everything in packaging and its tests. It’s written once: NAME in src/place.rs, and name and repository in Cargo.toml.
// The pages, the plugin and the app’s own words have to say it in plain sight. rename.mjs changes all of them at once.
// Usage, to see a template with everything in its place: node packaging/names.mjs Info.plist 0.3.0
import fs from 'node:fs'; import path from 'node:path';
/** Every other name comes from these three. `id` is what people type. */
export function names(title, id, repo) {
  const owner = repo.split('/')[0], word = title.replaceAll(' ', '');
  return { title, id, repo, owner, github: 'https://github.com/' + repo, raw: `https://raw.githubusercontent.com/${repo}/main`, /* what can’t have a dash or a space */ class: id.split('-').map((x) => x[0].toUpperCase() + x.slice(1)).join(''), env: id.replaceAll('-', '_').toUpperCase(),
    winget: `${owner}.${word}`, registry: `io.github.${owner}/${id}`, aur: `${id}-bin`, apple: `app.${id}.desktop`, mac: `${id}-mac.zip`, linux: `${id}-linux-x86_64.tar.gz`, windows: `${id}-windows-x86_64.zip`, bundle: `${id}.mcpb`, scoop: `${id}.json` };
}
const top = path.dirname(import.meta.dirname), one = (f, r) => r.exec(fs.readFileSync(path.join(top, f), 'utf8'))[1];
export const mine = names(one('src/place.rs', /^pub const NAME: &str = "(.+)";/m), one('Cargo.toml', /^name = "(.+)"/m), one('Cargo.toml', /^repository = "https:\/\/github\.com\/(.+)"/m));
/** A template with each @word@ in its place. One we don’t know stops everything: half a package is worse than none. */
export const put = (file, values = mine) => fs.readFileSync(path.join(import.meta.dirname, 'templates', file), 'utf8').replaceAll('\r\n', '\n').replace(/@([\w.]+)@/g, (_, k) => { if (typeof values[k] !== 'string') throw Error(`${file}: we don’t know what @${k}@ is`); return values[k]; });
if (process.argv[1] && fs.realpathSync(process.argv[1]) === import.meta.filename) process.stdout.write(put(process.argv[2], { ...mine, version: process.argv[3] }));
