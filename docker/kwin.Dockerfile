# SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
# SPDX-License-Identifier: GPL-3.0-or-later

# PV4-T05: builds Pivot's KWin plugin (kwin/) against the KWin of one Ubuntu
# release. A KWin plugin loads only in the KWin version it was built for.
ARG UBUNTU_IMAGE=ubuntu:26.10
FROM ${UBUNTU_IMAGE}

SHELL ["/bin/bash", "-o", "pipefail", "-c"]
ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8

RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    rm -f /etc/apt/apt.conf.d/docker-clean && \
    apt-get update && \
    apt-get install -y --no-install-recommends \
      ca-certificates build-essential cmake ninja-build extra-cmake-modules dpkg-dev \
      kwin-dev qt6-base-dev libkf6coreaddons-dev

# What KWin's CMake package looks for but kwin-dev does not bring.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends pkgconf libdrm-dev

# A headless KWin, so packaging/build-kwin-deb can check that KWin loads the
# plugin it just built.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends kwin-wayland dbus

# A user with the host's id (make passes HOST_UID and HOST_GID), so files
# written to the checkout stay the host user's and the headless KWin's D-Bus
# has an account to run as.
ARG HOST_UID=1000
ARG HOST_GID=1000
RUN (userdel -r ubuntu 2>/dev/null || true) && \
    (groupdel ubuntu 2>/dev/null || true) && \
    (getent group "${HOST_GID}" >/dev/null || groupadd -g "${HOST_GID}" dev) && \
    useradd -l -m -u "${HOST_UID}" -g "${HOST_GID}" -s /bin/bash dev
USER dev
WORKDIR /workspace
