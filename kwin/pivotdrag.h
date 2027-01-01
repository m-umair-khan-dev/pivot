// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#pragma once

#include "gesture.h"

#include <plugin.h>

#include <QElapsedTimer>
#include <QPointF>
#include <QTimer>

namespace KWin
{
class Window;
}

// PV4-T05: Pivot's drag wheel on KDE Plasma (Wayland). KWin tracks drags only
// in its own code, so this runs inside KWin as a plugin. During a drag, a
// Shift tap (or Shift held as it starts) asks Pivot for its drop wheel over
// D-Bus, as the GNOME Shell extension and pivot-drag do, and moves the
// wheel's window under the pointer.
class PivotDragPlugin : public KWin::Plugin
{
    Q_OBJECT

public:
    PivotDragPlugin();

private:
    void dragStarted();
    void dragEnded();
    void modifiersChanged(Qt::KeyboardModifiers now);
    void windowAdded(KWin::Window *window);
    void show();
    void place(KWin::Window *window);
    bool isWheel(KWin::Window *window) const;
    static bool gestureOn();
    static void call(const QString &method, const QVariantList &args);

    PivotDrag::Gesture m_gesture;
    QElapsedTimer m_clock;
    bool m_dragging = false;
    bool m_shown = false;
    QPointF m_point;
    QTimer m_hide;
};
