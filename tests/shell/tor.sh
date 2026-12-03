#!/bin/sh
# Host tests for cyore-tor, cyore-torbrowser and the onion profile of cyore-vpn (owner request
# 2026-12-03, change tor-browser-and-onion-vpn): fake root, fake tor/firefox/ip/iptables with a nat
# table.  Run by tests/shell/run.sh.  No network, no real tor.
cd "$(dirname "$0")/../.." || exit 1
S=$PWD/config/rootfs/usr/local/sbin
T=$(mktemp -d)
cleanup() {
  for f in "$T"/root/run/cyore/tor/tor.pid "$T"/root/run/cyore/vpn/watch.pid; do
    p=$(cat "$f" 2>/dev/null) && [ -n "$p" ] && kill "$p" 2>/dev/null
  done
  rm -rf "$T"
}
trap cleanup EXIT
FAIL=0
ok()  { echo "PASS $1"; }
bad() { echo "FAIL $1: got '$2' want '$3'"; FAIL=$((FAIL+1)); }
eq()  { [ "$2" = "$3" ] && ok "$1" || bad "$1" "$2" "$3"; }
kv()  { printf '%s\n' "$1" | sed -n "s/^$2=//p" | head -n 1; }
has() { grep -qxF -- "$2" "$3" && ok "$1" || bad "$1" "$(cat "$3")" "$2"; }

for f in cyore-tor cyore-torbrowser cyore-vpn; do sh -n "$S/$f" && ok "syntax $f" || bad "syntax $f" error ok; done
case " $(CYORE_PRINT_PKGS=1 bash scripts/build_rootfs.sh) " in *" tor "*) ok "image has tor";; *) bad "image has tor" missing present;; esac
grep -q '"^tor:"' scripts/build_rootfs.sh && ok "build_rootfs.sh creates the tor user" || bad "build_rootfs.sh creates the tor user" missing present
grep -q '"id": "tor-browser".*"exec": \["/usr/local/sbin/cyore-torbrowser"\]' config/rootfs/etc/cyore/apps.json && ok "apps.json has the Tor browser" || bad "apps.json has the Tor browser" missing present
grep -q '"id": "tor".*"packages": \["tor"\]' config/rootfs/etc/cyore/catalogue.json && ok "App store offers the tor package" || bad "App store offers tor" missing present
# torrc: every listener on loopback only
eq "torrc listeners are loopback only" "$(grep -E '^(Socks|Trans|DNS)Port' config/rootfs/etc/tor/torrc | grep -vc ' 127\.0\.0\.1:')" 0
U=config/rootfs/usr/share/cyore/tor/user.js
for p in '"network.proxy.socks_remote_dns", true' '"network.proxy.failover_direct", false' \
  '"network.proxy.type", 1' '"network.proxy.socks_port", 9050' '"media.peerconnection.enabled", false'; do
  grep -qF "$p" "$U" && ok "Tor browser pref $p" || bad "Tor browser pref $p" missing present
done

