# Microphone capture for apps

## Why

Owner request 2026-12-08 ("continue" on the mic/camera plan): apps such as the Browser cannot use
the microphone. The capture PCM was never tested on the tablet, the mic mixer route did not match the
vendor driver (wrong order, headset mic on the wrong ADC), and PulseAudio had no capture source.

## What changes

- `cyore-audio jack <route> <mic>`: mic route from the vendor driver and the tablet's own
  `/vendor/etc/audio_device.xml` (built-in = DualMic: L AIN0, R AIN2; headset = AIN1 on both),
  ADCs off -> modes/source -> ADCs on -> preamps.
- `system.pa`: `module-pipe-source` `cyore_mic` ("Microphone", 44.1 kHz s16 stereo) as default source,
  set before clients connect.
- New `cyore-mic watch|feed|status`: feeds the FIFO from `hw:0,1` with `arecord` (the verified safe
  44.1 kHz / 1024 / 8192 parameters) only while a stream records from `cyore_mic`.
- `cyore-sound`: starts/stops/keeps the mic watcher; restarts the speaker bridge if its parec is not on
  `cyore.monitor`. `cyore-init` runs `cyore-sound keep` under `cyore-ctl subreap`.

## Out of scope

Echo cancellation, a mic switch/indicator in the UI, gain controls, camera (separate change).

## Device risk

No partitions. Capture parameters were run on the tablet repeatedly without a hang. Mixer changes are
capture-side only; the speaker route was read back after every apply.

## Secrets impact

None. Audio is only captured while an app records; nothing is stored by the system.

## Verification

Host: tests/shell/jack.sh (order from the driver), tests/shell/mic.sh (feeder only for cyore_mic
streams, stops and reaps). Tablet: speaker-tone loopback on AIN0 and AIN2; `parec -d cyore_mic` as the
non-root `browser` user records the tone (+57 dB at 440 Hz), feeder starts and stops with the stream,
no zombies over 60 s. Owner: a website mic test in the Browser.
