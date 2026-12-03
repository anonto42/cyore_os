#!/bin/sh
# Host tests for cyore-firewall (owner request 2026-12-03, change system-hardening): fake iptables with state.
cd "$(dirname "$0")/../.." || exit 1
S=$PWD/config/rootfs/usr/local/sbin
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
FAIL=0
ok()  { echo "PASS $1"; }
bad() { echo "FAIL $1: got '$2' want '$3'"; FAIL=$((FAIL+1)); }
eq()  { [ "$2" = "$3" ] && ok "$1" || bad "$1" "$2" "$3"; }
kv()  { printf '%s\n' "$1" | sed -n "s/^$2=//p" | head -n 1; }
has() { grep -qxF -- "$2" "$3" && ok "$1" || bad "$1" "missing" "$2"; }
hasnt() { grep -qxF -- "$2" "$3" && bad "$1" "present" "absent: $2" || ok "$1"; }

sh -n "$S/cyore-firewall" && ok "syntax cyore-firewall" || bad "syntax cyore-firewall" error ok
grep -q 'cyore-firewall start' config/rootfs/sbin/cyore-init && ok "cyore-init starts the firewall" || bad "cyore-init starts the firewall" missing present
grep -q 'etc/cyore/sysctl.conf' config/rootfs/sbin/cyore-init && ok "cyore-init applies sysctl.conf" || bad "cyore-init applies sysctl.conf" missing present
for k in net.ipv4.conf.all.accept_redirects=0 net.ipv4.conf.all.send_redirects=0 fs.protected_symlinks=1 kernel.kptr_restrict=1; do
  grep -qx "$k" config/rootfs/etc/cyore/sysctl.conf && ok "sysctl $k" || bad "sysctl $k" missing present
done
grep -q 'cyore-ctl subreap -- true' config/rootfs/sbin/cyore-init && grep -q 'SUBREAP cyore-supervise core' config/rootfs/sbin/cyore-init && grep -q 'SUBREAP cyore-session' config/rootfs/sbin/cyore-init && ok "cyore-init wraps core and session in subreap (only if supported)" || bad "cyore-init subreap wiring" missing present
grep -q 'renice -n -5 -p \$\$' config/rootfs/usr/local/sbin/cyore-session && ok "session runs at nice -5" || bad "session nice" missing present
grep -q '^net.ipv4.conf.all.rp_filter' config/rootfs/etc/cyore/sysctl.conf && bad "rp_filter untouched (VPN/modem)" set unset || ok "rp_filter untouched (VPN/modem)"

V=$T/v; R=$T/root; B=$V/bin; mkdir -p "$B" "$R/etc/cyore"; export V
# fake iptables: $V/ipt4 or $V/ipt6, one "A chain rule" line per rule; $V/refuse6 makes v6 refuse conntrack
cat > "$B/fakeipt" <<'X'
#!/bin/sh
f=$V/$FAM
touch "$f"
[ "$FAM" = ipt6 ] && [ -f "$V/refuse6" ] && case " $* " in *" conntrack "*) exit 1 ;; esac
case $1 in
  -N) grep -qxF "N $2" "$f" && exit 1; echo "N $2" >> "$f" ;;
  -A) c=$2; shift 2; echo "A $c $*" >> "$f" ;;
  -I) c=$2; shift 3; { echo "A $c $*"; cat "$f"; } > "$f.n"; mv "$f.n" "$f" ;;
  -D) c=$2; shift 2; grep -qxF "A $c $*" "$f" || exit 1; grep -vxF "A $c $*" "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -F) grep -v "^A $2 " "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -X) grep -vxF "N $2" "$f" > "$f.n"; mv "$f.n" "$f" ;;
  -S) sed -n "s/^A $2 /-A $2 /p" "$f" ;;
esac
exit 0
X
printf '#!/bin/sh\nFAM=ipt4 exec "$V/bin/fakeipt" "$@"\n' > "$B/iptables-legacy"
printf '#!/bin/sh\nFAM=ipt6 exec "$V/bin/fakeipt" "$@"\n' > "$B/ip6tables-legacy"
chmod +x "$B"/*
fw() { CYORE_FW_ROOT=$R PATH=$B:$PATH sh "$S/cyore-firewall" "$1" 2>&1; }
conf() { printf '%s\n' "$@" > "$R/etc/cyore/firewall.conf"; }
reset() { : > "$V/ipt4"; : > "$V/ipt6"; rm -f "$V/refuse6"; }

reset; conf enabled=1 open_tcp= open_udp=
OUT=$(fw start); eq "start" "$?/$(kv "$OUT" state)/$(kv "$OUT" v6)" "0/on/on"
F=$V/ipt4
eq "  INPUT jumps to CYORE_IN first" "$(grep '^A INPUT ' "$F" | head -n 1)" "A INPUT -j CYORE_IN"
has "  replies accepted" "A CYORE_IN -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT" "$F"
has "  loopback accepted" "A CYORE_IN -i lo -j ACCEPT" "$F"
has "  DHCP replies accepted" "A CYORE_IN -p udp --sport 67 --dport 68 -j ACCEPT" "$F"
has "  SSH from the LAN" "A CYORE_IN -p tcp --dport 22 -s 192.168.0.0/16 -j ACCEPT" "$F"
hasnt "  SSH not open to everyone" "A CYORE_IN -p tcp --dport 22 -j ACCEPT" "$F"
has "  USB rescue link" "A CYORE_IN -i usb0 -j ACCEPT" "$F"
has "  hotspot DNS" "A CYORE_IN -i ap0 -p udp --dport 53 -j ACCEPT" "$F"
eq "  drop is the last rule" "$(grep '^A CYORE_IN ' "$F" | tail -n 1)" "A CYORE_IN -j DROP"
has "  v6: neighbour discovery" "A CYORE_IN6 -p ipv6-icmp -j ACCEPT" "$V/ipt6"
has "  v6: SSH link-local" "A CYORE_IN6 -p tcp --dport 22 -s fe80::/10 -j ACCEPT" "$V/ipt6"
OUT=$(fw start); eq "start twice: one jump, one chain" "$(grep -c '^A INPUT -j CYORE_IN$' "$F")/$(grep -c '^N CYORE_IN$' "$F")" "1/1"
OUT=$(fw status); eq "status" "$(kv "$OUT" state)/$(kv "$OUT" v6)" "on/on"
OUT=$(fw stop); eq "stop" "$(kv "$OUT" state)|$(cat "$V/ipt4")|$(cat "$V/ipt6")" "off||"

reset; conf enabled=1 'open_tcp=8080 99999 x;rm 443' 'open_udp=5353'
fw start >/dev/null
has "open_tcp port opened" "A CYORE_IN -p tcp --dport 8080 -j ACCEPT" "$F"
has "  second port" "A CYORE_IN -p tcp --dport 443 -j ACCEPT" "$F"
eq "  junk and out-of-range ports ignored" "$(grep -c -e '99999' -e 'rm' "$F")" 0
has "open_udp port opened" "A CYORE_IN -p udp --dport 5353 -j ACCEPT" "$F"

reset; touch "$V/refuse6"; conf enabled=1
OUT=$(fw start); eq "v6 refused: v4 on, v6 removed entirely" "$(kv "$OUT" state)/$(kv "$OUT" v6)/$(cat "$V/ipt6")" "on/off/"

reset; conf enabled=0
OUT=$(fw start); eq "disabled in the config" "$(kv "$OUT" state)|$(cat "$V/ipt4")" "off|"
OUT=$(fw bogus); eq "unknown verb" "$?" 2
