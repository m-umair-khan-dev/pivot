// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

// PV4-T05: the KWin plugin's gesture follows the same rules as pivot-drag's.

#include "../gesture.h"

#include <cstdio>
#include <cstdlib>

static int failures = 0;
#define CHECK(cond)                                                                                                    \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            std::fprintf(stderr, "%s:%d: %s\n", __FILE__, __LINE__, #cond);                                            \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

int main()
{
    using PivotDrag::Gesture;
    {
        // A tap during the drag opens the wheel once.
        Gesture g;
        CHECK(!g.begin(false));
        CHECK(!g.sample(100, true));
        CHECK(g.sample(300, false));
        CHECK(g.isOpen());
        CHECK(!g.sample(400, true));
        CHECK(!g.sample(500, false));
    }
    {
        // Shift held as the drag starts opens it at once, and only once.
        Gesture g;
        CHECK(g.begin(true));
        CHECK(!g.sample(100, false));
        CHECK(!g.sample(200, true));
        CHECK(!g.sample(300, false));
    }
    {
        // A long press is not a tap.
        Gesture g;
        CHECK(!g.begin(false));
        CHECK(!g.sample(100, true));
        CHECK(!g.sample(100 + Gesture::TapMs, false));
        CHECK(!g.isOpen());
    }
    {
        // A new drag starts afresh.
        Gesture g;
        g.begin(true);
        CHECK(!g.begin(false));
        CHECK(!g.isOpen());
    }
    if (failures == 0)
        std::puts("gesture: all passed");
    return failures == 0 ? EXIT_SUCCESS : EXIT_FAILURE;
}
