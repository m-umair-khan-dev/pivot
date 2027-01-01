// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// Pivot's window: drop files (or choose them) and pick what to make on the
// wheel, or choose files for a tool (Compress…) on the tools wheel; jobs are
// listed below. Other programs reach the same window over
// D-Bus (ShowWheel), and are asked about once before they may run jobs
// without showing it.
import QtQuick
import QtQuick.Dialogs
import Pivot.Ui

Window {
    id: win

    width: 560
    height: 600
    minimumWidth: 420
    minimumHeight: 420
    title: qsTr("Pivot")
    color: theme.surface
    // Started as a service (D-Bus activation), the window shows only when
    // something needs it.
    visible: false
    Component.onCompleted: if (!host.startsHidden()) show()
    // The app ends by itself only while none of its windows is on screen.
    readonly property bool anyShown: visible || floatWin.visible
    onAnyShownChanged: host.windowVisible(anyShown)
    // Closed while jobs run (or started for D-Bus), the window hides and the
    // app ends by itself once nothing needs it.
    onClosing: (close) => {
        if (host.busy > 0 || host.startsHidden()) {
            close.accepted = false
            hide()
        }
    }

    property string wheelFolder: ""   // output folder a ShowWheel asked for
    property var pending: []          // URIs waiting for the wheel
    property int wheelToken: -1       // a D-Bus ShowWheel waiting for an answer
    property int allowToken: -1
    property string allowApp: ""
    property string wheelMode: "convert"   // or "tools"
    // Pivot's updates (PV5-T01): read while the window shows.
    property var updates: JSON.parse(host.updateState())
    function refreshUpdates() { updates = JSON.parse(host.updateState()) }
    Timer {
        interval: 1000
        repeat: true
        running: win.visible
        triggeredOnStart: true
        onTriggered: win.refreshUpdates()
    }
    property var toolsModel: null

    // Pivot's colours: its host's look while it follows one (Steward, with
    // "Steward's colours" chosen, PX-T06), else its own.
    readonly property var hostLook: host.hostLook ? JSON.parse(host.hostLook) : null
    readonly property QtObject theme: hostLook ? hostTheme : ownTheme

    PivotTheme {
        id: ownTheme
        // Follows the desktop's light or dark style where Qt can tell
        // (Qt 6.5+); Qt 6.4 keeps light (AGENTS rule 13: probe, don't compare versions).
        dark: Qt.styleHints.colorScheme !== undefined && Qt.styleHints.colorScheme === Qt.Dark
    }

    // The host's look (appearance.schema.json) under Pivot's token names.
    PivotTheme {
        id: hostTheme
        readonly property var c: win.hostLook ? (win.hostLook.colors || {}) : {}
        readonly property var t: win.hostLook ? (win.hostLook.text || {}) : {}
        readonly property var sh: win.hostLook ? (win.hostLook.shape || {}) : {}
        readonly property var mo: win.hostLook ? (win.hostLook.motion || {}) : {}
        dark: !!(win.hostLook && win.hostLook.dark)
        highContrast: !!(win.hostLook && win.hostLook.high_contrast)
        accent: c.accent || ownTheme.accent
        accentInk: c.on_accent || ownTheme.accentInk
        surface: c.surface || ownTheme.surface
        surfaceRaised: c.surface_raised || ownTheme.surfaceRaised
        ink: c.on_surface || ownTheme.ink
        muted: c.muted || ownTheme.muted
        outline: c.outline || ownTheme.outline
        focus: c.focus || accent
        danger: c.danger || ownTheme.danger
        scrim: c.scrim || ownTheme.scrim
        textScale: t.scale || 1.0
        bodyPx: t.body_px || 14 * textScale
        smallPx: t.small_px || 12.5 * textScale
        family: t.family || Qt.application.font.family
        radius: sh.radius_px || 14
        radiusSmall: sh.radius_small_px || 9
        motion: mo.enabled !== false
        duration: mo.duration_ms !== undefined ? mo.duration_ms : 120
    }

    PivotHost {
        id: host
        onWheelRequested: (token, uris, x, y, outputFolder) => {
            // Files from a file manager or another program: the wheel on its
            // own, under the pointer, unless "Open in a window" is chosen.
            if (!win.visible && !host.opensInWindow()
                    && floatWin.summon(JSON.parse(uris), token, outputFolder))
                return
            win.show(); win.raise(); win.requestActivate()
            console.info("pivot: wheel in the window")
            win.wheelToken = token
            win.wheelFolder = outputFolder
            win.openWheel(JSON.parse(uris), win.width / 2, (win.height - jobs.height) / 2)
        }
        onPresentRequested: { win.show(); win.raise(); win.requestActivate() }
        // Another program ran a tool and wants the person to see its options.
        onToolRequested: (token, uris, operation, outputFolder, options) => {
            win.show(); win.raise(); win.requestActivate()
            const model = JSON.parse(host.tools(uris, wheel.rtl))
            const op = (model.operations || []).find(o => o.id === operation)
            if (!op)
                return host.wheelClosed(token, -1)
            toolWindow.open(model, op, outputFolder, JSON.parse(options), token)
        }
        // The GNOME Shell extension (P4) or pivot-drag on X11 (PV4-T03) saw
        // the Shift gesture during a drag.
        onDropTargetRequested: (x, y) => dropWin.summon(x, y)
        onDropTargetDismissed: dropWin.dismiss()
        // A job the floating wheel started, ended while no window shows it.
        onJobFinished: (id, result) => {
            if (floatWin.jobs.indexOf(id) < 0)
                return
            floatWin.jobs = floatWin.jobs.filter(j => j !== id)
            if (!win.visible)
                win.announce(result ? JSON.parse(result) : null)
        }
        onAllowRequested: (token, app) => {
            win.show(); win.raise(); win.requestActivate()
            win.allowToken = token
            win.allowApp = app
        }
    }

    function openWheel(uris, x, y) {
        pending = uris
        wheelMode = "convert"
        const json = host.wheel(JSON.stringify(uris), wheel.rtl)
        const model = JSON.parse(json)
        if (model.error) {
            message.text = qsTr("Pivot cannot work with %1.").arg(model.error.split("/").pop())
            finishWheel(-1)
            return
        }
        if (!model.petals.length) {
            message.text = qsTr("Nothing to convert for this file.")
            finishWheel(-1)
            return
        }
        message.text = ""
        wheel.open(model, x, y)
    }

    function openTools(uris, x, y) {
        pending = uris
        const model = JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl))
        if (model.error) {
            message.text = qsTr("Pivot cannot work with %1.").arg(model.error.split("/").pop())
            return
        }
        if (!model.petals.length) {
            message.text = uris.length > 1 ? qsTr("No tool works on all of these files.")
                                           : qsTr("No tool works on this file yet.")
            return
        }
        message.text = ""
        toolsModel = model
        wheelMode = "tools"
        wheel.open(model, x, y)
    }

    function openTool(id, model) {
        const op = (model.operations || []).find(o => o.id === id)
        if (op)
            toolWindow.open(model, op, wheelFolder)
    }

    function finishWheel(job) {
        if (wheelToken >= 0) {
            host.wheelClosed(wheelToken, job)
            wheelToken = -1
            wheelFolder = ""
        }
    }

    function fileName(uri) {
        return decodeURIComponent(String(uri).split("/").pop() || "")
    }

    function announce(result) {
        if (!result)
            return
        const outputs = result.outputs || []
        if (result.state === "done" && outputs.length) {
            const first = String(outputs[0].output)
            const folder = first.substring(0, first.lastIndexOf("/"))
            host.notify(outputs.length === 1 ? qsTr("Saved %1").arg(fileName(first))
                                             : qsTr("Saved %1 files").arg(outputs.length),
                        qsTr("In %1").arg(fileName(folder)), first, qsTr("Show in Folder"))
        } else if (result.state === "failed") {
            host.notify(qsTr("Pivot could not finish"),
                        result.error ? result.error.message : qsTr("Failed"), "", "")
        }
    }

    function urlsToUris(urls) {
        const out = []
        for (let i = 0; i < urls.length; i++)
            out.push(String(urls[i]))
        return out
    }

    // The drop area: the whole window except the job list.
    Rectangle {
        id: dropZone
        objectName: "dropZone"
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 16 }
        height: parent.height - jobs.height - 48
        radius: theme.radius
        color: drop.containsDrag ? Qt.tint(theme.surfaceRaised, Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.12))
                                 : theme.surfaceRaised
        border.color: drop.containsDrag ? theme.accent : theme.outline
        border.width: drop.containsDrag ? 2 : 1
        Accessible.role: Accessible.Grouping
        Accessible.name: qsTr("Drop files here")

        Column {
            anchors.centerIn: parent
            width: parent.width - 48
            spacing: 12
            // Out of the way while the wheel is open over it: its words and
            // buttons showed through the wheel.
            opacity: wheel.visible ? 0 : 1
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: win.theme.duration } }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                text: qsTr("Drop files here")
                color: theme.ink
                font.pixelSize: theme.bodyPx * 1.5
                font.weight: Font.DemiBold
                font.family: theme.family
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                text: qsTr("Then choose what to make. The originals are kept; results go beside them.")
                color: theme.muted
                font.pixelSize: theme.bodyPx
                font.family: theme.family
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                PivotButton {
                    id: choose
                    objectName: "chooseFiles"
                    theme: win.theme
                    primary: true
                    text: qsTr("Choose Files…")
                    onClicked: { picker.forTools = false; picker.open() }
                }
                PivotButton {
                    objectName: "chooseForTool"
                    theme: win.theme
                    text: qsTr("Use a Tool…")
                    accessibleName: qsTr("Choose files to use a tool on")
                    onClicked: { picker.forTools = true; picker.open() }
                }
            }
            Text {
                id: message
                objectName: "message"
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                visible: text !== ""
                color: theme.danger
                font.pixelSize: theme.bodyPx
                font.family: theme.family
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
            }
            // PV2-T15: files from a file manager get the wheel on its own,
            // under the pointer. This brings back the window instead.
            Rectangle {
                id: opensToggle
                objectName: "opensInWindow"
                property bool checked: host.opensInWindow()
                function flip() { checked = !checked; host.setOpensInWindow(checked) }
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(parent.width, opensRow.implicitWidth + 20)
                height: Math.max(44, opensText.implicitHeight + 16)
                radius: win.theme.radiusSmall
                color: opensArea.containsMouse ? win.theme.surface : "transparent"
                border.color: activeFocus ? win.theme.focus : "transparent"
                border.width: 2
                activeFocusOnTab: true
                Accessible.role: Accessible.CheckBox
                Accessible.name: opensText.text
                Accessible.checkable: true
                Accessible.checked: checked
                Accessible.onPressAction: flip()
                Keys.onSpacePressed: flip()
                Row {
                    id: opensRow
                    anchors.centerIn: parent
                    spacing: 10
                    layoutDirection: Qt.application.layoutDirection
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 18 * win.theme.textScale
                        height: width
                        radius: 4
                        color: opensToggle.checked ? win.theme.accent : "transparent"
                        border.color: opensToggle.checked ? win.theme.accent : win.theme.muted
                        border.width: 2
                        PivotIcon {
                            anchors.centerIn: parent
                            visible: opensToggle.checked
                            name: "check"
                            size: parent.width - 2
                            stroke: 2.5
                            color: win.theme.accentInk
                        }
                    }
                    Text {
                        id: opensText
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, opensToggle.parent.width - 60)
                        wrapMode: Text.Wrap
                        text: qsTr("Open files from other apps in this window")
                        color: win.theme.muted
                        font.pixelSize: win.theme.smallPx
                        font.family: win.theme.family
                    }
                }
                MouseArea {
                    id: opensArea
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: opensToggle.flip()
                }
            }
            // PV5-T01: a newer Pivot, and what to do about updates.
            Rectangle {
                id: updateBanner
                objectName: "updateBanner"
                readonly property var st: win.updates
                readonly property bool failedInstall: st.stage === "failed" && st.problem === "install"
                visible: st.stage === "available" || st.stage === "installing" || st.stage === "installed" || failedInstall
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(parent.width, Math.max(bannerText.implicitWidth, bannerButtons.implicitWidth) + 24)
                height: bannerColumn.implicitHeight + 16
                radius: win.theme.radiusSmall
                color: win.theme.surface
                border.color: win.theme.outline
                Accessible.role: Accessible.AlertMessage
                Accessible.name: bannerText.text
                Column {
                    id: bannerColumn
                    anchors.centerIn: parent
                    width: parent.width - 24
                    spacing: 8
                    Text {
                        id: bannerText
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        color: win.theme.ink
                        font.pixelSize: win.theme.smallPx
                        font.family: win.theme.family
                        text: {
                            const st = updateBanner.st
                            if (st.stage === "installing") return qsTr("Installing Pivot %1…").arg(st.latest)
                            if (st.stage === "installed") return qsTr("Pivot %1 is installed. It starts the next time Pivot opens.").arg(st.latest)
                            if (updateBanner.failedInstall) return qsTr("Pivot could not install its update.")
                            if (!st.canInstall) return qsTr("Pivot %1 is available. Update it with your package manager.").arg(st.latest)
                            if (st.problem === "refused") return qsTr("Pivot %1 is available. It was not installed: the password was not given.").arg(st.latest)
                            return qsTr("Pivot %1 is available.").arg(st.latest)
                        }
                    }
                    Row {
                        id: bannerButtons
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: 8
                        PivotButton {
                            objectName: "installUpdate"
                            theme: win.theme
                            primary: true
                            visible: updateBanner.st.canInstall && (updateBanner.st.stage === "available" || updateBanner.failedInstall)
                            text: updateBanner.failedInstall ? qsTr("Try Again") : qsTr("Install")
                            accessibleName: qsTr("Install Pivot %1").arg(updateBanner.st.latest)
                            onClicked: { host.installUpdate(); win.refreshUpdates() }
                        }
                        PivotButton {
                            objectName: "skipUpdate"
                            theme: win.theme
                            visible: updateBanner.st.stage === "available"
                            text: qsTr("Skip This Version")
                            onClicked: { host.skipUpdate(); win.refreshUpdates() }
                        }
                        PivotButton {
                            objectName: "updatePage"
                            theme: win.theme
                            visible: updateBanner.st.stage === "available" && !updateBanner.st.canInstall
                            text: qsTr("Open Release Page")
                            onClicked: Qt.openUrlExternally(updateBanner.st.page)
                        }
                    }
                }
            }
            // What Pivot does about updates: tell the person (the default),
            // install by itself (the .deb only; asks for the password once),
            // or never check.
            Row {
                id: updatesRow
                objectName: "updatesChoice"
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 6
                layoutDirection: Qt.application.layoutDirection
                Accessible.role: Accessible.Grouping
                Accessible.name: qsTr("Updates")
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: win.updates.asking ? qsTr("Updates (waiting for the password):") : qsTr("Updates:")
                    color: win.theme.muted
                    font.pixelSize: win.theme.smallPx
                    font.family: win.theme.family
                }
                Repeater {
                    model: [
                        { mode: "ask", label: qsTr("Tell me") },
                        { mode: "auto", label: qsTr("Install automatically") },
                        { mode: "off", label: qsTr("Don't check") }
                    ].filter(c => c.mode !== "auto" || win.updates.canInstall)
                    delegate: Rectangle {
                        id: chip
                        required property var modelData
                        readonly property bool checked: win.updates.mode === modelData.mode
                        function choose() { host.setUpdates(modelData.mode); win.refreshUpdates() }
                        width: chipText.implicitWidth + 20
                        height: Math.max(32, chipText.implicitHeight + 12)
                        radius: height / 2
                        color: checked ? win.theme.accent : (chipArea.containsMouse ? win.theme.surface : "transparent")
                        border.color: activeFocus ? win.theme.focus : (checked ? win.theme.accent : win.theme.outline)
                        border.width: activeFocus ? 2 : 1
                        activeFocusOnTab: true
                        enabled: !win.updates.asking
                        opacity: enabled ? 1 : 0.6
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.label
                        Accessible.checkable: true
                        Accessible.checked: checked
                        Accessible.onPressAction: choose()
                        Keys.onSpacePressed: choose()
                        Text {
                            id: chipText
                            anchors.centerIn: parent
                            text: chip.modelData.label
                            color: chip.checked ? win.theme.accentInk : win.theme.ink
                            font.pixelSize: win.theme.smallPx
                            font.family: win.theme.family
                        }
                        MouseArea {
                            id: chipArea
                            anchors.fill: parent
                            hoverEnabled: true
                            onClicked: chip.choose()
                        }
                    }
                }
            }
        }

        DropArea {
            id: drop
            anchors.fill: parent
            keys: ["text/uri-list"]
            onDropped: (event) => {
                if (!event.hasUrls)
                    return
                // Always a copy: with Shift held the source proposes a move,
                // and a source may remove the originals after one (PV2-T15).
                event.accept(Qt.CopyAction)
                const p = dropZone.mapToItem(win.contentItem, event.x, event.y)
                win.openWheel(win.urlsToUris(event.urls), p.x, p.y)
            }
        }
    }

    JobsView {
        id: jobs
        objectName: "jobs"
        theme: win.theme
        host: host
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
        height: Math.min(contentHeight, win.height * 0.45)
        onShow: (uri) => Qt.openUrlExternally(uri.substring(0, uri.lastIndexOf("/") + 1))
    }

    FileDialog {
        id: picker
        property bool forTools: false
        title: forTools ? qsTr("Choose Files for a Tool") : qsTr("Choose Files to Convert")
        fileMode: FileDialog.OpenFiles
        onAccepted: forTools
            ? win.openTools(win.urlsToUris(selectedFiles), win.width / 2, dropZone.height / 2 + 16)
            : win.openWheel(win.urlsToUris(selectedFiles), win.width / 2, dropZone.height / 2 + 16)
    }

    Wheel {
        id: wheel
        objectName: "wheel"
        theme: win.theme
        iconsShown: win.wheelMode === "tools"
        title: win.wheelMode === "tools" ? qsTr("File tools") : qsTr("Convert and edit")
        onChosen: (id) => {
            if (win.wheelMode === "tools")
                return win.openTool(id, win.toolsModel)
            const job = host.run(id, JSON.stringify(win.pending), win.wheelFolder)
            win.finishWheel(job)
            choose.forceActiveFocus()
        }
        onDropped: (id, uris) => {
            if (win.wheelMode === "tools")
                return win.openTool(id, JSON.parse(host.tools(JSON.stringify(uris), wheel.rtl)))
            const job = host.run(id, JSON.stringify(uris), win.wheelFolder)
            win.finishWheel(job)
            choose.forceActiveFocus()
        }
        onCancelled: {
            win.finishWheel(-1)
            choose.forceActiveFocus()
        }
    }

    // One tool's window (PV5): options, progress and results.
    ToolWindow {
        id: toolWindow
        objectName: "toolWindow"
        theme: win.theme
        host: host
        onShow: (uri) => Qt.openUrlExternally(uri.substring(0, uri.lastIndexOf("/") + 1))
        onClosed: choose.forceActiveFocus()
    }

    // Asked once per program that wants to run jobs without a window.
    Rectangle {
        id: allow
        objectName: "allowSheet"
        visible: win.allowToken >= 0
        anchors.fill: parent
        color: theme.scrim
        MouseArea { anchors.fill: parent }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 48, 420)
            height: allowColumn.implicitHeight + 40
            radius: theme.radius
            color: theme.surfaceRaised
            border.color: theme.outline
            Accessible.role: Accessible.Dialog
            Accessible.name: qsTr("Allow %1?").arg(win.allowApp)
            Column {
                id: allowColumn
                x: 20; y: 20
                width: parent.width - 40
                spacing: 12
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: qsTr("Allow “%1” to convert files without asking?").arg(win.allowApp)
                    color: theme.ink
                    font.pixelSize: theme.bodyPx * 1.15
                    font.weight: Font.DemiBold
                    font.family: theme.family
                }
                Text {
                    width: parent.width
                    wrapMode: Text.Wrap
                    text: qsTr("It will be able to make new files beside files it already has. Originals are never changed. You can take this back in Pivot's settings.")
                    color: theme.muted
                    font.pixelSize: theme.bodyPx
                    font.family: theme.family
                }
                Row {
                    spacing: 8
                    anchors.right: parent.right
                    PivotButton {
                        objectName: "deny"
                        theme: win.theme
                        text: qsTr("Don’t Allow")
                        onClicked: { host.allowAnswered(win.allowToken, false); win.allowToken = -1 }
                    }
                    PivotButton {
                        objectName: "allow"
                        theme: win.theme
                        primary: true
                        text: qsTr("Allow")
                        onClicked: { host.allowAnswered(win.allowToken, true); win.allowToken = -1 }
                    }
                }
            }
        }
    }

    // The floating wheel (PV2-T15): files from a file manager, or another
    // program's ShowWheel, get the wheel on its own under the pointer, with
    // no window around it. It is a transparent window over the work area:
    // the compositor says where the pointer is as it appears (Wayland gives
    // no other way to ask), and the wheel keeps inside it near the edges. A
    // click beside the wheel, Escape or another window closes it. "Open
    // files from other apps in this window" (settings `opens`) brings back
    // the window.
    Window {
        id: floatWin
        objectName: "floatingWheelWindow"
        title: "Pivot Wheel"
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
        color: "transparent"
        visible: false

        property var uris: []
        property var model: null
        property int token: -1
        property string folder: ""
        property bool placed: false
        property bool wasActive: false
        property var jobs: []   // started here; announced when they end

        // False when there is nothing to offer: the window says why instead.
        function summon(list, token_, folder_) {
            const m = JSON.parse(host.wheel(JSON.stringify(list), floatWheel.rtl))
            if (m.error || !m.petals || !m.petals.length)
                return false
            uris = list
            model = m
            token = token_
            folder = folder_
            placed = false
            wasActive = false
            showMaximized()
            raise()
            requestActivate()
            placeLate.restart()
            return true
        }
        function place(x, y, how) {
            if (placed || !visible)
                return
            placed = true
            placeLate.stop()
            floatWheel.open(model, x, y)
            floatWheel.forceActiveFocus()
            console.info("pivot: floating wheel at " + Math.round(x) + "," + Math.round(y)
                         + " (" + how + ") in " + width + "x" + height)
        }
        function finish(job) {
            if (job >= 0)
                jobs = jobs.concat([job])
            if (token >= 0) {
                host.wheelClosed(token, job)
                token = -1
            }
            hide()
        }
        onActiveChanged: {
            if (active)
                wasActive = true
            else if (wasActive && visible && floatWheel.visible)
                floatWheel.cancel()
        }

        // Where the compositor tells nothing (no pointer over the screen, a
        // touch screen), the middle of the work area.
        Timer {
            id: placeLate
            interval: 700
            onTriggered: floatWin.place(floatWin.width / 2, floatWin.height / 2, "middle")
        }
        HoverHandler {
            id: pointer
            onHoveredChanged: if (pointer.hovered)
                floatWin.place(pointer.point.position.x, pointer.point.position.y, "pointer")
            onPointChanged: if (pointer.hovered)
                floatWin.place(pointer.point.position.x, pointer.point.position.y, "pointer")
        }
        Wheel {
            id: floatWheel
            objectName: "floatingWheel"
            anchors.fill: parent
            theme: win.theme
            onChosen: (id) => floatWin.finish(host.run(id, JSON.stringify(floatWin.uris), floatWin.folder))
            onDropped: (id, uris) => floatWin.finish(host.run(id, JSON.stringify(uris), floatWin.folder))
            onCancelled: floatWin.finish(-1)
        }
    }

    // The drop wheel (P4): a small window of its own that the GNOME Shell
    // extension places under the pointer during a drag from any app. The
    // drop lands here, so Pivot gets the files; the wheel's petals appear as
    // soon as the drag enters and Pivot knows what the files are.
    Window {
        id: dropWin
        objectName: "dropWheelWindow"
        title: "Pivot Drop Wheel"
        flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
        color: "transparent"
        width: Math.round(2 * dropWheel.outerRadius + 24)
        height: width
        visible: false

        property var uris: []
        property bool handled: false

        function summon(px, py) {
            handled = false
            uris = []
            // On X11 the window may place itself: under the pointer. On
            // Wayland it cannot, and the GNOME Shell extension moves it.
            if (Qt.platform.pluginName === "xcb") {
                x = Math.round(px - width / 2)
                y = Math.round(py - height / 2)
            }
            show()
            raise()
            console.info("pivot: drop wheel asked for at " + px + "," + py)
        }
        function dismiss() {
            // A drop on a petal already started the job; otherwise the drag
            // ended elsewhere.
            if (dropWheel.visible) dropWheel.close()
            hide()
        }

        DropArea {
            anchors.fill: parent
            keys: ["text/uri-list"]
            onEntered: (drag) => {
                if (dropWheel.visible || !drag.hasUrls) return
                const list = []
                for (let i = 0; i < drag.urls.length; i++) list.push(String(drag.urls[i]))
                dropWin.uris = list
                const model = JSON.parse(host.wheel(JSON.stringify(list), dropWheel.rtl))
                if (!model.error && model.petals && model.petals.length)
                    dropWheel.open(model, dropWin.width / 2, dropWin.height / 2)
            }
        }
        Wheel {
            id: dropWheel
            objectName: "dropWheel"
            anchors.fill: parent
            theme: win.theme
            onDropped: (id, uris) => { dropWin.handled = true; host.run(id, JSON.stringify(uris), ""); dropWin.hide() }
            onChosen: (id) => { dropWin.handled = true; host.run(id, JSON.stringify(dropWin.uris), ""); dropWin.hide() }
            onCancelled: dropWin.hide()
        }
    }
}
