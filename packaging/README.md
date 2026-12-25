# How Willcall gets to people

The program is built once for each system, by GitHub, when there’s a new version ([`build.yml`](../.github/workflows/build.yml)). Everything here points at those same files and says their fingerprints, so nobody gets another one.

| Where | What’s here | What someone types | Tried on |
| --- | --- | --- | --- |
| Any Mac or Linux | [`../install.sh`](../install.sh) | `curl -fsSL …/install.sh \| sh` | Linux. The Mac part runs on GitHub’s Mac |
| Windows | [`../install.ps1`](../install.ps1) | `irm …/install.ps1 \| iex` | Runs on GitHub’s Windows |
| Claude Desktop | [`bundle.mjs`](bundle.mjs), [`manifest.json`](templates/manifest.json) | opens `willcall.mcpb` | The file, not Claude Desktop itself |
| Claude Code | [`plugin`](plugin), [`../.claude-plugin`](../.claude-plugin) | `claude plugin install willcall --marketplace af0nx/willcall-app` | Linux |
| Codex | the same | `codex plugin marketplace add af0nx/willcall-app`, then `codex plugin add willcall@willcall` | Linux |
| Scoop | [`scoop.json`](templates/scoop.json) | `scoop install …/releases/latest/download/willcall.json` | Not yet |
| Homebrew | [`homebrew.rb`](templates/homebrew.rb) | needs a repository called `homebrew-tap` first | Linux |
| winget | [`winget`](templates/winget.yaml), three files | needs to be sent to `microsoft/winget-pkgs` | Not yet |
| Arch Linux | [`PKGBUILD`](templates/PKGBUILD), [`SRCINFO`](templates/SRCINFO) | needs to be sent to the AUR | Linux, built and not sent |
| The list of MCP servers | [`server.json`](templates/server.json) | nothing: programs read it | Not sent |

Some lists want the plugin in a repository of its own, and don’t take one that downloads its program: Anthropic’s directory, Google’s Antigravity and Cursor. `node packaging/standalone.mjs <new folder>` makes that one.

## With each release

1. In `Cargo.toml`, the new number. In `CHANGELOG.md`, the same number instead of “Next”, and the date under it.
2. A tag like `v0.3.0`. GitHub tests everything, builds the files, opens each one, and leaves a draft with what’s new taken from the changelog.
3. Someone looks at the draft and publishes it.
4. With the list of fingerprints from the release, this makes the files for the other places in a new folder, and puts the version in the plugin here. Commit the plugin:

       node packaging/fill.mjs 0.3.0 SHA256SUMS.txt packages

Do the last one soon: until then, the plugin gives people the version before. The run on GitHub also leaves that folder, under the name `packages`.

## The name

It’s written once: `NAME` in [`src/place.rs`](../src/place.rs), and `name` and `repository` in [`Cargo.toml`](../Cargo.toml). The scripts and templates here ask [`names.mjs`](names.mjs) for it. The two install scripts and `build.yml` have one line of their own, because they run without the rest. The pages, the plugin and the app say it in plain words, so there’s a command that changes everything at once:

    node packaging/rename.mjs "Fair Price" fair-price someone/fair-price

It says what’s left to do. These places outside keep a name once somebody uses it, so choose first:

| Where | The name there |
| --- | --- |
| GitHub | `af0nx/willcall-app`. It can change later, and the old address leads to the new one |
| Homebrew | `willcall`, in our own tap |
| winget | `af0nx.Willcall`. Another one is another package |
| AUR | `willcall-bin`. The same |
| The list of MCP servers | `io.github.af0nx/willcall`. The same |
| Anthropic’s directory, Cursor | `willcall`, and a repository called `willcall-plugin` |
| Claude Code, Codex | `willcall@willcall`. Nobody keeps a list, but people who have it stay with that name |
| A Mac | `app.willcall.desktop`. Another one is another app |
