# Builds the Bible Speed Reader Live image (tools/build-release.sh live-usb) with Debian's own
# live-build, in Debian 13. Needs a privileged container (debootstrap, mounts in the chroot).
FROM debian:trixie
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      live-build debootstrap squashfs-tools xorriso mtools dosfstools cpio ca-certificates \
      grub-efi-amd64-bin grub-pc-bin syslinux syslinux-common isolinux shim-signed grub-efi-amd64-signed \
    && rm -rf /var/lib/apt/lists/*
