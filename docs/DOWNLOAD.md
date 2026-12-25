# How to get it, and how to check it

If the [Releases page](https://github.com/af0nx/willcall-app/releases) is empty, there are no downloads yet, and [building it](../README.md#build-it) is the only way.

## One line

On a Mac or Linux, in a terminal:

    curl -fsSL https://raw.githubusercontent.com/af0nx/willcall-app/main/install.sh | sh

On Windows, in PowerShell:

    irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1 | iex

It downloads the newest version, and before it installs anything it checks two things: that the file arrived whole, and with GitHub, that it was built there from this code. If GitHub says it wasn’t, nothing is installed. Then it opens Willcall. The same line puts a newer version in its place later.

It asks for no password and installs only for you: in Applications on a Mac, in `~/.local` on Linux, and in `%LOCALAPPDATA%\Programs` on Windows. You can read it before you run it: [`install.sh`](../install.sh), [`install.ps1`](../install.ps1).

Mac and Windows warn about programs that come through a browser, and mostly stay quiet about ones that come this way. That’s one more reason to check them.

To take it off, press **Quit Willcall** at the bottom of its page and run one of these. Your bets and results stay, and it tells you where.

    curl -fsSL https://raw.githubusercontent.com/af0nx/willcall-app/main/install.sh | sh -s -- remove

    & ([scriptblock]::Create((irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1))) -Remove

## Claude Desktop

For a Mac or Windows. The program is inside, so you don’t need anything else.

1. Download [`willcall.mcpb`](https://github.com/af0nx/willcall-app/releases/latest/download/willcall.mcpb) and open it. Claude shows you what it is and asks before it installs it.
2. Ask Claude *“What’s on tonight?”*, or tell it *“Open Willcall”* to see the page.

If nothing happens when you open the file, go to Claude’s **Settings**, then **Desktop app**, choose **Manage** next to **Extensions**, and drag it there.

## With a download

Your computer will warn you. Mac and Windows trust a program right away when its maker pays for a certificate, and we don’t have one. The warning is true: they don’t know us. [Check the file](#check-the-file) first if you like, and never turn a protection off for the whole computer because of us.

### Windows

1. Download `willcall-windows-x86_64.zip`.
2. Right-click it and choose **Extract All**. Don’t open it from inside the ZIP: Windows would run it from a temporary place.
3. In the new folder, open `Willcall`, and then `willcall.exe`.
4. If Windows says **“Windows protected your PC”**, choose **More info**, and then **Run anyway**.

No **Run anyway**? Then your computer only lets known programs run, because of Smart App Control or whoever manages it. Leave that on. Willcall doesn’t work there yet.

### Mac

1. Download `willcall-mac.zip` and open it. It works on Apple and Intel chips, from macOS 12 on.
2. Move **Willcall** to your **Applications** folder before you open it. From Downloads, a Mac runs it from a temporary place, and agents you connect would lose it.
3. Open it. The Mac says it can’t check it, or that Apple could not verify it. Close that message.
4. Go to **System Settings**, **Privacy & Security**, scroll down to the message about Willcall, and choose **Open Anyway**. The button is only there for a while after you tried to open it.

You do this once for each version.

### Linux

    mkdir willcall && tar xzf willcall-linux-x86_64.tar.gz -C willcall
    willcall/willcall

If it says that `GLIBC` wasn’t found, your system is older than the one we build on, Ubuntu 22.04. [Build it](../README.md#build-it) instead.

## What you see when it opens

A window with $10,000 of made-up money and the next games. It’s a window of its own if you have Chrome, Edge, Brave, Vivaldi or Chromium, and your browser if you don’t (`willcall --browser` always uses the browser).

Closing the window leaves Willcall running, so your orders keep their place. **Quit Willcall**, at the bottom of the page, closes it. To see the page again, open Willcall again.

## Check the file

Every file is built by GitHub from the code you can read here. With [GitHub’s command line](https://cli.github.com), this checks that it’s one of those, and that nobody changed it:

    gh attestation verify willcall-mac.zip --repo af0nx/willcall-app

Without it, compare the file’s fingerprint with its line in `SHA256SUMS.txt`, on the same page. That only tells you the download arrived whole:

    shasum -a 256 willcall-mac.zip                               # Mac
    certutil -hashfile willcall-windows-x86_64.zip SHA256        # Windows
    sha256sum willcall-linux-x86_64.tar.gz                       # Linux

## A new version

Willcall never looks for one by itself. Press **Look for a new version** at the bottom of any page: it asks GitHub once, and shows you how to get it.
