## 1. Host
- [x] 1.1 /etc/cyore/sysctl.conf and its application in cyore-init
- [x] 1.2 cyore-firewall + firewall.conf + boot hook; tests/shell/firewall.sh
- [x] 1.3 cyore-ctl subreap + test; cyore-init wraps core supervisor and session
- [x] 1.4 cyore-session nice -5
- [x] 1.5 `scripts/check.sh` passes

## 2. Device (no flashing)
- [x] 2.1 firewall on with a timed revert; SSH works; closed port unreachable from the LAN, open_tcp opens it
- [x] 2.2 sysctl values read back
- [x] 2.3 reboot: services up under subreap, zombie count stays low after Tor browser + onion VPN use
- [x] 2.4 UI processes at nice -5
