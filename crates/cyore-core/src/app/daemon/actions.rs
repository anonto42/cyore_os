//! Brain effect execution, key-gesture actions, and display wake for `Daemon`.

use crate::brain::Effect;
use crate::logic::{cpu, key_gestures::Action, touch_map as tm};
use cyore_hw::sysfs;
use cyore_proto::{encode_line, parse_devd_line, Event, KeyboardMode, ShellInput, Topic};
use std::io::Write;
use std::time::Instant;

use super::{Daemon, SHELL_MENU_MAX_MS};

impl Daemon {
    /// A shell client has subscribed to the `input` topic.
    pub(super) fn shell_listening(&self) -> bool {
        self.clients
            .iter()
            .any(|c| c.hello && c.topics.contains(&Topic::Input))
    }

    /// The shell's power menu is open (it told us, or we opened it, and it is not stale).
    pub(super) fn shell_menu_active(&self) -> bool {
        self.shell_menu_until.is_some_and(|t| self.now_ms() < t) && self.shell_listening()
    }

    pub(super) fn publish_input(&mut self, k: ShellInput) {
        let ev = encode_line(&Event::new(
            "input",
            serde_json::to_value(k).unwrap_or_default(),
        ));
        for c in &mut self.clients {
            if c.hello && c.topics.contains(&Topic::Input) {
                c.queue(ev.clone());
            }
        }
    }

    /// Long power press / `powermenu` key action: the shell draws the menu when it listens for
    /// hardware keys, otherwise the Tk fallback runs.
    fn open_power_menu(&mut self) {
        if self.shell_listening() {
            self.shell_menu_until = Some(self.now_ms() + SHELL_MENU_MAX_MS);
            self.publish_input(ShellInput::PowerMenuOpen);
        } else {
            self.spawn_simple("cyore-powermenu.py", &[]);
        }
    }

    fn run_action(&mut self, a: Action) {
        // a locked tablet takes no key shortcut that reaches an app or the shell
        if self.lock.locked()
            && matches!(
                a,
                Action::Key(_)
                    | Action::Launch(_)
                    | Action::Run(_)
                    | Action::Home
                    | Action::Keyboard
                    | Action::PowerMenu
                    | Action::Screenshot
            )
        {
            return;
        }
        match a {
            Action::None => {}
            Action::Key(spec) => {
                self.x_try(|b| b.send_key(&spec));
            }
            Action::Ctl(line) => match parse_devd_line(&line) {
                Ok(Some(cmd)) => {
                    let device_live = self.live.as_ref().is_some_and(|l| l.device);
                    if device_live {
                        if let Err((_, m)) = self.execute(cmd) {
                            eprintln!("cyore-core: ctl:{line}: {m}");
                        }
                    } else if let Err(e) = std::fs::OpenOptions::new()
                        .write(true)
                        .open(self.root.p("/run/cyore/devd.cmd"))
                        .and_then(|mut f| writeln!(f, "{line}"))
                    {
                        eprintln!("cyore-core: devd.cmd not reachable: {e}");
                    }
                }
                Ok(None) => self.reload_cfg(),
                Err(e) => eprintln!("cyore-core: bad ctl action {line:?}: {e}"),
            },
            Action::Launch(id) => match self.launch(&id, None) {
                Ok(how) => eprintln!("cyore-core: launch {id}: {how}"),
                Err((_, m)) => eprintln!("cyore-core: launch {id}: {m}"),
            },
            Action::Run(c) => eprintln!("cyore-core: run:{c} rejected (use launch:<app-id>)"),
            Action::Home => {
                self.x_try(|b| b.focus_title("Cyore Home"));
                if self.keyboard_shown {
                    self.keyboard(KeyboardMode::Hide);
                }
            }
            Action::Back => {
                self.x_try(|b| b.back());
            }
            Action::Keyboard => {
                self.keyboard(KeyboardMode::Toggle);
            }
            Action::PowerMenu => self.open_power_menu(),
            Action::Screenshot => {
                if let Err((_, m)) = self.screenshot() {
                    eprintln!("cyore-core: {m}");
                }
            }
            Action::Volume(v) => {
                let now = Instant::now();
                let a = self.volume.delta(v, now);
                self.publish_audio("key", a);
            }
            Action::Unknown(s) => eprintln!("cyore-core: unknown key action {s:?}"),
        }
    }

