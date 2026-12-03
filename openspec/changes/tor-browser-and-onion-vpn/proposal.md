# Tor browser and onion VPN

## Why

Owner request 2026-12-03: "add ... the feature ... of tor browser with normal browser and also on
settings ... add onion based vpn option on the settings". The tablet has Firefox ESR and a VPN screen
(WireGuard/OpenVPN, change `vpn-and-dns`) but no way to use the Tor network.

## What changes

- `tor` (Alpine package) in the image, plus a package-only App store entry "Tor network" so a running
  tablet can install it without a reflash. A `tor` system user is created by `build_rootfs.sh`
  (apk runs with `--no-scripts` there) and by `cyore-tor` when missing.
- `cyore-tor start|stop|status|ready`: one tor daemon for everything, from the fixed
  `/etc/tor/torrc` (loopback only: SOCKS 9050, TransPort 9040, DNSPort 5353, `.onion` automap to
  10.192.0.0/10). Reports `bootstrap=<percent>`. Leaves tor running while the onion VPN or the Tor
  browser still uses it.
- New app "Tor browser" (`tor-browser`, apps.json): `cyore-torbrowser` starts tor and runs Firefox ESR
  with its own profile (`/var/lib/cyore/torbrowser`) locked to the Tor SOCKS proxy with remote DNS,
  private browsing, fingerprinting resistance, no WebRTC, no prefetch, HTTPS-only. The normal browser
  and its profile are untouched. If tor is not installed it opens a local page that says so; the
  profile never falls back to a direct connection.
- Onion VPN: a built-in VPN profile `onion` (kind `tor`, always listed, cannot be imported over or
  removed). `cyore-vpn up` with it starts tor, waits for bootstrap 100 %, then sends all TCP of the
  tablet through the Tor TransPort and all DNS through the Tor DNSPort with legacy iptables `nat`
  REDIRECT; the `filter` chain rejects everything else (UDP, IPv6, ICMP) so nothing leaks. Tor's own
  traffic (owner `tor`), loopback, DHCP, the hotspot interface and the LAN (RFC 1918, so SSH keeps
  working) are exempt. Fail-closed: if tor dies, the block stays and the watcher restarts tor.
- `vpn {on, profile?}`: optional profile selected and started in one request (the shell's onion
  switch). `VpnKind` gains `tor`.
- Shell: Settings > VPN gets an "Onion routing (Tor)" switch in the Connection group; the profile
  picker shows the onion profile as "Onion (Tor)".

## Out of scope

The official Tor Browser bundle (no aarch64 musl build exists; this is Firefox ESR hardened for Tor and
is labelled so, not as the Tor Project's product), bridges / pluggable transports (obfs4,
snowflake), routing hotspot clients through Tor, per-app Tor, running a hidden service, UDP over Tor.

## Device risk

No partition writes, no flash, no kernel module, no reboot. Changes iptables (filter and nat) and
DNS while the onion VPN is on; `down` and every failure path remove both chains and restore the saved
routes and resolv.conf. LAN SSH replies stay exempt, so a wrong rule cannot cut the debugging session.
Kernel features used (`IP_NF_TARGET_REDIRECT`, `XT_MATCH_OWNER`, `IP_NF_NAT`, `IP6_NF_FILTER`) are in
the Android base config of this kernel tree but are not yet confirmed on the device: `up` checks each
rule and fails cleanly (reverting everything) when one is refused.

## Secrets impact

None: tor keeps its keys in `/var/lib/tor` (0700, owner `tor`); nothing secret is in argv, logs or
status. The Tor browser profile is private browsing only.

## Verification

Host: `scripts/check.sh` (shell tests for cyore-tor and the onion path of cyore-vpn with fake
iptables/tor, Rust unit tests for the onion profile, the `vpn` profile argument and the screen).
Tablet (SSH, no flashing):
- `apk add tor` (App store "Tor network"), deploy scripts and binaries.
- `cyore-tor start; cyore-tor status` reaches `bootstrap=100`.
- Tor browser: open the app; https://check.torproject.org says "Congratulations"; the normal browser
  still shows the real IP.
- Settings > VPN > Onion routing on: `curl -s https://check.torproject.org/api/ip` shows
  `"IsTor":true`; `curl http://<an .onion>` answers; `iptables-legacy -t nat -S` has `CYORE_TOR`;
  SSH from the LAN still works. Off: `iptables-legacy -S` and `-t nat -S` equal the pre-tunnel state,
  `ip route` is unchanged.

## Open questions

- Answered 2026-12-03: `REDIRECT`, `owner`, NAT and IPv6 filter/REJECT are all in the running kernel.
- Tor bootstrap time on this tablet's Wi-Fi (the `up` timeout is 90 s; the wait for bootstrap is 75 s).
