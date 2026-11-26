#!/bin/sh
# One-time switch of a tablet that still runs the old "walpad" names to Cyore, over SSH, without
# flashing (owner request 2026-11-26).  Run on the host after scripts/build_rust.sh.
#   scripts/device/upgrade_to_cyore.sh [--host IP] [--dry-run]
#
# On the tablet (every remote call has a timeout; nothing of the old system is deleted):
#   1. /etc/walpad -> /etc/cyore and /var/lib/walpad -> /var/lib/cyore (the directories themselves).
#      cyore-init would do the same on boot; doing it first means the device's own runtime state
#      (Wi-Fi, hotspot.conf, volume, switches -- nothing the image ships, so step 2 cannot touch it)
#      is already in place under its new name before anything else runs.
#   2. config/rootfs is copied over /, file by file, always overwriting.  Every file this overwrites
#      is one the image itself ships (apps.json, runtime.conf, ...): never the owner's own runtime
#      state, which step 1 already moved and which the image never ships in the first place.
#   3. The Rust binaries become release /usr/local/lib/cyore/<git sha> (current -> it) with the
#      /usr/local/bin links, the same layout scripts/build_rootfs.sh and scripts/deploy.sh use.
#      fbmirror is rebuilt (it reads /run/cyore/...).
#   4. The old init is kept as /sbin/walpad-init.old; /sbin/walpad-init (what the frozen boot ramdisk
#      starts) becomes a link to cyore-init.
# It does not reboot.  Afterwards: reboot, then `ssh root@IP cyore-ctl-rs status`.
# Rollback (the old scripts and binaries are still on the tablet):
#   ssh root@IP 'mv -f /sbin/walpad-init.old /sbin/walpad-init; mv /etc/cyore /etc/walpad; mv /var/lib/cyore /var/lib/walpad; sync'
#   then reboot.
set -eu
cd "$(dirname "$0")/../.."

HOST="" DRY=0
while [ $# -gt 0 ]; do
  case $1 in
    --host) HOST=$2; shift ;;
    --dry-run) DRY=1 ;;
    -h|--help) sed -n '2,22p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
  shift
done

B=build/rust/aarch64
for n in cyore-core cyore-shell cyore-ctl; do
  [ -f "$B/$n" ] || { echo "missing $B/$n: run scripts/build_rust.sh first" >&2; exit 1; }
done
for t in padui dmlinear; do [ -x "tools/$t/$t" ] || bash "tools/$t/build.sh" >&2; done
bash tools/fbmirror/build.sh >&2

SHA=$(git rev-parse --short HEAD); git diff --quiet HEAD -- 2>/dev/null || SHA="$SHA-dirty"
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
R=$W/root
cp -a config/rootfs "$R"
rm -f "$R/sbin/walpad-init"                         # made on the tablet, after the old init is kept
find "$R" -name __pycache__ -type d -prune -exec rm -rf {} +
for t in dmlinear padui fbmirror; do install -D -m 755 "tools/$t/$t" "$R/usr/local/bin/$t"; done
REL=usr/local/lib/cyore/$SHA
mkdir -p "$R/$REL" "$R/usr/local/bin"
for n in cyore-core cyore-shell cyore-ctl cyore-btbridge cyore-gnss; do
  [ -f "$B/$n" ] || continue
  install -m 755 "$B/$n" "$R/$REL/$n"
  link=$n; [ "$n" = cyore-ctl ] && link=cyore-ctl-rs
  ln -sfn "../lib/cyore/current/$n" "$R/usr/local/bin/$link"
