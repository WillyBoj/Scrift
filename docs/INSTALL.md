# Installing Scrift

[Windows](#windows) · [Mac](#mac) · [Linux](#linux) · [Updates](#updates)

## Why is there a warning?

Scrift is a hobby project. It isn't signed with a Microsoft or Apple
developer certificate, because that costs money every year and takes time and
paperwork that I don't want to spend on a free spare-time project. That is why
Windows and macOS warn you the first time you open it.

You should never run something you aren't confident is safe. The source code is
all here, so you can see what it does, or
[build it yourself](DEVELOPMENT.md).

Scrift is provided as it is, without any warranty. You use it on your own
responsibility, so keep backups of work that matters.

## Windows

For Windows 10 and 11.

1. Download **Scrift_…_x64-setup.exe** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
2. Run it. If Windows says "Windows protected your PC", click **More info**
   and then **Run anyway**.
3. Start Scrift from the Start menu, or double-click a `.scrift` file.

It installs for your user only.

## Mac

For macOS 11 or newer, on both Apple Silicon and Intel Macs. I don't have a
Mac myself, so this version has had little testing. Please
[tell me](https://github.com/WillyBoj/Scrift/issues) how it works for you.

1. Download **Scrift_…_universal.dmg** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
2. Open it and drag **Scrift** into **Applications**.
3. Open Scrift. The first time, macOS says it can't check the app and won't
   open it. Click **Done**.
4. Go to **System Settings → Privacy & Security**, scroll down to the message
   about Scrift and click **Open Anyway**. After that it opens normally.

If macOS says that Scrift "is damaged and can't be opened", open Terminal, run
this, and open Scrift again:

```
xattr -dr com.apple.quarantine /Applications/Scrift.app
```

## Linux

For 64-bit PCs (x86-64). Both files are in the
[latest release](https://github.com/WillyBoj/Scrift/releases/latest).

**AppImage** runs on most distributions and updates itself. Make it executable
and run it:

```
chmod +x Scrift_*_amd64.AppImage
./Scrift_*_amd64.AppImage
```

If it says FUSE is missing, install `libfuse2` (on Ubuntu 24.04 and newer it is
called `libfuse2t64`).

**.deb** is for Ubuntu, Debian and the like. It adds a menu entry, and
`.scrift` files open in Scrift:

```
sudo apt install ./Scrift_*_amd64.deb
```

Spell checking uses the system's dictionaries. For Danish, install
`hunspell-da`.

## Updates

Scrift looks for a new version when it starts, on Windows, Mac and the Linux
AppImage. You can also look yourself under **File → About & updates**. With the
`.deb`, install the new version the same way as the first one.

Next: [write your first document](GUIDE.md#your-first-document).
