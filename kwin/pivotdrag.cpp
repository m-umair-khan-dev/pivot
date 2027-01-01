// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

#include "pivotdrag.h"

#include <input.h>
#include <wayland/seat.h>
#include <wayland_server.h>
#include <window.h>
#include <workspace.h>

#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QFile>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLoggingCategory>
#include <QStandardPaths>

Q_LOGGING_CATEGORY(PIVOT_KWIN, "pivot.kwin", QtInfoMsg)

namespace
{
const QString BusName = QStringLiteral("io.github.m_umair_khan_dev.pivot");
const QString ObjectPath = QStringLiteral("/io/github/m_umair_khan_dev/pivot");
const QString Shell1 = QStringLiteral("io.github.m_umair_khan_dev.pivot.Shell1");
// Pivot's drop wheel window (pivot-app, Main.qml).
const QString WheelAppId = QStringLiteral("io.github.m_umair_khan_dev.pivot");
const QString WheelTitle = QStringLiteral("Pivot Drop Wheel");
// The wheel closes this long after a drag ends anywhere but on it.
constexpr int HideMs = 300;
}

PivotDragPlugin::PivotDragPlugin()
{
    m_clock.start();
    m_hide.setSingleShot(true);
    m_hide.setInterval(HideMs);
    connect(&m_hide, &QTimer::timeout, this, [] {
        call(QStringLiteral("HideDropTarget"), {});
    });

    auto server = KWin::waylandServer();
    if (!server || !server->seat()) {
        qCInfo(PIVOT_KWIN) << "pivot: not a Wayland session; pivot-drag covers X11";
        return;
    }
    auto seat = server->seat();
    connect(seat, &KWin::SeatInterface::dragStarted, this, &PivotDragPlugin::dragStarted);
    connect(seat, &KWin::SeatInterface::dragEnded, this, &PivotDragPlugin::dragEnded);
    connect(KWin::input(), &KWin::InputRedirection::keyboardModifiersChanged, this,
            [this](Qt::KeyboardModifiers now, Qt::KeyboardModifiers) {
                modifiersChanged(now);
            });
    connect(KWin::input(), &KWin::InputRedirection::globalPointerChanged, this, [this](const QPointF &pos) {
        if (m_dragging)
            m_point = pos;
    });
    connect(KWin::workspace(), &KWin::Workspace::windowAdded, this, &PivotDragPlugin::windowAdded);
    qCInfo(PIVOT_KWIN) << "pivot: watching for drags";
}

void PivotDragPlugin::dragStarted()
{
    auto seat = KWin::waylandServer()->seat();
    if (!seat->isDragPointer())
        return;
    if (!gestureOn()) {
        qCInfo(PIVOT_KWIN) << "pivot: a drag, but the gesture is off in Pivot's settings";
        return;
    }
    m_hide.stop();
    m_dragging = true;
    m_shown = false;
    m_point = KWin::input()->globalPointer();
    if (m_gesture.begin(KWin::input()->keyboardModifiers() & Qt::ShiftModifier))
        show();
}

void PivotDragPlugin::modifiersChanged(Qt::KeyboardModifiers now)
{
    if (m_dragging && m_gesture.sample(m_clock.elapsed(), now & Qt::ShiftModifier))
        show();
}

void PivotDragPlugin::dragEnded()
{
    if (!m_dragging)
        return;
    m_dragging = false;
    qCInfo(PIVOT_KWIN) << "pivot: the drag ended";
    if (m_shown)
        m_hide.start();
}

void PivotDragPlugin::show()
{
    m_shown = true;
    const int x = qRound(m_point.x());
    const int y = qRound(m_point.y());
    qCInfo(PIVOT_KWIN).nospace() << "pivot: the wheel at " << x << "," << y;
    // The window may exist already (hidden after the last drag).
    const auto windows = KWin::workspace()->windows();
    for (KWin::Window *window : windows) {
        if (isWheel(window))
            place(window);
    }
    call(QStringLiteral("ShowDropTarget"), {x, y});
}

void PivotDragPlugin::windowAdded(KWin::Window *window)
{
    if (!m_shown)
        return;
    if (isWheel(window)) {
        place(window);
        return;
    }
    // The title can arrive after the window.
    connect(window, &KWin::Window::captionChanged, this, [this, window] {
        if (m_shown && isWheel(window))
            place(window);
    }, Qt::SingleShotConnection);
}

bool PivotDragPlugin::isWheel(KWin::Window *window) const
{
    return window && window->caption() == WheelTitle
        && (window->desktopFileName() == WheelAppId || window->resourceClass() == WheelAppId
            || window->resourceClass() == QLatin1String("pivot-app"));
}

void PivotDragPlugin::place(KWin::Window *window)
{
    const auto frame = window->frameGeometry();
    window->move(QPointF(m_point.x() - frame.width() / 2, m_point.y() - frame.height() / 2));
    window->setKeepAbove(true);
}

bool PivotDragPlugin::gestureOn()
{
    const QString path = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation)
        + QStringLiteral("/pivot/settings.json");
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly))
        return true;
    const auto settings = QJsonDocument::fromJson(file.readAll()).object();
    return settings.value(QStringLiteral("drag_gesture")).toBool(true);
}

void PivotDragPlugin::call(const QString &method, const QVariantList &args)
{
    auto message = QDBusMessage::createMethodCall(BusName, ObjectPath, Shell1, method);
    message.setArguments(args);
    // Without Pivot the call fails quietly and nothing appears.
    QDBusConnection::sessionBus().asyncCall(message);
}
