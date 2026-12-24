# How to open a download

This is for the files on the [Releases page](https://github.com/af0nx/willcall-app/releases). If that page is empty, there are no downloads yet, and [building it](../README.md#get-it) is the only way.

Your computer will warn you. Mac and Windows trust a program right away when its maker pays for a certificate, and we don’t have one. The warning is true: they don’t know us. [Check the file](#check-the-file) first if you like, and never turn a protection off for the whole computer because of us.

## Windows

1. Download `willcall-windows-x86_64.zip`.
2. Right-click it and choose **Extract All**. Don’t open it from inside the ZIP: Windows would run it from a temporary place.
3. In the new folder, open `Willcall`, and then `willcall.exe`.
4. If Windows says **“Windows protected your PC”**, choose **More info**, and then **Run anyway**.

No **Run anyway**? Then your computer only lets known programs run, because of Smart App Control or whoever manages it. Leave that on. Willcall doesn’t work there yet.

## Mac

1. Download `willcall-mac.zip` and open it. It works on Apple and Intel chips, from macOS 12 on.
2. Move **Willcall** to your **Applications** folder before you open it. From Downloads, a Mac runs it from a temporary place, and agents you connect would lose it.
3. Open it. The Mac says it can’t check it, or that Apple could not verify it. Close that message.
4. Go to **System Settings**, **Privacy & Security**, scroll down to the message about Willcall, and choose **Open Anyway**. The button is only there for a while after you tried to open it.

You do this once for each version.

## Linux

    mkdir willcall && tar xzf willcall-linux-x86_64.tar.gz -C willcall
    willcall/willcall

If it says that `GLIBC` wasn’t found, your system is older than the one we build on. [Build it](../README.md#get-it) instead.

## What you see when it opens

A window with $10,000 of made-up money and the next games. Closing the window leaves Willcall running, so your orders keep their place. **Quit Willcall**, at the bottom of the page, closes it. To see the page again, open Willcall again.

## Check the file

Every file is built by GitHub from the code you can read here. With [GitHub’s command line](https://cli.github.com), this checks that it’s one of those, and that nobody changed it:

    gh attestation verify willcall-mac.zip --repo af0nx/willcall-app

Without it, compare the file’s fingerprint with its line in `SHA256SUMS.txt`, on the same page. That only tells you the download arrived whole:

    shasum -a 256 willcall-mac.zip                               # Mac
    certutil -hashfile willcall-windows-x86_64.zip SHA256        # Windows
    sha256sum willcall-linux-x86_64.tar.gz                       # Linux
