// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// PV2-T17: the real wheel in a window the size of a screen's work area, for
// tests/render/test_wheel_fit.py. Arguments after "--": width height
// text-scale tools|convert x y out.png. It saves a picture and prints the
// ring's box in the window and every label's place, as JSON on one line.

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
            // Every petal label, as distances of its corners from the ring's
            // centre (in the ring's own units) and as a box in the window.
            const labels = []
            const walk = (item) => {
                for (const c of item.children) {
                    if (c.objectName === "petalLabel" && c.visible) {
                        const corners = [[0, 0], [c.width, 0], [0, c.height], [c.width, c.height]]
                        const inRing = corners.map(p => c.mapToItem(ring, p[0], p[1]))
                        const inWin = corners.map(p => c.mapToItem(win.contentItem, p[0], p[1]))
                        const centre = ring.width / 2
                        labels.push({ text: c.text,
                            radii: inRing.map(p => Math.hypot(p.x - centre, p.y - centre)),
                            left: Math.min(...inWin.map(p => p.x)), right: Math.max(...inWin.map(p => p.x)),
                            top: Math.min(...inWin.map(p => p.y)), bottom: Math.max(...inWin.map(p => p.y)) })
                    }
                    walk(c)
                }
            }
            walk(ring)
            console.log("RING " + JSON.stringify({ left: tl.x, top: tl.y, right: br.x, bottom: br.y,
                fit: wheel.fit, window: [win.width, win.height], dpr: win.devicePixelRatio,
                inner: wheel.innerRadius, outer: wheel.petalRadius, labels: labels }))
            win.contentItem.grabToImage(r => { r.saveToFile(win.args[6]); Qt.quit() })
        }
    }
}
