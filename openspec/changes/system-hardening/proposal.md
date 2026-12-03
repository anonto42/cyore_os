# System hardening and optimisation

## Why

Owner request 2026-12-03: "plan about the code and security of codes on the tab running os, how much
optimization we can do here, do those". Measured on the tablet (192.168.0.110) the same day:

- `iptables -P INPUT ACCEPT` with no rules: SSH (key-only dropbear) answers on every interface, including
  mobile data and any public Wi-Fi; nothing stops a future listening service either.
- Kernel defaults: `accept_redirects=1`, `send_redirects=1`, `kptr_restrict=0`, `dmesg_restrict=0`,
  `protected_symlinks=0`, `protected_hardlinks=0`.
- 43-51 zombie processes: the ramdisk PID 1 (frozen `config/boot`) never reaps, so every orphan of ours
  (tor, Firefox helpers, `timeout`) stays a zombie until reboot.
- Apps and the UI run at the same priority; a busy app competes with Xvfb/fbmirror/cyore-shell.

Already done or decided (docs/plans/53): CPU profiles (one core + powersave with the screen off is by design),
40 ms wake gate, package manager. zram: not needed now (278 MB used of 3.8 GB).

## What changes

- `/etc/cyore/sysctl.conf` applied by `cyore-init` early: no ICMP redirects (v4/v6, accept and send),
  no source routing, `kptr_restrict=1`, `dmesg_restrict=1`, `protected_symlinks=1`, `protected_hardlinks=1`.
  `rp_filter` stays off (VPN, modem and hotspot have asymmetric paths).
- `cyore-firewall start|stop|status`: chains `CYORE_IN` (iptables-legacy) and `CYORE_IN6`, jumped first from
  INPUT. Accept: loopback, ESTABLISHED/RELATED, ICMP (v6: all ICMPv6, needed for neighbour discovery), DHCP
  client replies, the USB gadget links `usb0`/`rndis0` (cable rescue, physical access), hotspot clients on `ap0`
  for DHCP and DNS, SSH (tcp 22) from RFC 1918/link-local (v6: fe80::/10, fc00::/7), and ports listed in
  `/etc/cyore/firewall.conf` (`open_tcp=`, `open_udp=`); drop the rest. `enabled=0` turns it off. IPv6 is
  all-or-nothing: if a rule is refused, the v6 chain is removed rather than half-applied. Started by `cyore-init`.
- `cyore-ctl subreap -- CMD...`: becomes the child subreaper (`PR_SET_CHILD_SUBREAPER`), runs CMD, reaps every
  orphan that lands on it, forwards TERM/INT/HUP, exits with CMD's status. `cyore-init` wraps the core
  supervisor and the session with it.
- `cyore-session` renices itself to -5 so X, fbmirror, openbox and the shell outrank apps (apps are started by
  the core at nice 0).

## Out of scope

Running apps as a non-root user (docs/plans/53 track A; separate change `app-nonroot-execution`), the frozen
ramdisk's root telnet on `usb0`/`rndis0` (needs physical access; config/boot is frozen), SELinux/AppArmor,
outbound filtering, per-app cgroups.

## Device risk

No partitions, no flash, no kernel module. A wrong INPUT rule could cut SSH: SSH from the LAN and the USB link are
always accepted, `stop` removes everything, and the first deployment runs with a timed automatic `stop`. The
subreaper wraps boot services: if `cyore-ctl` is missing, `cyore-init` runs the services unwrapped. A reboot is
needed to verify the boot wiring; dropbear is started by the ramdisk, so SSH survives a broken session.

## Secrets impact

None.

## Verification

Host: `scripts/check.sh` (tests/shell/firewall.sh with fake iptables, cyore-ctl subreap test proving an orphan is
reparented to and reaped by the wrapper). Tablet: `cyore-firewall start`; SSH still works; `iptables-legacy -S
CYORE_IN`; from the LAN, a port opened with `nc -l` is not reachable, then reachable after `open_tcp=`;
`sysctl` values read back; after a reboot the zombie count stays near 0 after the Tor browser and onion VPN are
used and closed; `ps -o nice,comm` shows -5 for Xvfb/fbmirror/cyore-shell.