    /// Execute effects. `forced` = explicit client request (always applied); otherwise only the
    /// subsystems this core runs live.
    pub(super) fn apply(&mut self, effects: Vec<Effect>, forced: bool) {
        let (dev, inp) = match &self.live {
            Some(l) => (l.device, l.input),
            None => (false, false),
        };
        for e in effects {
            if !forced && ((e.is_device() && !dev) || (!e.is_device() && !inp)) {
                continue;
            }
            match e {
                Effect::Backlight(v) => {
                    if let Err(err) = sysfs::write_backlight(&self.root, v) {
                        eprintln!("cyore-core: backlight write failed: {err}");
                    }
                    // the CPU profile (Effect::CpuProfile, always pushed alongside a screen-state
                    // change) owns the governor now; this used to set it directly from brightness
                }
                Effect::Orientation(o) => {
                    if let Err(err) =
                        std::fs::write(self.root.p("/run/cyore/orientation"), o.to_string())
                    {
                        eprintln!("cyore-core: orientation write failed: {err}");
                    }
                }
                Effect::Struts(o) => {
                    self.x_try(|b| b.set_struts(o));
                    // tile again for the new orientation
                    self.layout_at = Instant::now();
                }
                Effect::KeyboardDock(o) => {
                    self.x_try(|b| b.dock_keyboard(o).map(|_| ()));
                }
                Effect::PowerMenuOpen if self.lock.locked() => {}
                Effect::PowerMenuOpen => self.open_power_menu(),
                Effect::LockNow => {
                    self.lock.lock_now();
                }
                Effect::PowerMenuActivate => {
                    if self.shell_menu_active() {
                        self.publish_input(ShellInput::PowerShort);
                    } else {
                        self.x_try(|b| b.send_key("Return"));
                    }
                }
                Effect::ShellKey(k) => self.publish_input(k),
                Effect::Cover(c) => {
                    eprintln!("cyore-core: cover {}", if c { "closed" } else { "open" })
                }
                Effect::LowBattery(l) => eprintln!("cyore-core: low battery flag -> {l}"),
                Effect::CriticalPoweroff(mv) => {
                    eprintln!("cyore-core: CRITICAL battery {mv} mV: safe power-off");
                    self.halt("poweroff");
                }
                Effect::EmptyPoweroff(pct) => {
                    eprintln!("cyore-core: battery empty ({pct}%): safe power-off");
                    self.halt("poweroff");
                }
                Effect::HeadsetPlug(plugged) => {
                    self.jack.on_headset_event(plugged, Instant::now());
                }
                Effect::CpuProfile(p) => self.apply_cpu_profile(p),
                Effect::Sleep(entering) => self.apply_sleep(entering),
                Effect::Pointer(tm::Act::Move(x, y)) => {
                    self.x_try(|b| b.pointer_move(x, y));
                }
                Effect::Pointer(tm::Act::Press) => {
                    self.x_try(|b| b.button(true));
                }
                Effect::Pointer(tm::Act::Release) => {
                    self.x_try(|b| b.button(false));
                }
                Effect::Pointer(tm::Act::Pair(..)) => {}
                Effect::Button(n, d) => {
                    self.x_try(|b| b.button_n(n, d));
                }
                Effect::Wheel { button, ctrl } => {
                    self.x_try(|b| b.wheel(button, ctrl));
                }
                Effect::Action(a) => self.run_action(a),
            }
        }
    }

    /// Poke fbmirror through its FIFO so it leaves its idle polling at once and the reaction to a
    /// touch reaches the panel without the idle delay. Never blocks: non-blocking open/write, every
    /// error (no fbmirror, FIFO full) is ignored.
    pub(super) fn wake_display(&self) {
        use rustix::fs::{Mode, OFlags};
        if let Ok(fd) = rustix::fs::open(
            self.root.p("/run/cyore/fbwake"),
            OFlags::WRONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            let _ = rustix::io::write(&fd, &[1u8]);
        }
    }

