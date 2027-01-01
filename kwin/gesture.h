// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// PV4-T05: the drag gesture, the same rules as pivot-drag's gesture.rs and
// the GNOME Shell extension: during a drag, Shift held as it starts, or a
// tap (pressed and released within TapMs), opens the wheel, once.

#pragma once

#include <cstdint>
#include <optional>

namespace PivotDrag
{

class Gesture
{
public:
    static constexpr std::int64_t TapMs = 450;

    // A drag starts; true when the wheel should open now.
    bool begin(bool shift)
    {
        m_shiftWas = shift;
        m_pressedAt.reset();
        m_open = shift;
        return shift;
    }

    // Shift changed, nowMs from any fixed start; true when the wheel should open now.
    bool sample(std::int64_t nowMs, bool shift)
    {
        bool show = false;
        if (m_open) {
            // Open already: nothing more to watch until the drag ends.
        } else if (shift && !m_shiftWas) {
            m_pressedAt = nowMs;
        } else if (!shift && m_shiftWas) {
            if (m_pressedAt && nowMs - *m_pressedAt < TapMs) {
                m_open = true;
                show = true;
            }
            m_pressedAt.reset();
        }
        m_shiftWas = shift;
        return show;
    }

    bool isOpen() const
    {
        return m_open;
    }

private:
    bool m_shiftWas = false;
    std::optional<std::int64_t> m_pressedAt;
    bool m_open = false;
};

} // namespace PivotDrag
