#!/usr/bin/env bash
# Build a minimal Alpine aarch64 root filesystem image for the tablet's userdata partition.
#   scripts/build_rootfs.sh [size-in-MiB]   ->  build/rootfs/rootfs.ext4
# There is one image: Rust runtime (cyore-core/cyore-shell), no python3/tk, padui as the rescue
# screen.  The overlay is config/rootfs/ (the old Python image and its config/rootfs-nopython/
# overlay were merged on 2026-11-26; see docs/rust/reports/M7.1.md for the history).
# No arm64 emulation needed: apk installs foreign-arch packages into a directory with --no-scripts
# (busybox applet links are created on the device by /sbin/cyore-init).  Heavy packages (X11,
# Firefox, ...) are installed later on the device itself, once Wi-Fi works.
# Reproducibility (card M9.3): the Alpine release is pinned in ONE place (ALPINE_REL below; it names both
# the container image tag and the apk repository path).  Next to the image the build writes
#   packages.txt      `apk info -v | sort` of the installed packages (name-version)
#   files.txt         every path in the tree
#   config-hashes.txt sha256 + mode + path of every file the repo owns (config/rootfs, tools/
#                     binaries, Rust binaries), as installed in the image
#   release.txt       release, container image digest, apk-tools version
#   image.sha256      sha256 of rootfs.ext4 (informational: see docs/rust/reports/M9.1-M9.3.md)
# Two clean builds with the same inputs give identical packages.txt and config-hashes.txt.  The
# package versions themselves still move when Alpine publishes a point update inside the release.
# tools/propshim (libwpdprops.so) is NOT an input of this image: it only serves the legacy SD-card
# Wi-Fi flow, so it is not built here (see the report).
# Everything runs inside an x86_64 Alpine container (files are root-owned there); the final image
# is chowned back to the calling user.
set -euo pipefail
cd "$(dirname "$0")/.."
ALPINE_REL=3.24   # the only place that names the Alpine release (image tag + repository path)
SIZE_MIB=${1:-auto}
OUT=${CYORE_ROOTFS_OUT:-build/rootfs}
BASE_PKGS="alpine-baselayout alpine-keys apk-tools busybox busybox-extras musl-utils libc-utils dropbear dropbear-ssh \
      wpa_supplicant iw wireless-regdb e2fsprogs e2fsprogs-extra util-linux-misc ca-certificates-bundle tzdata \
      iproute2 procps curl nano htop kbd fuse-exfat ntfs-3g alsa-utils hostapd iptables \
      bluez bluez-deprecated dbus pulseaudio pulseaudio-utils \
      iptables-legacy wireguard-go wireguard-tools-wg openvpn tor \
      usb-modeswitch tcpdump qemu-img qemu-system-x86_64 qemu-system-aarch64 qemu-x86_64"
# usb-modeswitch, not usb-modeswitch-udev: we run it manually (scripts/cyore-usbmode), no udev
# rule; usb-modeswitch-udev pulls in tcl, which the image must not have (no Python/Tcl/Tk).
GUI_PKGS="xvfb libxtst xset xsetroot xrandr xinput setxkbmap xrdb xclip xkbcomp \
      xkeyboard-config fontconfig font-misc-misc font-cursor-misc \
      openbox matchbox-keyboard st xterm fish mesa-dri-gallium font-dejavu font-noto-emoji font-noto font-noto-bengali font-noto-devanagari font-noto-arabic font-noto-naskh-arabic font-noto-nastaliq-urdu font-noto-tamil font-noto-telugu font-noto-gujarati font-noto-gurmukhi font-noto-kannada font-noto-malayalam font-noto-oriya font-noto-sinhala font-noto-thai font-noto-hebrew font-noto-khmer font-noto-myanmar font-noto-lao font-noto-georgian font-noto-armenian font-noto-ethiopic font-noto-cjk font-noto-symbols font-noto-math \
      alsa-utils alsa-lib firefox-esr pcmanfm gpicview adwaita-icon-theme lite-xl tmux clamav-scanner freshclam"