    /// Apply a CPU profile: bring the wanted cores online before taking any offline (never a
    /// moment with fewer online cores than either state alone would have), cap or restore the
    /// little cluster's frequency, then set the governor. Every write is best-effort and read back;
    /// a core or a cap that did not take is logged, never retried in a way that could block.
    /// cpu0 is never offlined here either: `write_cpu_online` itself already refuses it.
    pub(super) fn apply_cpu_profile(&self, profile: cpu::Profile) {
        let policies = sysfs::cpu_policies(&self.root);
        if policies.is_empty() {
            return; // no cpufreq support on this kernel/root: nothing to do, never guessed
        }
        let d = cpu::desired(profile, &policies, self.brain.cpu.idle_max_khz());
        for cpu in &d.online {
            match sysfs::write_cpu_online(&self.root, *cpu, true) {
                // cpu0 is always in `d.online` (the boot cpu is never offlined) and
                // `write_cpu_online` refuses it unconditionally: not a failure to log.
                Err(_) if *cpu == 0 => {}
                Err(e) => eprintln!("cyore-core: cpu{cpu} online write failed: {e}"),
                Ok(()) if sysfs::read_cpu_online(&self.root, *cpu) != Some(true) => {
                    eprintln!("cyore-core: cpu{cpu} did not come online");
                }
                Ok(()) => {}
            }
        }
        for cpu in &d.offline {
            match sysfs::write_cpu_online(&self.root, *cpu, false) {
                Err(e) => eprintln!("cyore-core: cpu{cpu} offline write failed: {e}"),
                Ok(()) if sysfs::read_cpu_online(&self.root, *cpu) != Some(false) => {
                    eprintln!("cyore-core: cpu{cpu} did not go offline");
                }
                Ok(()) => {}
            }
        }
        if let Some((policy, khz)) = &d.cap {
            if sysfs::write_policy_max_khz(&self.root, policy, *khz).is_err() {
                eprintln!("cyore-core: {policy} frequency cap to {khz} kHz failed");
            }
        }
        for policy in &d.uncap {
            if let Some(max) = policies
                .iter()
                .find(|p| &p.name == policy)
                .and_then(|p| p.max_khz)
            {
                let _ = sysfs::write_policy_max_khz(&self.root, policy, max);
            }
        }
        sysfs::write_cpufreq_governor(&self.root, d.governor);
    }

    /// A short power-key press entering or leaving Sleep (owner request 2026-11-26). The screen
    /// itself and the CPU profile are already on their way via the other effects this same press
    /// produced; this just freezes or thaws the session. Fire-and-forget (`spawn_simple`), the
    /// same way the jack route is applied: `cyore-sleep` is quick and bounded, and nothing here
    /// currently shows the owner whether it is frozen (a status/UI follow-up).
    ///
    /// Fallback exceptions (see proposal.md): music playing, keep-awake-while-charging, the
    /// hotspot, and an active call. Any of these falls back to the plain Screen off the Backlight
    /// effect already applied, by simply not also running `cyore-sleep enter`.
    pub(super) fn apply_sleep(&mut self, entering: bool) {
        if !entering {
            self.spawn_simple("cyore-sleep", &["wake"]);
            return;
        }
        if self.hotspot.status().state == cyore_proto::HotspotState::On {
            eprintln!("cyore-core: sleep skipped (hotspot is on): screen off only");
            return;
        }
        let call = self.modem.phone().status(Instant::now()).call;
        if !matches!(
            call,
            cyore_proto::CallState::Idle | cyore_proto::CallState::Ended
        ) {
            eprintln!("cyore-core: sleep skipped (a call is active): screen off only");
            return;
        }
        if self.volume.is_playing() {
            eprintln!("cyore-core: sleep skipped (music is playing): screen off only");
            return;
        }
        let raw = cyore_hw::battery::read_battery(&self.root);
        if self.brain.batt_cfg.stay_awake_while_charging && raw.charger_online {
            eprintln!(
                "cyore-core: sleep skipped (keep awake while charging is on): screen off only"
            );
            return;
        }
        let mut args: Vec<String> = vec!["enter".into()];
        args.extend(self.apps.running_pids().iter().map(u32::to_string));
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        self.spawn_simple("cyore-sleep", &refs);
    }
}
