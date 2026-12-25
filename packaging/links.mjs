// In a download, the README isn't on GitHub anymore. Its links and pictures get whole addresses. Usage: node packaging/links.mjs README.md
import fs from 'node:fs';
const { GITHUB_REPOSITORY: repo, GITHUB_REF_NAME: ref } = process.env, file = process.argv[2], at = (to) => `https://github.com/${repo}/${/\.(png|gif|webp|jpe?g|svg)$/.test(to) ? 'raw' : 'blob'}/${ref}/${to}`;
fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/(\]\(|(?:src|srcset|href)=")(?!https?:|#)([^)"\s]+)/g, (_, by, to) => by + at(to)));