# fish (owner request 2026-11-12, change terminal-autocomplete-shell): autosuggestions + tab
# completion out of the box, no plugin wiring needed (unlike zsh+zsh-autosuggestions); only the
# "terminal" app's st runs it (-e fish in apps.json). The "kali" app keeps its chroot's own shell untouched (separate Debian
# rootfs, not built by this script).
# No python3/tkinter/tk/py3-xlib/xdotool: they only served the old .py runtime (the Rust core injects
# keys itself over XTEST).  matchbox-keyboard and alsa-utils (amixer) stay because cyore-core spawns
# them; xset/xsetroot (session); st, firefox-esr (apps.json); the rest is X tooling.
# lite-xl (owner request 2026-11-12, "an ide ... geany or lite xl"): a prebuilt Alpine community
# aarch64 package (2.1.8-r3, apk-verified, docs/plans/46-ide.md), chosen over geany for CPU/RAM footprint
# (SDL2 + Lua, no GTK/dbus/at-spi2 stack): it adds only itself + lua5.4-libs on top of this package
# set (freetype/pcre2/zlib/libpng/brotli-libs/musl are already pulled in by fontconfig/firefox-esr).
# tmux (owner report 2026-11-13, "normal terminal need scrollable feature"): st itself has no
# scrollback at all (suckless philosophy); the "terminal" app's st now runs tmux instead of fish
# directly (tmux's default-shell is fish, config/rootfs/etc/tmux.conf), giving real scrollback
# and, with mouse mode on, touch-drag-to-scroll once apps.json also switches that app to
# "touch": "scroll".
# clamav-scanner + freshclam (owner request 2026-11-13, "a virus scanner tha if i need that then
# i will abal to use that"): only the scan engine and the signature-database updater, not
# clamav-daemon/clamdscan - there is no resident/background scanner, nothing runs at boot or on a
# timer. cyore-scan (apps.json "scanner") wraps both; signatures download on first real use
# (cyore-scan update), not at image-build time (no network in the build container, and the
# owner's own "if i need that" framing - don't ship ~300 MB of signatures nobody asked to fetch
# yet). config/rootfs/etc/clamav/freshclam.conf overrides DatabaseOwner to root: this whole build
# uses --no-scripts, so the apk post-install step that would normally create a "clamav" system
# user never runs, and freshclam refuses to start as a user that doesn't exist.
PKGS="$BASE_PKGS"; [ "${CYORE_GUI:-1}" = "1" ] && PKGS="$BASE_PKGS $GUI_PKGS"
[ -z "${CYORE_PRINT_PKGS:-}" ] || { echo "$PKGS"; exit 0; }   # dry run for tests/shell/run.sh
mkdir -p "$OUT" build/bt build/zt9101 data/camera data/zt9101/fw   # build/bt/hci_vhci.ko comes from
  # scripts/build_bt_module.sh (optional); build/zt9101/zt9101_ztopmac_usb.ko comes from
  # scripts/build_zt9101_module.sh (optional); data/zt9101/fw/*.bin is this chip's firmware,
  # committed (same as dobbsbp/ztop-wifi-driver's own public driver/fw/, not secret)
# host-built static tools that go into the image (gitignored binaries): build them if missing or
# if any source file is newer than the binary (a source edit must not silently ship a stale one)
for t in dmlinear padui fbmirror; do
  bin="tools/$t/$t"
  if [ ! -x "$bin" ] || [ -n "$(find "tools/$t" -name '*.[ch]' -newer "$bin" -print -quit)" ]; then
    echo "building tools/$t"; bash "tools/$t/build.sh" >&2
  fi
