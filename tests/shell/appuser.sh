#!/bin/sh
# Host tests for cyore-appuser and cyore-browser (owner request 2026-12-03, change app-nonroot-execution):
# fake root, fake cyore-ctl/firefox.  The real privilege drop is tested in crates/cyore-ctl (runas).
cd "$(dirname "$0")/../.." || exit 1
S=$PWD/config/rootfs/usr/local/sbin
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
R=$T/root; B=$T/bin; V=$T/v; mkdir -p "$R" "$B" "$V"
ok()  { echo "PASS $1"; }
bad() { echo "FAIL $1: got '$2' want '$3'"; }
eq()  { [ "$2" = "$3" ] && ok "$1" || bad "$1" "$2" "$3"; }

for f in cyore-appuser cyore-browser; do sh -n "$S/$f" && ok "syntax $f" || bad "syntax $f" error ok; done
ap() { CYORE_APPUSER_ROOT=$R sh "$S/cyore-appuser" "$@" 2>&1; }
ap ensure browser 1001 >/dev/null; eq "appuser refuses an Android AID" "$?" 2
ap ensure 'a;b' 61000 >/dev/null; eq "appuser refuses a bad name" "$?" 2
ap ensure browser 61000; eq "appuser ensure" "$?" 0
eq "  home 0700" "$(stat -c %a "$R/home/browser")" 700
eq "  runtime dir 0700" "$(stat -c %a "$R/run/cyore/user/browser")" 700

cat > "$B/cyore-ctl" <<'EOF'
#!/bin/sh
[ "$1" = runas ] && [ "$3" = -- ] || exit 125
echo "$2 $XDG_RUNTIME_DIR" > "$V/runas"; shift 3; exec "$@"
EOF
cat > "$B/firefox" <<'EOF'
#!/bin/sh
printf '%s\n' "$@" > "$V/ff-args"
EOF
chmod +x "$B"/*
br() { V=$V CYORE_APPUSER_ROOT=$R CYORE_BROWSER_FIREFOX=$B/firefox PATH=$B:$S:$PATH sh "$S/cyore-browser" "$@" 2>&1; }

mkdir -p "$R/root/.mozilla/firefox/x.default"; echo bm > "$R/root/.mozilla/firefox/x.default/places"
br --new-instance about:blank; eq "browser starts" "$?" 0
eq "  as the browser user, own runtime dir" "$(cat "$V/runas")" "browser /run/cyore/user/browser"
eq "  args passed through" "$(tr '\n' ' ' < "$V/ff-args")" "--new-instance about:blank "
eq "  old root profile copied" "$(cat "$R/home/browser/.mozilla/firefox/x.default/places" 2>/dev/null)" bm
eq "  old root profile kept as a backup" "$(cat "$R/root/.mozilla/firefox/x.default/places")" bm
eq "  Downloads linked for the Files app" "$(readlink "$R/root/Downloads/Browser")" /home/browser/Downloads
echo new > "$R/home/browser/.mozilla/firefox/x.default/places"; br about:blank >/dev/null
eq "  copied once only" "$(cat "$R/home/browser/.mozilla/firefox/x.default/places")" new
# fail-closed: the user cannot be prepared -> no Firefox at all
rm -f "$V/ff-args"
mkdir -p "$T/ro"; chmod 500 "$T/ro"
OUT=$(V=$V CYORE_APPUSER_ROOT=$T/ro/x CYORE_BROWSER_FIREFOX=$B/firefox PATH=$B:$S:$PATH sh "$S/cyore-browser" about:blank 2>&1)
eq "user not prepared: refuses" "$?" 126
[ -e "$V/ff-args" ] && bad "  Firefox not started" started absent || ok "  Firefox not started"
chmod 700 "$T/ro"
# every launcher of the normal browser goes through cyore-browser
grep -q '"id": "browser".*"exec": \["/usr/local/sbin/cyore-browser"' config/rootfs/etc/cyore/apps.json && ok "apps.json browser via cyore-browser" || bad "apps.json browser" firefox-esr cyore-browser
grep -q '"id": "browser".*"desktop": "cyore-browser.desktop"' config/rootfs/etc/cyore/catalogue.json && ok "links open via cyore-browser.desktop" || bad "catalogue desktop" firefox-esr.desktop cyore-browser.desktop
grep -q '^Exec=/usr/local/sbin/cyore-browser %u$' config/rootfs/usr/share/applications/cyore-browser.desktop && ok "desktop entry Exec" || bad "desktop entry Exec" missing present
grep -q 'spawn_simple("/usr/local/sbin/cyore-browser"' crates/cyore-core/src/app/daemon/system.rs && ok "core opens maps via cyore-browser" || bad "core map open" firefox-esr cyore-browser
grep -q 'for u in browser:61000 torbrowser:61001' scripts/build_rootfs.sh && ok "image has the app users" || bad "image app users" missing present
