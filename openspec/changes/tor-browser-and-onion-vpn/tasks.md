## 1. Host
- [x] 1.1 `tor` in the image packages, `tor` user in build_rootfs.sh, App store entry "Tor network"
- [x] 1.2 `/etc/tor/torrc`, `cyore-tor`, `cyore-torbrowser` and the Tor browser profile prefs
- [x] 1.3 `cyore-vpn` onion profile: transparent proxy, fail-closed filter, clean teardown
- [x] 1.4 Proto `VpnKind::Tor`, `vpn {on, profile?}`; core built-in `onion` profile; CONTRACTS.md
- [x] 1.5 Shell: "Onion routing (Tor)" switch and labels in Settings > VPN
- [x] 1.6 Shell tests (tests/shell/tor.sh), Rust tests; `scripts/check.sh` passes

## 2. Device (needs the tablet; no flashing)
- [x] 2.1 Kernel: REDIRECT and owner match present (`zcat /proc/config.gz`): all present 2026-12-03
- [x] 2.2 `apk add tor`, deploy; `cyore-tor ready` reached bootstrap=100 in ~10 s (2026-12-03, after running tor
      without RunAsDaemon: the ramdisk `mdev -s` loop keeps /dev/null 0660)
- [x] 2.3 Tor browser: window title "Congratulations. This browser is configured to use Tor.", core maps it to app
      `tor-browser`; normal browser/direct curl still the home IP
- [x] 2.4 Onion VPN on: plain curl `IsTor:true`, .onion reached (DuckDuckGo onion 301 via the 10.192/10 automap; curl
      itself refuses .onion names, RFC 7686), LAN SSH works, tor killed -> blocked then restarted in ~2 s;
      off: filter, nat, routes, resolv.conf identical to before (after the routes_restore trailing-space fix)
