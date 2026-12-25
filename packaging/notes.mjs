// The text of a release's page: how to get it, and what CHANGELOG.md says is new. Usage: node packaging/notes.mjs 0.3.0
import fs from 'node:fs'; import path from 'node:path'; import { mine } from './names.mjs';
const v = process.argv[2], docs = `${mine.github}/blob/v${v}/docs/DOWNLOAD.md`, part = fs.readFileSync(path.join(import.meta.dirname, '../CHANGELOG.md'), 'utf8').replaceAll('\r', '').split(/^## /m).find((x) => x.split('\n')[0].trim() === v);
if (!part) { console.error(`CHANGELOG.md has no part called ${v}. If its first part is “Next”, give it that number and a date.`); process.exit(1); }
console.log(`${part.split('\n').slice(1).join('\n').trim()}

## Get it

| You use | Do this |
| --- | --- |
| **Claude Desktop** | Download \`${mine.bundle}\` below and open it |
| **Claude Code** | \`claude plugin install ${mine.id} --marketplace ${mine.repo}\` |
| **Mac or Linux** | \`curl -fsSL ${mine.raw}/install.sh \\| sh\` |
| **Windows** | In PowerShell: \`irm ${mine.raw}/install.ps1 \\| iex\` |
| **Scoop** | \`scoop install ${mine.github}/releases/latest/download/${mine.scoop}\` |

Or download the file for your system below. [Your computer will warn you, and here’s why](${docs}). GitHub built every file here from the code in this version, and [you can check that](${docs}#check-the-file).

The money in it is made up. It can’t place a real bet.`);