done
ln -sfn "$SHA" "$R/usr/local/lib/cyore/current"
[ -f scripts/cyore-usbmode ] && install -m 755 scripts/cyore-usbmode "$R/usr/local/sbin/cyore-usbmode"
chmod 755 "$R/sbin/cyore-init" "$R"/usr/local/sbin/* "$R"/usr/local/bin/*
tar -C "$W" --owner=0 --group=0 --numeric-owner -czf "$W/up.tgz" root   # root-owned on the tablet
SUM=$(sha256sum "$W/up.tgz" | cut -d' ' -f1)
echo "release $SHA: $(tar -tzf "$W/up.tgz" | wc -l) entries, sha256 $SUM"
[ $DRY -eq 1 ] && { echo "(dry run: nothing sent)"; exit 0; }

[ -n "$HOST" ] || HOST=$(bash scripts/wifi_find.sh --ip-only) || { echo "no tablet found; use --host" >&2; exit 1; }
SSH_OPTS="-o ConnectTimeout=8 -o ServerAliveInterval=5 -o ServerAliveCountMax=3 -o BatchMode=yes ${CYORE_SSH_EXTRA:-}"
rsh() { ssh $SSH_OPTS "root@$HOST" "$1"; }

rsh "timeout 10 rm -rf /tmp/cyore-up && mkdir -p /tmp/cyore-up"
ssh $SSH_OPTS "root@$HOST" "timeout 120 cat > /tmp/cyore-up/up.tgz" < "$W/up.tgz"
got=$(rsh "timeout 30 sha256sum /tmp/cyore-up/up.tgz" | cut -d' ' -f1)
[ "$got" = "$SUM" ] || { echo "HASH MISMATCH: nothing changed on the tablet" >&2; exit 1; }
rsh "timeout 120 sh -euc '
  cd /tmp/cyore-up && tar -xzf up.tgz
  S=/tmp/cyore-up/root
  for d in /etc /var/lib; do
    if [ -d \$d/walpad ] && [ ! -L \$d/walpad ] && [ ! -e \$d/cyore ]; then mv \$d/walpad \$d/cyore; echo \"moved \$d/walpad -> \$d/cyore\"; fi
  done
  if [ -f /sbin/walpad-init ] && [ ! -L /sbin/walpad-init ]; then mv /sbin/walpad-init /sbin/walpad-init.old; echo \"old init kept: /sbin/walpad-init.old\"; fi
  # Install file by file, never a directory-wide cp over the live tree, and never \"keep whatever the
  # tablet already has\" for the handful of config files the image itself ships (apps.json,
  # catalogue.json, defaults.json, devd.json, keys.json, openbox-rc.xml, runtime.conf, touch.json).
  # Those always overwrite with the shipped version below: they are not owner data (owner state such
  # as hotspot.conf is never part of \$S, so it is never touched either way), and keeping an old copy
  # across a rename is actively wrong -- a 2026-11-26 run of this script kept an old runtime.conf
  # whose field names were still WALPAD_* (the rename changed them to CYORE_*), so the new cyore-rust-
  # check read none of them, decided the device was unusable and fell back to the rescue screen.
  #
  # The staged tree \$S also came from a local git checkout whose directory permissions are whatever
  # this host happened to give them (git tracks only a file executable bit, never a directory mode)
  # -- not the permissions this tablet already has.  That same earlier run copied the checkout
  # directory /root (group- and world-writable) onto the live /root, and dropbear then refused every
  # key login (it checks that the home directory is not writable by anyone else).  mkdir -p below
  # creates a missing parent directory but never changes the mode of one that already exists, so an
  # existing directory such as /root, /etc or /root/.ssh can never be touched by this step again.
  # (cp/chmod/mkdir only, no install -D: this device may be running plain BusyBox, whose install
  # applet does not reliably support that option.)
  ( cd \$S && find . -type f ) | while IFS= read -r f; do
    d=\$(dirname \"/\${f#./}\"); mkdir -p \"\$d\"
    cp \"\$S/\$f\" \"/\${f#./}\"
    chmod \"\$(stat -c %a \"\$S/\$f\")\" \"/\${f#./}\"
  done
  ( cd \$S && find . -type l ) | while IFS= read -r f; do
    mkdir -p \"\$(dirname \"/\${f#./}\")\"
    ln -sfn \"\$(readlink \"\$S/\$f\")\" \"/\${f#./}\"
  done
  ln -sfn cyore-init /sbin/walpad-init
  # belt and suspenders: restore the one security-relevant mode this bug broke before, even though
  # the file-by-file copy above can no longer touch it
  chmod 700 /root 2>/dev/null
  [ -d /root/.ssh ] && chmod 700 /root/.ssh 2>/dev/null
  [ -f /root/.ssh/authorized_keys ] && chmod 600 /root/.ssh/authorized_keys 2>/dev/null
  [ -x /sbin/cyore-init ] && [ -x /usr/local/lib/cyore/current/cyore-core ]
  sync; rm -rf /tmp/cyore-up
  echo \"installed release $SHA: reboot to start Cyore\"
'"