V=$T/v; R=$T/root; B=$V/bin
mkdir -p "$B" "$R/etc/cyore" "$R/etc/tor" "$R/run/cyore" "$R/usr/share/cyore/tor" "$R/var/lib/cyore/vpn"
cp config/rootfs/etc/tor/torrc "$R/etc/tor/torrc"
cp config/rootfs/usr/share/cyore/tor/* "$R/usr/share/cyore/tor/"
export V
ln -s "$S/cyore-tor" "$B/cyore-tor"
# fake tor: daemonises a sleeper, writes its pid and the bootstrap lines ($V/boot: last percent)
cat > "$B/tor" <<'EOF'
#!/bin/sh
echo "tor $*" >> "$V/calls"
while [ $# -gt 0 ]; do case $1 in --PidFile) pf=$2; shift;; --Log) lf=${2#notice file }; shift;; esac; shift; done
[ -f "$V/tor-fail" ] && exit 1
sleep 300 > /dev/null 2>&1 &
echo $! > "$pf"
for b in 5 50 $(cat "$V/boot" 2>/dev/null || echo 100); do echo "[notice] Bootstrapped $b% (x): x" >> "$lf"; done
EOF
cat > "$B/ip" <<'EOF'
#!/bin/sh
echo "ip $*" >> "$V/calls"
[ "$1" = -6 ] && exit 0
case "$1 $2" in
  "route show") sed 's/$/ /' "$V/routes" ;;   # like the tablet: a trailing space on every line
  "route add") shift 2
    case "$*" in "default via 192.168.0.1"*) grep -q '^192\.168\.0\.0/24 ' "$V/routes" || exit 2 ;; esac
    grep -qxF -- "$*" "$V/routes" && exit 2; echo "$*" >> "$V/routes" ;;
  "route del") shift 2; grep -vxF -- "$*" "$V/routes" > "$V/routes.n"; mv "$V/routes.n" "$V/routes" ;;
  "link show") exit 1 ;;
esac
exit 0
EOF
# iptables with tables: filter in $V/ipt, nat in $V/ipt.nat; $V/no-redirect refuses REDIRECT
cat > "$B/iptables-legacy" <<'EOF'
#!/bin/sh
echo "iptables $*" >> "$V/calls"
f=$V/ipt
[ "$1" = -t ] && { [ "$2" = nat ] && f=$V/ipt.nat; shift 2; }
touch "$f"
case " $* " in *" REDIRECT "*) [ -f "$V/no-redirect" ] && exit 1 ;; esac
case $1 in
  -N) grep -qxF "N $2" "$f" && exit 1; echo "N $2" >> "$f" ;;
  -A) c=$2; shift 2; echo "A $c $*" >> "$f" ;;
  -I) c=$2; shift 3; echo "A $c $*" >> "$f" ;;
  -D) c=$2; shift 2; grep -qxF "A $c $*" "$f" || exit 1; grep -vxF "A $c $*" "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -F) grep -v "^A $2 " "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -X) grep -vxF "N $2" "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -S) cat "$f" ;;
esac
exit 0
EOF
printf '#!/bin/sh\nexit 0\n' > "$B/ip6tables-legacy"
cat > "$B/firefox-esr" <<'EOF'
#!/bin/sh
printf '%s\n' "$@" > "$V/ff-args"
echo "$MOZ_APP_REMOTINGNAME" > "$V/ff-env"
[ -f "$V/../root/run/cyore/tor/browser.pid" ] && echo open > "$V/ff-saw-pid"
if [ -f "$V/ff-slow" ]; then  # a Firefox that takes a while to quit after SIGTERM
  echo $$ > "$V/ff-pid"; trap 'sleep 1; echo quit > "$V/ff-quit"; exit 0' TERM
  sleep 30 & wait; exit 0
fi
exit 0
EOF
# runas: records who Firefox would run as (the real one drops root; crates/cyore-ctl tests)
cat > "$B/cyore-ctl" <<'EOF'
#!/bin/sh
[ "$1" = runas ] && [ "$3" = -- ] || exit 125
echo "$2 $XDG_RUNTIME_DIR" > "$V/runas"; shift 3; exec "$@"
EOF
chmod +x "$B"/*

tor_() { CYORE_TOR_ROOT=$R CYORE_TOR_BIN=${TB:-$B/tor} PATH=$B:$PATH sh "$S/cyore-tor" "$@" 2>&1; }
torpid() { cat "$R/run/cyore/tor/tor.pid" 2>/dev/null; }
alive() { p=$(torpid); [ -n "$p" ] && kill -0 "$p" 2>/dev/null && echo yes || echo no; }

# --- cyore-tor
OUT=$(TB=tor-absent-cyore tor_ status); eq "tor missing" "$?/$(kv "$OUT" state)" "1/missing"
OUT=$(TB=tor-absent-cyore tor_ start); eq "start without tor fails" "$?/$(kv "$OUT" state)" "1/missing"
OUT=$(tor_ status); eq "status before start" "$?/$(kv "$OUT" state)" "1/stopped"
OUT=$(tor_ start); eq "start" "$?/$(kv "$OUT" state)/$(kv "$OUT" bootstrap)" "0/running/100"
eq "  tor runs" "$(alive)" yes
grep -q -- "-f $R/etc/tor/torrc --RunAsDaemon 0" "$V/calls" && ok "  started from the fixed torrc, not as a self-daemonising process" || bad "  torrc" "$(cat "$V/calls")" "-f torrc"
eq "  data dir 0700" "$(stat -c %a "$R/var/lib/tor")" 700
P1=$(torpid); OUT=$(tor_ start); eq "start again keeps the same tor" "$?/$(torpid)" "0/$P1"
OUT=$(tor_ ready 3); eq "ready" "$?/$(kv "$OUT" bootstrap)" "0/100"
OUT=$(tor_ stop); eq "stop needs a user" "$?" 2
mkdir -p "$R/run/cyore/vpn"; echo tor > "$R/run/cyore/vpn/kind"; : > "$R/run/cyore/vpn/active"
OUT=$(tor_ stop browser); eq "browser closes, onion VPN still on: tor stays" "$(kv "$OUT" state)/$(alive)" "running/yes"
rm -f "$R/run/cyore/vpn/active" "$R/run/cyore/vpn/kind"
sleep 300 & SP=$!; echo $SP > "$R/run/cyore/tor/browser.pid"
OUT=$(tor_ stop vpn); eq "onion VPN off, browser open: tor stays" "$(kv "$OUT" state)/$(alive)" "running/yes"
kill $SP 2>/dev/null; wait $SP 2>/dev/null
OUT=$(tor_ stop vpn); eq "nobody uses it: tor stops" "$(kv "$OUT" state)/$(alive)" "stopped/no"
echo 40 > "$V/boot"; tor_ start >/dev/null
OUT=$(tor_ ready 2); eq "ready times out at 40 %" "$?/$(kv "$OUT" bootstrap)" "1/40"
case $(kv "$OUT" reason) in *"did not connect"*) ok "  reason says so";; *) bad "  reason" "$OUT" "did not connect";; esac
tor_ stop force >/dev/null; eq "stop force" "$(alive)" no
# a stop that raced with a new start leaves the new tor's pid file alone
# (an old tor slow to die: ignores TERM, so stop waits for it while the new pid file appears)
sh -c 'trap "" TERM; exec sleep 30' & SP=$!; echo $SP > "$R/run/cyore/tor/tor.pid"
( sleep 0.5; echo 999999 > "$R/run/cyore/tor/tor.pid.n"; mv "$R/run/cyore/tor/tor.pid.n" "$R/run/cyore/tor/tor.pid" ) &
tor_ stop force >/dev/null; wait $SP 2>/dev/null
eq "stop keeps a newer tor's pid file" "$(torpid)" 999999
rm -f "$R/run/cyore/tor/tor.pid"
# a dead tor that nobody reaped (the device's PID 1 never does) is a zombie: it counts as stopped
sh -c "true & echo \$! > '$R/run/cyore/tor/tor.pid'; exec sleep 3" & ZP=$!
sleep 0.5
grep -q '^State:[[:space:]]*Z' "/proc/$(torpid)/status" 2>/dev/null && {
  OUT=$(tor_ status); eq "zombie tor counts as stopped" "$(kv "$OUT" state)" stopped; }
kill $ZP 2>/dev/null; wait $ZP 2>/dev/null; rm -f "$R/run/cyore/tor/tor.pid"
rm -f "$V/boot"

# --- cyore-torbrowser
tb() { CYORE_TOR_ROOT=$R CYORE_TOR_BIN=${TB:-$B/tor} CYORE_TORBROWSER_WAIT=2 PATH=$B:$S:$PATH sh "$S/cyore-torbrowser" 2>&1; }
rm -f "$V/ff-args" "$V/ff-saw-pid"; tb >/dev/null
eq "browser exit code" "$?" 0
cmp -s "$R/var/lib/cyore/torbrowser/user.js" "$U" && ok "  profile prefs copied" || bad "  profile prefs copied" differ same
eq "  profile dir 0700" "$(stat -c %a "$R/var/lib/cyore/torbrowser")" 700
grep -qxF -- "$R/var/lib/cyore/torbrowser" "$V/ff-args" && grep -qx -- --no-remote "$V/ff-args" && ok "  own profile, not the normal browser's" || bad "  own profile" "$(cat "$V/ff-args")" "--profile ..."
eq "  opens the Tor check page" "$(tail -n 1 "$V/ff-args")" "https://check.torproject.org/"
grep -qx -- --class=tor-browser "$V/ff-args" && ok "  window class tor-browser" || bad "  window class" "$(cat "$V/ff-args")" "--class=tor-browser"
eq "  marked open while running" "$(cat "$V/ff-saw-pid" 2>/dev/null)" open
[ -e "$R/run/cyore/tor/browser.pid" ] && bad "  mark removed after close" present absent || ok "  mark removed after close"
eq "  tor stopped after the browser closed" "$(alive)" no
eq "  Firefox runs as torbrowser, own runtime dir" "$(cat "$V/runas" 2>/dev/null)" "torbrowser /run/cyore/user/torbrowser"
eq "  torbrowser home 0700" "$(stat -c %a "$R/home/torbrowser" 2>/dev/null)" 700
grep -q 'cyore-ctl runas torbrowser -- "$FF"' "$S/cyore-torbrowser" && [ "$(grep -v '^[[:space:]]*#' "$S/cyore-torbrowser" | grep '"$FF"' | grep -vc 'runas torbrowser')" = 0 ] && ok "  no root Firefox path" || bad "  no root Firefox path" root runas
# Close app: the core TERMs the launcher (and KILLs it 3 s later); Firefox gets the signal, the cleanup
# still runs after Firefox is gone, and the launcher itself is gone at once
: > "$V/ff-slow"; rm -f "$V/ff-pid" "$V/ff-quit"
CYORE_TOR_ROOT=$R CYORE_TOR_BIN=$B/tor CYORE_TORBROWSER_WAIT=2 PATH=$B:$S:$PATH sh "$S/cyore-torbrowser" >/dev/null 2>&1 & LP=$!
i=0; while [ ! -s "$V/ff-pid" ] && [ $i -lt 40 ]; do i=$((i+1)); sleep 0.25; done
eq "  pid mark is Firefox's own pid" "$(cat "$R/run/cyore/tor/browser.pid" 2>/dev/null)" "$(cat "$V/ff-pid" 2>/dev/null)"
L0=$(tail -n 1 "$R/var/log/cyore-tor.log")
kill -TERM $LP; wait $LP; eq "close: launcher exits at once" "$?" 143
eq "  tor still up while Firefox quits" "$(alive)" yes
i=0; while { [ -e "$R/run/cyore/tor/browser.pid" ] || [ "$(tail -n 1 "$R/var/log/cyore-tor.log")" = "${L0:-}" ]; } && [ $i -lt 60 ]; do i=$((i+1)); sleep 0.25; done
eq "  Firefox got the signal and quit" "$(cat "$V/ff-quit" 2>/dev/null)" quit
[ -e "$R/run/cyore/tor/browser.pid" ] && bad "  mark removed after Firefox quit" present absent || ok "  mark removed after Firefox quit"
eq "  tor stopped after Firefox quit" "$(alive)" no
rm -f "$V/ff-slow"
TB=tor-absent-cyore tb >/dev/null
eq "tor missing: local explanation page" "$(tail -n 1 "$V/ff-args")" "file://$R/usr/share/cyore/tor/missing.html"

# --- cyore-vpn profile onion
PRE_ROUTES='default via 192.168.0.1 dev wlan0 metric 10
192.168.0.0/24 dev wlan0 proto kernel scope link src 192.168.0.100'
reset() {
  printf '%s\n' "$PRE_ROUTES" > "$V/routes"; echo "N OUTPUT" > "$V/ipt"; echo "N OUTPUT" > "$V/ipt.nat"; : > "$V/calls"
  rm -f "$V/no-redirect" "$V/tor-fail" "$V/boot"
  printf 'nameserver 192.168.0.1\nsearch lan\n' > "$R/etc/resolv.conf"
}
vpn() { CYORE_VPN_ROOT=$R CYORE_TOR_BIN=${TB:-$B/tor} PATH=$B:$PATH CYORE_VPN_TOR_WAIT=${TW:-3} CYORE_VPN_WATCH_EVERY=1 sh "$S/cyore-vpn" "$1" 2>&1; }
printf 'profile=onion\nkill_switch=0\n' > "$R/etc/cyore/vpn.conf"

reset
OUT=$(vpn up); eq "onion up" "$?/$(kv "$OUT" state)" "0/on"
eq "  profile, kind, iface" "$(kv "$OUT" profile)/$(kv "$OUT" kind)/$(kv "$OUT" iface)" "onion/tor/tor"
eq "  always fail-closed, nothing to confirm" "$(kv "$OUT" kill_switch)/$(kv "$OUT" revert_in)" "1/"
eq "  tor bootstrapped" "$(kv "$OUT" bootstrap)" 100
has "  DNS goes to the tor DNSPort" "A CYORE_TOR -p udp --dport 53 -j REDIRECT --to-ports 5353" "$V/ipt.nat"
has "  TCP goes to the TransPort" "A CYORE_TOR -p tcp --syn -j REDIRECT --to-ports 9040" "$V/ipt.nat"
has "  .onion addresses go to the TransPort" "A CYORE_TOR -p tcp -d 10.192.0.0/10 -j REDIRECT --to-ports 9040" "$V/ipt.nat"
has "  tor's own traffic is not redirected" "A CYORE_TOR -m owner --uid-owner tor -j RETURN" "$V/ipt.nat"
has "  nat OUTPUT jumps to the chain" "A OUTPUT -j CYORE_TOR" "$V/ipt.nat"
has "  filter OUTPUT jumps to the reject chain" "A OUTPUT -j CYORE_TOR_F" "$V/ipt"
eq "  the reject rule is last" "$(grep '^A CYORE_TOR_F ' "$V/ipt" | tail -n 1)" "A CYORE_TOR_F -j REJECT"
has "  LAN (SSH) is exempt" "A CYORE_TOR_F -d 192.168.0.0/16 -j ACCEPT" "$V/ipt"
n1=$(grep -n -- '-d 10.192.0.0/10' "$V/ipt.nat" | cut -d: -f1); n2=$(grep -n -- '-d 10.0.0.0/8 -j RETURN' "$V/ipt.nat" | cut -d: -f1)
[ "$n1" -lt "$n2" ] && ok "  .onion range redirected before the 10/8 LAN exemption" || bad "  rule order" "$n1/$n2" "onion first"
eq "  no route changes" "$(cat "$V/routes")" "$PRE_ROUTES"
OUT=$(vpn status); eq "  status" "$(kv "$OUT" state)/$(kv "$OUT" kind)" "on/tor"
# tor dies: blocked until it is back (watcher restarts it)
kill "$(torpid)"; sleep 0.3
OUT=$(vpn status); eq "tor killed: reconnecting" "$(kv "$OUT" state)" starting
has "  the reject chain stays (fail-closed)" "A CYORE_TOR_F -j REJECT" "$V/ipt"
i=0; while [ $i -lt 30 ] && [ "$(alive)" = no ]; do sleep 0.2; i=$((i+1)); done
eq "  watcher restarted tor" "$(alive)" yes
OUT=$(vpn down); eq "onion down" "$?/$(kv "$OUT" state)" "0/off"
eq "  filter restored" "$(cat "$V/ipt")" "N OUTPUT"
eq "  nat restored" "$(cat "$V/ipt.nat")" "N OUTPUT"
eq "  routes restored" "$(cat "$V/routes")" "$PRE_ROUTES"
eq "  no route was deleted (trailing spaces in ip route output)" "$(grep -c 'ip route del' "$V/calls")" 0
eq "  resolv.conf unchanged" "$(cat "$R/etc/resolv.conf")" "$(printf 'nameserver 192.168.0.1\nsearch lan')"
eq "  tor stopped (no browser open)" "$(alive)" no

reset; touch "$V/no-redirect"
OUT=$(vpn up); eq "kernel refuses REDIRECT: fails" "$?/$(kv "$OUT" state)" "1/failed"
case $(kv "$OUT" reason) in *"onion routing"*) ok "  reason names it";; *) bad "  reason" "$(kv "$OUT" reason)" "onion routing";; esac
eq "  filter cleaned" "$(cat "$V/ipt")" "N OUTPUT"
eq "  nat cleaned" "$(cat "$V/ipt.nat")" "N OUTPUT"
vpn down >/dev/null

reset; echo 30 > "$V/boot"; TW=2
OUT=$(vpn up); eq "tor never bootstraps: fails" "$?/$(kv "$OUT" state)" "1/failed"
eq "  everything removed" "$(cat "$V/ipt")|$(cat "$V/ipt.nat")|$(alive)" "N OUTPUT|N OUTPUT|no"
vpn down >/dev/null; TW=3

reset
OUT=$(TB=tor-absent-cyore vpn up); eq "tor not installed: fails" "$?/$(kv "$OUT" state)" "1/failed"
case $(kv "$OUT" reason) in *"not installed"*) ok "  reason says to install it";; *) bad "  reason" "$(kv "$OUT" reason)" "not installed";; esac
TB=tor-absent-cyore vpn down >/dev/null

