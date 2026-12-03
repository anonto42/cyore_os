## 1. Host
- [x] 1.1 `cyore-ctl runas` with unit tests (lookup, refusals)
- [x] 1.2 users `browser`/`torbrowser` in build_rootfs.sh; `cyore-appuser ensure`
- [x] 1.3 `cyore-browser`; apps.json, catalogue desktop + `cyore-browser.desktop`, core map open
- [x] 1.4 `cyore-torbrowser` runs Firefox via runas
- [x] 1.5 tests/shell/appuser.sh, tests/shell/tor.sh
- [x] 1.7 world-usable /dev nodes as read-only binds (cyore-init)
- [x] 1.8 Tor browser close: signal forwarded, cleanup after Firefox quits; cyore-tor stop keeps a newer pid file
- [x] 1.9 app uids 61000/61001 (not Android's 1000/1001); runas floor 10000; migration in cyore-appuser
- [x] 1.6 `scripts/check.sh` passes

## 2. Device (no flashing)
- [x] 2.1 Browser: Firefox processes run as uid 61000; old profile present; page loads; sound plays
- [x] 2.2 Download lands in /home/browser/Downloads and shows in Files via /root/Downloads/Browser
- [x] 2.3 Browser user cannot read /root or write /etc
- [x] 2.4 Tor browser: Firefox as uid 61001, check page says Tor; tor stops after closing
