# Build environment for the Tails version: Debian 13 "trixie", which Tails 7 is based on, so the
# app only needs system libraries as old as Tails has (glibc 2.41). Used by
# tools/build-release.sh tails. Nothing from this image ends up in the app except what the
# AppImage bundles (WebKitGTK and friends, from Debian's own packages).
FROM debian:trixie
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential ca-certificates curl file pkg-config patchelf xz-utils squashfs-tools python3 \
      libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev libsqlite3-dev libasound2-dev \
      nodejs npm \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable \
    && chmod -R a+rwX /opt/rustup /opt/cargo
# linuxdeploy (inside the AppImage step) can't use FUSE in a container.
ENV APPIMAGE_EXTRACT_AND_RUN=1
