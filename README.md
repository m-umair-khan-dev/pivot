<!--
SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
SPDX-License-Identifier: GPL-3.0-or-later
-->

<div align="center">

<img src="data/icons/hicolor/128x128@2/apps/io.github.m_umair_khan_dev.pivot.png" width="128" height="128" alt="Pivot's icon: a page that turns on a pin and becomes another">

# Pivot

**Convert and edit any file on Linux in two clicks. Nothing leaves your computer.**

Pictures, video, sound, documents and PDFs: pick a file, pick a format, done.

[![CI](https://github.com/m-umair-khan-dev/pivot/actions/workflows/ci.yml/badge.svg)](https://github.com/m-umair-khan-dev/pivot/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/m-umair-khan-dev/pivot?label=download)](https://github.com/m-umair-khan-dev/pivot/releases/latest)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

[**Download**](#install) · [What it does](#what-it-does) · [With Steward](#with-steward) · [For developers](#for-developers)

<img src="docs/screenshots/hero.png" width="100%" alt="Ubuntu's Files with Convert with Pivot… chosen in the right-click menu, and Pivot's wheel of formats (PNG, WebP, TIFF, AVIF, BMP) open for the photo">

</div>

## See it in action

<p align="center"><img src="docs/screenshots/pivot-flow.gif" width="88%" alt="Right-click a photo in Files, choose Convert with Pivot…, pick PNG on the wheel, and mountains.png appears next to mountains.jpg"></p>

## How it works

<table>
<tr>
<td width="33%"><img src="docs/screenshots/step-1-right-click.png" alt="Step 1: Convert with Pivot… in the file's right-click menu"></td>
<td width="33%"><img src="docs/screenshots/step-2-pick.png" alt="Step 2: Pivot's wheel of formats around the photo"></td>
<td width="33%"><img src="docs/screenshots/step-3-done.png" alt="Step 3: mountains.png next to the original, and Pivot saying it saved it"></td>
</tr>
<tr>
<td align="center"><b>Right-click</b> any picture, video, song or document</td>
<td align="center"><b>Pick a format</b> on the wheel</td>
<td align="center"><b>Done:</b> the new file sits next to the original</td>
</tr>
</table>

### Works on your distro

<table>
<tr>
<td width="50%"><img src="docs/screenshots/step-1-right-click.png" alt="Ubuntu 26.10: Convert with Pivot… in GNOME Files"></td>
<td width="50%"><img src="docs/screenshots/cachyos-right-click.png" alt="CachyOS (Arch Linux): the same Convert with Pivot… in GNOME Files"></td>
</tr>
<tr>
<td align="center"><b>Ubuntu</b> 26.10</td>
<td align="center"><b>Arch Linux</b> (CachyOS)</td>
</tr>
</table>

Also in **Dolphin** (KDE), **Nemo** (Cinnamon), **PCManFM** (LXDE, LXQt) and **Caja** (MATE), and built into [Steward](https://github.com/m-umair-khan-dev/steward).

## Why Pivot

- **Two clicks, no menus to dig through.** Select a file and a wheel of the formats it can become opens around it. Choose one and the new file appears next to the old one.
- **Private.** Everything runs on your computer. No uploads, no account, no web service reading your files.
- **Safe.** Your original is never changed or overwritten. Each conversion runs in a sandbox that cannot see your home folder or the network.
- **One tool instead of ten.** The proven engines Linux already has (FFmpeg, libvips, Poppler, Ghostscript, Pandoc, LibreOffice, Tesseract, ExifTool) behind one simple window.

## What it does

| | |
|---|---|
| **Convert** | Pictures (JPEG, PNG, WebP, HEIC, AVIF, TIFF, GIF, camera RAW), video (MP4, MOV, MKV, WebM, GIF), sound (MP3, M4A, FLAC, OGG, Opus, WAV), documents (Word, OpenDocument, EPUB, Markdown, HTML, RTF), office files and spreadsheets, archives and subtitles |
| **PDF** | Merge, split, organize pages, PDF to pictures, text, Markdown (headings and tables kept), Word or EPUB, archive-ready PDF/A, recognize text in scans, compress |
| **Pictures** | Compress, resize, crop, edit or remove hidden details (location, camera), make a collage |
| **Video and sound** | Trim, split, join, change speed, remove sound, save frames, even out the volume, bleep a word, mono and stereo |

<table>
<tr>
<td width="33%"><img src="docs/screenshots/tool-light.png" alt="Compress: holiday.jpg went from 53 kB to 25 kB, 53% smaller"></td>
<td width="33%"><img src="docs/screenshots/trim-light.png" alt="Trim: a video's frames with two handles, 1.5 seconds selected"></td>
<td width="33%"><img src="docs/screenshots/wheel-light.png" alt="Inside Steward: the wheel open over a photo in the file manager"></td>
</tr>
<tr>
<td align="center"><b>Half the size,</b> same picture</td>
<td align="center"><b>Trim to the frame</b> on a strip of the video</td>
<td align="center"><b>Built into Steward,</b> with Undo</td>
</tr>
</table>

## Install

**Ubuntu 26.10:** download the `.deb` from the [latest release](https://github.com/m-umair-khan-dev/pivot/releases/latest) and open it, or:

```sh
sudo apt install ./pivot_*_amd64.deb
```

apt also installs the programs Pivot converts with. If you leave some out, Pivot simply offers fewer formats.

**Steward users:** turn Pivot on in Steward's *Preferences › Extensions*. Steward installs it for you from this page, after checking it.

**Arch Linux, CachyOS, EndeavourOS, Manjaro:** build the package from a checkout:

```sh
git clone https://github.com/m-umair-khan-dev/pivot && cd pivot/packaging/arch && makepkg -si
```

Install the optional engines you want (`ffmpeg`, `libvips`, `poppler`, `qpdf`, `ghostscript`…), and `python-nautilus` for the menu in GNOME Files.

Ubuntu 24.04 and 26.04, Flatpak and Snap packages are planned. Until then you can [build from source](#for-developers).

### Updates

Pivot checks for a newer version once a day and tells you in its window, or with a notification that has an *Install* button. Under *Updates* in Pivot's window you can choose:

- **Tell me** (the default): you decide when to install. Installing asks for your password.
- **Install automatically**: asks for your password once, then installs new versions by itself.
- **Don't check**: Pivot never looks.

The `.deb` installs its own updates, checked against the release's checksums. On Arch, Pivot tells you a new version is out and you update the package as usual. Details are in [docs/updates.md](docs/updates.md).

## How to use it

- **From your file manager:** right-click files, then *Convert with Pivot* (Files, Dolphin, Nemo, PCManFM and Caja with `caja-actions`). The wheel opens on its own, right where you clicked; pick a format, or click beside it to close it. Prefer a window? Tick *Open files from other apps in this window* in Pivot's window.
- **While dragging files:** tap Shift during a drag, or hold Shift before you start it, and the wheel opens under the pointer. Drop on a format. On GNOME this needs the Pivot Drag Wheel extension, on KDE Plasma (Wayland) the `pivot-kwin` package, and on X11 desktops (MATE, Xfce, LXQt, Cinnamon) it works out of the box. See [`shell/`](shell/).
- **From the Pivot window:** drop files on it, or choose them.
- **From the terminal:** `pivot ops photo.heic` lists what a file can become, `pivot run convert:image/jpeg photo.heic` makes `photo.jpg` beside it, and `pivot run tool:compress *.png` makes smaller copies. `--json` makes the output easy to script.
- **From another app:** Pivot offers a D-Bus service (`Pivot1`), so any program can ask it to convert files. See [`interfaces/`](interfaces/).

## With Steward

[Steward](https://github.com/m-umair-khan-dev/steward), a file manager for GNOME by the same author, uses Pivot as an extension. Turn it on and *Convert…* appears in Steward's menus, the wheel opens while you drag files, and *Undo* takes back any conversion. Inside Steward, Pivot wears Steward's colours.

## Privacy and safety

- Pivot converts without any network connection. Its only request is the daily update check to GitHub (*Updates › Don't check* turns it off), and it sends nothing but the request itself.
- Each engine runs inside [bubblewrap](https://github.com/containers/bubblewrap): it sees only the file it converts, through read-only access, and the folder it writes to. It has no network and no view of your home folder.
- Results are written beside the original under a new name. Pivot never overwrites a file, and moving an original to the Trash only happens if you ask for it.
- A sandboxed app (Flatpak or Snap) has to be allowed once before it can use Pivot without showing its window.

## For developers

Everything builds and runs in Docker, so you need nothing else on your computer:

```sh
make image      # the build image: Ubuntu, Rust, Qt 6 and the engines
make test       # unit and engine tests, with the sandbox on and off
make dbus-test  # the Pivot1 D-Bus contract against a real Pivot
make deb        # the .deb, into dist/
make install    # install for you in ~/.local (make uninstall removes it)
```

Pivot is written in Rust with a Qt Quick interface (cxx-qt). Its parts are in [`crates/`](crates/): `pivot-core` (formats, engines, sandbox, jobs), `pivot-cli`, `pivot-app`, `pivot-ui` (the screens, also installed as the QML module `Pivot.Screens` for other apps), `pivot-client` (a Rust client for `Pivot1`) and `pivot-pdf-markdown`.

Releases: push a tag `vX.Y.Z` that matches `Cargo.toml`, and the [release workflow](.github/workflows/release.yml) tests, builds the `.deb` and publishes it with `SHA256SUMS`.

What is done and what is next: [docs/STATUS.md](docs/STATUS.md).

## Licence

Pivot is free software under the [GNU General Public License, version 3 or later](LICENSE). Made by [Muhammad Umair Khan](https://github.com/m-umair-khan-dev). If you build on it, please keep the [NOTICE](NOTICE).
