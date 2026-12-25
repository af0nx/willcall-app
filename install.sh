#!/bin/sh
# Installs Willcall on a Mac or on Linux, or puts the newest version in its place. Only for you: no password, and nothing outside your home and your Applications.
#
#   curl -fsSL https://raw.githubusercontent.com/af0nx/willcall-app/main/install.sh | sh
#
# It downloads one file from github.com/af0nx/willcall-app/releases, checks that it arrived whole and that GitHub built it from this code, and opens Willcall the first time.
# To take it off again, end the same line with:  | sh -s -- remove
set -eu

# Everything is inside main, so half a download does nothing.
main() {
  repo=af0nx/willcall-app; github=https://github.com/$repo; api=https://api.github.com/repos/$repo; only='=https'; apps=/Applications
  # The tests put a made-up GitHub on this same computer. No other address is taken.
  case "${WILLCALL_TEST_SITE:-}" in http://127.0.0.1:[0-9]*) github=$WILLCALL_TEST_SITE/$repo; api=$WILLCALL_TEST_SITE/repos/$repo; only='=http'; apps=$HOME/Applications;; esac
  bin=$HOME/.local/bin; lib=$HOME/.local/lib/willcall; share=${XDG_DATA_HOME:-$HOME/.local/share}; menu=$share/applications/willcall.desktop; icon=$share/icons/hicolor/512x512/apps/willcall.png
  os=$(uname -s); [ -w "$apps" ] || apps=$HOME/Applications; [ ! -d "$HOME/Applications/Willcall.app" ] || apps=$HOME/Applications; app=$apps/Willcall.app
  want=; start=yes; for a in "$@"; do case $a in remove) remove; return;; --no-open) start=no;; *) want=${a#v};; esac; done

  [ -z "${SUDO_USER:-}" ] || stop "Run it without sudo. Willcall is installed only for you, and doesn’t need more."
  case "$os $(uname -m)" in
    Darwin\ *) file=willcall-mac.zip;;
    Linux\ x86_64) file=willcall-linux-x86_64.tar.gz;;
    *) stop "There’s no download for this computer yet ($os $(uname -m)). You can build it: $github#build-it";;
  esac

  tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; trap 'exit 1' INT TERM HUP
  if [ -z "$want" ]; then
    # GitHub sends whoever asks for the latest one to an address that ends in its number.
    to=$(curl -sS --proto "$only" --max-time 30 -o /dev/null -w '%{redirect_url}' "$github/releases/latest") || stop "We couldn’t reach GitHub. Nothing changed."
    case $to in "$github/releases/tag/v"*) want=${to#"$github/releases/tag/v"};; "$github/releases") stop "There’s no version to download yet. You can build it: $github#build-it";; *) stop "GitHub’s answer made no sense, so nothing changed.";; esac
  fi
  case $want in *[!0-9.]* | .* | *. | *..* | *.*.*.*) want=;; *.*.*) ;; *) want=;; esac; [ -n "$want" ] || stop "That isn’t a version of Willcall. Nothing changed."

  say "Downloading Willcall $want"
  for f in "$file" SHA256SUMS.txt; do get "$github/releases/download/v$want/$f" "$tmp/$f" || stop "We couldn’t download $f. Nothing changed."; done
  sum=$(cd "$tmp" && { sha256sum "$file" 2>/dev/null || shasum -a 256 "$file"; } | cut -d' ' -f1)
  [ ${#sum} = 64 ] && grep -qxE "$sum [ *]$file" "$tmp/SHA256SUMS.txt" || stop "The file isn’t the one in the release. It may have been cut short, or changed. Nothing was installed."
  # The list above comes from the same place as the file. This doesn’t: GitHub keeps what its own machines built, and from which code.
  code=$(curl -sS --proto "$only" --max-time 30 -o "$tmp/built" -w '%{http_code}' "$api/attestations/sha256:$sum" 2>/dev/null) || code=000
  case "$code $(tr -d ' \n\r\t' <"$tmp/built" 2>/dev/null | cut -c1-19)" in
    '200 {"attestations":[{'*) say "Checked: GitHub built this file from the code you can read there.";;
    '200 {"attestations":[]'* | 404*) stop "GitHub says it didn’t build this file. Nothing was installed. Please tell us: $github/security";;
    *) say "GitHub couldn’t say right now if it built this file. It did arrive whole. To check it later: $github/blob/main/docs/DOWNLOAD.md#check-the-file";;
  esac

  new=no
  if [ "$os" = Darwin ]; then
    ditto -x -k "$tmp/$file" "$tmp/new"; codesign --verify --deep --strict "$tmp/new/Willcall.app" || stop "The app inside is broken. Nothing was installed."
    works "$tmp/new/Willcall.app/Contents/MacOS/willcall"; [ -e "$app" ] || new=yes; swap "$tmp/new/Willcall.app" "$app"; exe=$app/Contents/MacOS/willcall
  else
    mkdir "$tmp/new"; tar -xzf "$tmp/$file" -C "$tmp/new"; works "$tmp/new/willcall"; [ -e "$lib" ] || new=yes; swap "$tmp/new" "$lib"; exe=$lib/willcall
    # A home folder with odd letters in it would need its own rules in that file. Then there’s no menu entry, and typing willcall still works.
    case $exe in *[!A-Za-z0-9/._\ -]*) ;; *)
      mkdir -p "${menu%/*}" "${icon%/*}"; cp "$lib/willcall.png" "$icon" 2>/dev/null || :
      printf '[Desktop Entry]\nType=Application\nName=Willcall\nComment=Practice bets at real prices\nExec="%s"\nIcon=willcall\nTerminal=false\nCategories=Game;Sports;\n' "$exe" >"$menu";;
    esac
  fi
  mkdir -p "$bin"; ln -sf "$exe" "$bin/willcall"
  say "Willcall $want is in ${exe%/Contents/MacOS/willcall}"
  case ":$PATH:" in *":$bin:"*) ;; *) say "To open it by typing willcall, add this line to your shell’s settings file: export PATH=\"\$HOME/.local/bin:\$PATH\"";; esac
  if [ $new = no ]; then say "If it’s open, press Quit Willcall at the bottom of its page and open it again."
  elif [ $start = yes ] && { [ "$os" = Darwin ] || [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; }; then say "Opening it. Next time, open it like any other app."; if [ "$os" = Darwin ]; then open "$app"; else (cd / && nohup "$exe" >/dev/null 2>&1 &); fi
  else say "Open it like any other app, or type willcall."; fi
}
say() { printf '%s\n' "$@"; }
stop() { printf '%s\n' "$@" >&2; exit 1; }
get() { curl -fsSL --proto "$only" --retry 2 --max-time 600 -o "$2" "$1"; }
# The program has to run here and say the version we asked for, before it takes the place of the old one.
works() { said=$("$1" --version 2>&1) || case $said in *GLIBC*) stop "Your system is older than the one we build on, so this file can’t run here. You can build it: $github#build-it";; *) stop "The program doesn’t run here: $said";; esac; [ "$said" = "willcall $want" ] || stop "The program says it’s “$said”, not $want. Nothing was installed."; }
# In one move, so there’s always a whole Willcall there.
swap() { mkdir -p "${2%/*}"; rm -rf "$2.new" "$2.old"; cp -R "$1" "$2.new"; [ ! -e "$2" ] || mv "$2" "$2.old"; mv "$2.new" "$2"; rm -rf "$2.old"; }
remove() {
  rm -rf "$lib" "$menu" "$icon"; [ "$os" != Darwin ] || rm -rf "$app"; [ ! -L "$bin/willcall" ] || rm "$bin/willcall"
  if [ "$os" = Darwin ]; then data="$HOME/Library/Application Support/Willcall"; else data=$share/willcall; fi
  say "Willcall is gone. If it was open, press Quit Willcall on its page." "Your bets and results are still in $data. Delete that folder if you don’t want them."
}
main "$@"
