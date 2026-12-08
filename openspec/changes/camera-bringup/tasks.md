## 1. Probe (read-only)
- [x] 1.1 Device nodes, `/proc/driver/camera_info`, dmesg imgsensor/pvr lines, binder nodes (device test plan step 1, docs/plans/31-camera-acdk.md)

## 2. Factory ACDK test (owner OK needed: possible nvdata writes, display takeover)
- [x] 2.1 `/vendor/bin/factory` runs through linker64 + libwpdprops.so (verified 2026-11-10 with VNDK apex, binderfs + vndservicemanager, selinuxfs, fake atag,boot = 4); its GUI garbles the panel, so it is only a reference
- [ ] 2.2 (superseded by 4.x: the helper replaces the factory test)

## 3. ACDK helper + camera app
- [x] 3.1 Recover ACDK_CMD_* numbers and ACDK_PREVIEW_STRUCT / ACDK_CAPTURE_STRUCT from factory's call sites (docs/plans/31-camera-acdk.md, with addresses and confidence)
- [x] 3.2 `camacdk` (tools/camacdk, bionic aarch64, freestanding) and `cyore-camera` (start|stop|capture|preview|list|status), image install, host tests in tests/shell/run.sh
- [x] 3.3 Camera app (shell-internal screen, tile id `camera`), host checks pass; core `camera {start|shoot|stop}` runs `cyore-camera stream`, the shutter saves under /root/Pictures (2026-12-08; core + helper verified on the tablet for both sensors, the screen by tests and goldens: the tablet was PIN-locked)

## 4. Device bring-up of the helper (docs/plans/31-camera-acdk.md section 9)
- [x] 4.1 `cyore-camera start`: binderfs, vndservicemanager, selinuxfs, VNDK apex, props (2026-12-08)
- [x] 4.2 `cyore-camera list`: libacdk loads, main (gc08a3) and sub (sc200cs) open through `MDK_OpenBypass(4)` (mangled export, 2026-12-08)
- [x] 4.3 `cyore-camera capture main|sub`: real JPEGs (sub photo checked; main 3264x2448 decoded but the lens lay on the desk: re-check uncovered)
- [x] 4.4 `cyore-camera preview main /root/prv 5`: frames with OP type 1 (Eng mhal) once the props file fits the shim's 256 KiB; the dump is one new file per frame (`acdkPrv2_<w>x<h>_<n>.yuy2`), the helper keeps the newest (2026-12-08)
- [x] 4.5 Fix what the device shows: mangled MDK_OpenBypass, no /dev/hwbinder in the helper namespace (HIDL wait), OP type 1 for capture, test pattern off, NV shield; docs/31 section 10

## 5. Fallbacks
- [ ] 5.1 `uvcvideo.ko` for USB webcams (same build path as hci_vhci.ko)
- [ ] 5.2 Halium-style HAL experiment (hwservicemanager, gralloc, camerahalserver, lshal)
