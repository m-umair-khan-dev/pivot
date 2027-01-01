# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# PV4-T05: Pivot's drag wheel as a KWin plugin, for KDE Plasma 6 on Wayland.
# KWin plugins use KWin's own headers, which change with each Plasma
# release, so this is built against the distribution's KWin (kwin-dev on
# Ubuntu, kwin on Arch) and must be rebuilt when KWin is updated. KWin
# refuses to load a plugin built for another version.
cmake_minimum_required(VERSION 3.22)
project(pivot-kwin LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(ECM REQUIRED NO_MODULE)
list(APPEND CMAKE_MODULE_PATH ${ECM_MODULE_PATH})
set(QT_MAJOR_VERSION 6)
include(KDEInstallDirs6)
include(KDECMakeSettings)

# KWin's target links these but its package does not look for Widgets and DBus.
find_package(Qt6 REQUIRED COMPONENTS Core Gui DBus Widgets Quick)
find_package(KF6CoreAddons REQUIRED)
find_package(KWin REQUIRED COMPONENTS kwin)

# KWin's CMake package clears this; the plugin macro needs it.
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/lib)
kcoreaddons_add_plugin(pivotdrag INSTALL_NAMESPACE "kwin/plugins")
target_sources(pivotdrag PRIVATE main.cpp pivotdrag.cpp)
target_link_libraries(pivotdrag PRIVATE KWin::kwin Qt6::Core Qt6::Gui Qt6::DBus)

include(CTest)
if(BUILD_TESTING)
    add_executable(gesture_test tests/gesture_test.cpp)
    add_test(NAME gesture COMMAND gesture_test)
endif()
