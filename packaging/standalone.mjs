// The plugin as a repository of its own, for the lists that want one (Anthropic's directory, Antigravity, Cursor). Those don't take a plugin that downloads its program, so here people install that first.
// Usage: node packaging/standalone.mjs <new folder>
import fs from 'node:fs'; import path from 'node:path'; import { mine } from './names.mjs';
const here = path.join(import.meta.dirname, 'plugin'), to = process.argv[2]; if (!to || fs.existsSync(path.join(to, 'plugin.json'))) { console.error('Usage: node packaging/standalone.mjs <new folder>'); process.exit(2); }
fs.cpSync(here, to, { recursive: true }); const own = path.join(to, '.claude-plugin/plugin.json'), p = JSON.parse(fs.readFileSync(own, 'utf8')); p.mcpServers = JSON.parse(fs.readFileSync(path.join(here, 'mcp_config.json'), 'utf8')).mcpServers; fs.writeFileSync(own, JSON.stringify(p, null, 2) + '\n');
const file = path.join(to, 'README.md'), t = fs.readFileSync(file, 'utf8').replaceAll('\r', ''), a = t.indexOf('## Claude Code'), b = t.indexOf('## Three things to type'); if (a < 0 || b < a) throw Error('the README of the plugin has other parts now');
fs.writeFileSync(file, t.slice(0, a) + `## First, ${mine.title} itself

[Install ${mine.title}](${mine.github}#get-it): one line in a terminal, on Mac, Windows or Linux. This plugin talks to it. It has no program inside and downloads nothing.

If your agent says it can’t find \`${mine.id}\`, open ${mine.title}, go to **Your agents** and use the button or the line for yours. It has the whole address of the program.

` + t.slice(b));
