# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later
"""GNOME Files (Nautilus): right-click › Convert with Pivot…, for every user.

Pivot's package installs this in /usr/share/nautilus-python/extensions/
(needs python3-nautilus). Files reads per-user scripts only, so without it
Ubuntu's own file manager would show no entry. It opens Pivot's wheel for
the selected files, as the Dolphin and Nemo menus do."""

import gettext

from gi.repository import GObject, Gio, Nautilus

_ = gettext.translation("pivot", fallback=True).gettext

# The types Pivot converts, as in the Dolphin and Nemo menus.
TYPES = frozenset({
    "application/pdf",
    "application/vnd.rar",
    "application/x-compressed-tar",
    "application/x-subrip",
    "application/x-tar",
    "application/zip",
    "audio/flac",
    "audio/mp4",
    "audio/mpeg",
    "audio/ogg",
    "audio/x-aiff",
    "audio/x-ms-wma",
    "audio/x-opus+ogg",
    "audio/x-wav",
    "image/avif",
    "image/bmp",
    "image/gif",
    "image/heic",
    "image/x-dcraw",
    "image/jpeg",
    "image/png",
    "image/svg+xml",
    "image/tiff",
    "image/webp",
    "text/vtt",
    "video/mp4",
    "video/quicktime",
    "video/webm",
    "video/x-matroska",
    "video/x-msvideo",
    "video/x-ms-wmv",
    "application/msword",
    "application/vnd.ms-excel",
    "application/vnd.ms-powerpoint",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.oasis.opendocument.text",
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.oasis.opendocument.presentation",
    "application/rtf",
    "application/epub+zip",
    "text/markdown",
    "text/html",
    "text/csv",
    "text/tab-separated-values",
})


def convertible(item):
    return (not item.is_directory() and item.get_uri_scheme() == "file"
            and item.get_mime_type() in TYPES)


class PivotMenu(GObject.GObject, Nautilus.MenuProvider):
    def get_file_items(self, files):
        if not files or not all(convertible(f) for f in files):
            return []
        item = Nautilus.MenuItem(
            name="Pivot::Convert",
            label=_("Convert with Pivot…"),
            tip=_("Open Pivot's wheel of formats for these files"),
            icon="io.github.m_umair_khan_dev.pivot",
        )
        item.connect("activate", self.convert, [f.get_uri() for f in files])
        return [item]

    def convert(self, _item, uris):
        try:
            Gio.Subprocess.new(["pivot-app", *uris], Gio.SubprocessFlags.NONE)
        except Exception as error:  # Pivot missing or broken: say so in the log only
            print(f"Pivot: {error}")
