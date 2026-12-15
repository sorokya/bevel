# Headless Linux desktops for end-to-end tests of real windows (docs/testing.md).
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates curl build-essential pkg-config git \
        # What winit and wgpu load at runtime; lavapipe is Mesa's software Vulkan.
        libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libwayland-cursor0 libwayland-egl1 \
        libx11-6 libx11-xcb1 libxcursor1 libxi6 libxrandr2 libxcb1 \
        libvulkan1 mesa-vulkan-drivers libegl1 libgl1-mesa-dri \
        # X11: virtual display, window manager, input and screenshots.
        xvfb openbox xdotool x11-utils x11-xserver-utils imagemagick \
        # Wayland: headless compositor, virtual pointer and keyboard, screenshots.
        sway wlrctl wtype grim jq \
    && rm -rf /var/lib/apt/lists/*

ENV RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | CARGO_HOME=/usr/local/cargo sh -s -- -y --profile minimal --default-toolchain stable \
    && chmod -R a+rX /usr/local/rustup /usr/local/cargo

# Writable by whichever user runs the container (named volumes start from these).
RUN mkdir -p /cache/cargo /cache/target && chmod 777 /cache/cargo /cache/target
ENV CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target
WORKDIR /src