done
# camacdk (bionic helper for cyore-camera) is optional: the image still builds without it
[ -x data/camera/camacdk ] || bash tools/camacdk/build.sh >&2 || echo "camacdk not built: cyore-camera will report the helper as missing" >&2
ALPINE_DIGEST=$(docker image inspect --format '{{index .RepoDigests 0}}' "alpine:$ALPINE_REL" 2>/dev/null || true)
[ -n "$ALPINE_DIGEST" ] || { docker pull -q "alpine:$ALPINE_REL" >/dev/null; ALPINE_DIGEST=$(docker image inspect --format '{{index .RepoDigests 0}}' "alpine:$ALPINE_REL" 2>/dev/null || echo unknown); }
AUTH=""; [ -f "$HOME/.ssh/id_ed25519.pub" ] && AUTH="$(cat "$HOME/.ssh/id_ed25519.pub")"
docker run --rm --platform linux/amd64 -v "$PWD/$OUT":/out -v "$PWD/config/rootfs":/cfg:ro -v "$PWD/tools":/tools:ro -v "$PWD/scripts":/scripts:ro -v "$PWD/build/rust/aarch64":/rust:ro -v "$PWD/build/bt":/bt:ro -v "$PWD/build/zt9101":/zt9101:ro -v "$PWD/data/camera":/camera:ro -v "$PWD/data/zt9101/fw":/zt9101fw:ro \
  -e ALPINE_REL="$ALPINE_REL" -e ALPINE_DIGEST="$ALPINE_DIGEST" -e SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1700000000}" -e SIZE_MIB="$SIZE_MIB" -e PKGS="$PKGS" -e CYORE_GUI="${CYORE_GUI:-1}" -e AUTH="$AUTH" -e UID_="$(id -u)" -e GID_="$(id -g)" \
  "alpine:$ALPINE_REL" sh -euc '
  REL=$(cut -d. -f1,2 /etc/alpine-release)
  [ "$REL" = "$ALPINE_REL" ] || { echo "container is Alpine $REL, expected pinned $ALPINE_REL"; exit 1; }
  R=https://dl-cdn.alpinelinux.org/alpine/v$REL
  rm -rf /out/root /out/rootfs.ext4; mkdir -p /out/root
  for try in 1 2 3 4 5 6; do
    apk add --root /out/root --arch aarch64 --initdb --no-scripts --keys-dir /usr/share/apk/keys/aarch64 \
        -X $R/main -X $R/community $PKGS && break
    echo "apk failed (attempt $try), retrying in 15 s"; sleep 15
    [ $try = 6 ] && exit 1
  done
  printf "%s\n%s\n" "$R/main" "$R/community" > /out/root/etc/apk/repositories
  { echo "alpine v$REL aarch64"; echo "image $ALPINE_DIGEST"; echo "apk-tools $(apk --version | cut -d" " -f2 | tr -d ,)"; } > /out/release.txt
  mkdir -p /out/root/sbin /out/root/root/.ssh /out/root/run /out/root/proc /out/root/sys /out/root/dev /out/root/tmp
  echo cyore > /out/root/etc/hostname
  printf "nameserver 1.1.1.1\nnameserver 8.8.8.8\n" > /out/root/etc/resolv.conf
  cp -a /cfg/. /out/root/
  find /out/root -name __pycache__ -type d -prune -exec rm -rf {} + 2>/dev/null || true   # never ship stray bytecode
  install -m 755 /tools/dmlinear/dmlinear /out/root/usr/local/bin/dmlinear
  install -m 755 /tools/padui/padui /out/root/usr/local/bin/padui
  install -m 755 /tools/fbmirror/fbmirror /out/root/usr/local/bin/fbmirror
  # Rust binaries (the whole runtime; without them the session shows the padui rescue screen).
  if [ -f /rust/cyore-core ]; then
    REL=/out/root/usr/local/lib/cyore/image
    mkdir -p $REL && install -m 755 /rust/cyore-core /rust/cyore-shell /rust/cyore-ctl $REL/
    ln -sfn image /out/root/usr/local/lib/cyore/current
    ln -sfn ../lib/cyore/current/cyore-core /out/root/usr/local/bin/cyore-core
    ln -sfn ../lib/cyore/current/cyore-shell /out/root/usr/local/bin/cyore-shell
    ln -sfn ../lib/cyore/current/cyore-ctl /out/root/usr/local/bin/cyore-ctl-rs
    if [ -f /rust/cyore-btbridge ]; then
      install -m 755 /rust/cyore-btbridge $REL/
      ln -sfn ../lib/cyore/current/cyore-btbridge /out/root/usr/local/bin/cyore-btbridge
    fi
    if [ -f /rust/cyore-gnss ]; then
      install -m 755 /rust/cyore-gnss $REL/
      ln -sfn ../lib/cyore/current/cyore-gnss /out/root/usr/local/bin/cyore-gnss
    fi
  fi
  # camera: the ACDK helper, run through the Android linker by cyore-camera
  [ -f /camera/camacdk ] && install -m 755 /camera/camacdk /out/root/usr/local/bin/camacdk
  # Bluetooth: our hci_vhci.ko for the running 4.19.127 kernel (scripts/build_bt_module.sh), and the
  # D-Bus system user (apk runs with --no-scripts, so the dbus package did not create it)
  if [ -f /bt/hci_vhci.ko ]; then mkdir -p /out/root/usr/local/lib/modules && install -m 644 /bt/hci_vhci.ko /out/root/usr/local/lib/modules/; fi
  # ZT9101 USB Wi-Fi dongle (scripts/build_zt9101_module.sh, optional): .ko + its firmware go where
  # scripts/cyore-usbmode and the device-side wifi.cfg (config/rootfs/root/zt9101/wifi.cfg, which
  # the existing `cp -a /cfg/. /out/root/` step above already copies) expect them. The
  # usb-modeswitch config (config/rootfs/etc/usb_modeswitch.d/2310:1a2b) is likewise already
  # covered by that copy.
  install -m 755 /scripts/cyore-usbmode /out/root/usr/local/sbin/cyore-usbmode
  if [ -f /zt9101/zt9101_ztopmac_usb.ko ]; then
    install -m 644 /zt9101/zt9101_ztopmac_usb.ko /out/root/root/zt9101_ztopmac_usb.ko
    mkdir -p /out/root/root/zt9101/fw
    for f in /zt9101fw/*.bin; do [ -f "$f" ] && install -m 644 "$f" /out/root/root/zt9101/fw/; done
  fi
  grep -q "^messagebus:" /out/root/etc/group || echo "messagebus:x:101:messagebus" >> /out/root/etc/group
  grep -q "^messagebus:" /out/root/etc/passwd || echo "messagebus:x:100:101:messagebus:/run/dbus:/sbin/nologin" >> /out/root/etc/passwd
  grep -q "^messagebus:" /out/root/etc/shadow 2>/dev/null || echo "messagebus:!::0:::::" >> /out/root/etc/shadow
  # Sound server (cyore-sound): pulseaudio --system drops to the pulse user, which apk (--no-scripts) did
  # not create; it needs the audio group for /dev/snd.  NOT pulseaudio-alsa / alsa-plugins-pulse: they
  # would redirect ALSA `default` into pulse while the pulse sink opens ALSA (a loop).
  grep -q "^pulse:" /out/root/etc/group || echo "pulse:x:102:" >> /out/root/etc/group
  grep -q "^pulse-access:" /out/root/etc/group || echo "pulse-access:x:103:" >> /out/root/etc/group
  grep -q "^pulse:" /out/root/etc/passwd || echo "pulse:x:102:102:PulseAudio:/var/lib/pulse:/sbin/nologin" >> /out/root/etc/passwd
  grep -q "^pulse:" /out/root/etc/shadow 2>/dev/null || echo "pulse:!::0:::::" >> /out/root/etc/shadow
  # tor (change tor-browser-and-onion-vpn): torrc has `User tor` and the onion VPN exempts
  # `--uid-owner tor` from its REDIRECT; apk (--no-scripts) did not create the user
  grep -q "^tor:" /out/root/etc/group || echo "tor:x:104:" >> /out/root/etc/group
  grep -q "^tor:" /out/root/etc/passwd || echo "tor:x:104:104:tor:/var/lib/tor:/sbin/nologin" >> /out/root/etc/passwd
  grep -q "^tor:" /out/root/etc/shadow 2>/dev/null || echo "tor:!::0:::::" >> /out/root/etc/shadow
  # app users (change app-nonroot-execution): the browsers run unprivileged; homes 0700, no login, no password.
  # uids 61000+: Android's fixed ids (1000-9999) are taken by the vendor daemons (gsm0710muxd = 1001 radio)
  for u in browser:61000 torbrowser:61001; do n=${u%:*}; i=${u#*:}
    grep -q "^$n:" /out/root/etc/group || echo "$n:x:$i:" >> /out/root/etc/group
    grep -q "^$n:" /out/root/etc/passwd || echo "$n:x:$i:$i:$n:/home/$n:/sbin/nologin" >> /out/root/etc/passwd
    grep -q "^$n:" /out/root/etc/shadow 2>/dev/null || echo "$n:!::0:::::" >> /out/root/etc/shadow
    mkdir -p /out/root/home/$n && chown $i:$i /out/root/home/$n && chmod 700 /out/root/home/$n
  done
  awk -F: -v OFS=: "\$1==\"audio\" && \$4 !~ /(^|,)pulse(,|\$)/ { \$4 = (\$4 == \"\" ? \"pulse\" : \$4 \",pulse\") } { print }" /out/root/etc/group > /out/group.new && cat /out/group.new > /out/root/etc/group && rm -f /out/group.new
  chmod 755 /out/root/sbin/cyore-init /out/root/usr/local/sbin/* /out/root/usr/local/bin/*
  # no Python anywhere: no .py of ours, no interpreter, no python/tk package
  ! find /out/root/usr/local /out/root/sbin /out/root/etc/cyore -name "*.py" | grep -q . || { echo "image: .py file in the runtime"; exit 1; }
  ! ls /out/root/usr/bin/python* /out/root/usr/bin/wish* > /dev/null 2>&1 || { echo "image: python/tk binary present"; exit 1; }
  ! apk info --root /out/root 2>/dev/null | grep -E "^(python3|py3-|tk|tcl)" || { echo "image: python/tk package installed"; exit 1; }
  apk info --root /out/root -v 2>/dev/null | LC_ALL=C sort > /out/packages.txt || true
  [ -s /out/packages.txt ] || { echo "empty package manifest"; exit 1; }
  (cd /out/root && find . | LC_ALL=C sort) > /out/files.txt
  # sha256 + mode + path of everything the repo owns, as it ended up in the image (before the per-host ssh key)
  { (cd /cfg && find . -type f)
    echo ./usr/local/bin/dmlinear; echo ./usr/local/bin/padui; echo ./usr/local/bin/fbmirror
    [ -f /rust/cyore-core ] && for b in cyore-core cyore-shell cyore-ctl cyore-btbridge cyore-gnss; do echo ./usr/local/lib/cyore/image/$b; done
    echo ./usr/local/lib/modules/hci_vhci.ko; echo ./usr/local/bin/camacdk
    echo ./usr/local/sbin/cyore-usbmode; echo ./root/zt9101_ztopmac_usb.ko
    for f in /zt9101fw/*.bin; do [ -f "$f" ] && echo "./root/zt9101/fw/$(basename "$f")"; done
    true; } | LC_ALL=C sort -u | while read -r f; do
      [ -f "/out/root/$f" ] || continue
      echo "$(sha256sum "/out/root/$f" | cut -d" " -f1) $(stat -c %a "/out/root/$f") $f"
    done > /out/config-hashes.txt
  [ -s /out/config-hashes.txt ] || { echo "empty config hash listing"; exit 1; }
  [ -n "$AUTH" ] && { echo "$AUTH" > /out/root/root/.ssh/authorized_keys; chmod 700 /out/root/root; chmod 600 /out/root/root/.ssh/authorized_keys; }
  for try in 1 2 3 4 5; do apk add --no-cache e2fsprogs >/dev/null && break; sleep 10; done
  # 4.19 does not know the newest ext4 features (orphan_file, ...): keep to the classic set
  if [ "$SIZE_MIB" = "auto" ]; then USED=$(du -sm /out/root | cut -f1); SIZE_MIB=$(( USED * 13 / 10 + 400 )); [ $SIZE_MIB -lt 1536 ] && SIZE_MIB=1536; fi
  find /out/root -exec touch -h -d @$SOURCE_DATE_EPOCH {} +   # same mtimes in every build
  # fixed UUID/hash seed/time: no random or wall-clock input of our own in the image
  E2FSPROGS_FAKE_TIME=$SOURCE_DATE_EPOCH mke2fs -q -t ext4 -U 0f1e2d3c-4b5a-4968-8776-655443322110 -E hash_seed=0f1e2d3c-4b5a-4968-8776-655443322110  -b 4096 -L cyore-root -O ^orphan_file,^metadata_csum_seed -d /out/root /out/rootfs.ext4 ${SIZE_MIB}M
  echo "image size: ${SIZE_MIB} MiB"
  echo "files: $(du -sh /out/root | cut -f1)"
  chown -R $UID_:$GID_ /out'
(cd "$OUT" && sha256sum rootfs.ext4 > image.sha256)
echo "built $OUT/rootfs.ext4 ($(head -n 1 "$OUT/release.txt"))"
