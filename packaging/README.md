# How Willcall gets to people

The program is built once for each system, by GitHub, when there’s a new version ([`build.yml`](../.github/workflows/build.yml)). Everything here points at those same files and says their fingerprints, so nobody gets another one.

| Where | What’s here | What someone types | Tried on |
| --- | --- | --- | --- |
| Any Mac or Linux | [`../install.sh`](../install.sh) | `curl -fsSL …/install.sh \| sh` | Linux. The Mac part runs on GitHub’s Mac |
| Windows | [`../install.ps1`](../install.ps1) | `irm …/install.ps1 \| iex` | Runs on GitHub’s Windows |
| Claude Desktop | `bundle.mjs`, `manifest.json` | opens `willcall.mcpb` | The file, not Claude Desktop itself |
| Claude Code | [`plugin`](plugin), [`../.claude-plugin`](../.claude-plugin) | `claude plugin install willcall --marketplace af0nx/willcall-app` | Linux |
| Codex | the same | `codex plugin marketplace add af0nx/willcall-app`, then `codex plugin add willcall@willcall` | Linux |
| Scoop | [`scoop/willcall.json`](scoop/willcall.json) | `scoop install https://…/packaging/scoop/willcall.json` | Not yet |
| Homebrew | [`homebrew/willcall.rb`](homebrew/willcall.rb) | needs a repository called `homebrew-tap` first | Linux |
| winget | [`winget`](winget) | needs to be sent to `microsoft/winget-pkgs` | Not yet |
| Arch Linux | [`aur`](aur) | needs to be sent to the AUR | Linux, built and not sent |
| The list of MCP servers | [`server.json`](server.json) | nothing: programs read it | Not sent |

Some lists want the plugin in a repository of its own, and don’t take one that downloads its program: Anthropic’s directory, Google’s Antigravity and Cursor. `node packaging/standalone.mjs <new folder>` makes that one.

Until there’s a release, the fingerprints in these files are zeros, and none of them installs anything.

## With each release

1. In `Cargo.toml`, the new number. In `CHANGELOG.md`, the same number instead of “Next”, and the date under it.
2. A tag like `v0.3.0`. GitHub tests everything, builds the files, opens each one, and leaves a draft with what’s new taken from the changelog.
3. Someone looks at the draft and publishes it.
4. The run also leaves a file called `packages`: these same files, filled in for that version. Put them here and commit them. Or fill them in yourself with the list from the release:

       node packaging/fill.mjs 0.3.0 SHA256SUMS.txt

Do the last one soon: until then, Scoop and the plugin give people the version before.
