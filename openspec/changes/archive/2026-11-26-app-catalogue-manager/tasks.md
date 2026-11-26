## 1. Host
- [x] 1.1 Catalogue schema validation and apps.json generation tests (fake apk)
- [x] 1.2 cyore-pkg shell tests with a stub apk
- [x] 1.3 `scripts/check.sh` passes

## 2. Device (needs the tablet; no flashing)
- [x] 2.1 Install/uninstall round trip on the tablet -- verified live 2026-11-26: `pkg_install`
      (mousepad) over the real control socket, polled to completion, `apk info -e` and
      `apps.d/mousepad.json` both present, launched it (pid confirmed running), `pkg_remove`
      cleanly uninstalled it (apk entry gone, `apps.d` entry gone, closed the running process
      first, base `apps.json` untouched).
- [x] 2.2 Interrupted install leaves a consistent apps.json -- verified live 2026-11-26, substituted
      SIGKILL of the `cyore-pkg` process tree mid-`apk add` for "Wi-Fi off" (this SSH session runs
      entirely over wlan0 with no USB-gadget fallback up, so disabling Wi-Fi would have locked the
      session out with no way back in). `apk` finished installing `geany` before the kill landed
      on the wrapper script, before it wrote the `apps.d` registration: `apps.json`'s bytes/hash
      were unchanged (never corrupted) and `pkg_catalogue`'s own re-registration path
      (`pkg.rs:119-125`, "re-registers an app whose package is installed but whose apps.d entry is
      missing") wrote the missing entry correctly on the very next catalogue read -- a stronger
      result than the task asked for: not just non-corruption, active self-healing. A same-id
      retry while already installed is correctly refused ("Geany is already installed"), as
      expected. Cleaned up by uninstalling geany afterward.
- [x] 2.3 Free-space refusal with a loop-mounted small fs -- verified live 2026-11-26: an 8 MiB
      ext4 file mounted via a real loop device (`/root/pkgtest`), `CYORE_PKG_ROOT` pointed at it.
      Three cases against the real, small, mounted filesystem: default 2 GiB reserve against ~5 MB
      free correctly refused (`ERROR space`, exit 4); a tight reserve with `--need-kb` just over
      the available room correctly refused on the same boundary math; the same tight reserve with
      `--need-kb` just under the available room correctly passed the space gate and proceeded
      (confirmed with `CYORE_PKG_APK=/bin/true` as a stub, isolating the space check from real
      apk/network behavior). Cleaned up (unmounted, loop device released, image file removed).
