// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// PV2-T17: the real wheel in a window the size of a screen's work area, for
// tests/render/test_wheel_fit.py. Arguments after "--": width height
// text-scale tools|convert x y out.png. It saves a picture and prints the
// ring's box in the window, as JSON on one line.

import QtQuick
import QtQuick.Window
import "../../crates/pivot-ui/qml"

Window {
    id: win
    readonly property var args: {
        const a = Qt.application.arguments
        return a.slice(a.indexOf("--") + 1)
    }
    width: Number(args[0])
    height: Number(args[1])
    visible: true
    color: "#3a3f47"

    PivotTheme {
        id: theme
        textScale: Number(win.args[2])
        motion: false
    }

    Wheel {
        id: wheel
        theme: theme
        iconsShown: win.args[3] === "tools"
        title: "Convert and edit"
    }

    readonly property var convert: ["WEBP", "AVIF", "JPEG XL", "PNG", "TIFF", "PDF", "ICO"]
    readonly property var tools: [["tool:resize", "Resize"], ["tool:compress", "Compress"],
        ["tool:rotate", "Rotate"], ["tool:crop", "Crop"], ["tool:strip", "Remove details"],
        ["tool:rename", "Rename"], ["tool:watermark", "Watermark"]]

    Timer {
        interval: 50
        running: true
        onTriggered: {
            const list = win.args[3] === "tools" ? win.tools : win.convert.map(l => ["to:" + l, l])
            const petals = list.map((p, i) => ({ id: p[0], label: p[1], angle: -90 + i * 45 }))
            petals.push({ id: "more", label: "More", angle: -90 + list.length * 45 })
            wheel.open({ petals: petals, more: [], centre: "photo.jpg · 4 MB" },
                       Number(win.args[4]), Number(win.args[5]))
            shot.start()
        }
    }
    Timer {
        id: shot
        interval: 400
        onTriggered: {
            const ring = Array.from(wheel.children).find(c => c.objectName === "ring")
            const tl = ring.mapToItem(win.contentItem, 0, 0)
            const br = ring.mapToItem(win.contentItem, ring.width, ring.height)
            console.log("RING " + JSON.stringify({ left: tl.x, top: tl.y, right: br.x, bottom: br.y,
                fit: wheel.fit, window: [win.width, win.height], dpr: win.devicePixelRatio }))
            win.contentItem.grabToImage(r => { r.saveToFile(win.args[6]); Qt.quit() })
        }
    }
}
