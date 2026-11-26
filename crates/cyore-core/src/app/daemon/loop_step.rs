//! Main event loop, FIFO command ingestion, live input pumping, and `poll()` step.
use super::client::Client;
use super::{Daemon, CLIENT_STALL};
use cyore_hw::{battery::read_battery, gsensor::read_gsensor};
use cyore_proto::{parse_devd_line, LineDecoder};
use rustix::event::{poll, PollFd, PollFlags, Timespec};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

impl Daemon {
    fn handle_fifo(&mut self) {
        let Some(f) = self.fifo.as_mut() else { return };
        let mut buf = [0u8; 512];
        loop {
            match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => self.fifo_buf.extend_from_slice(&buf[..n]),
                Err(_) => break,
            }
        }
        while let Some(pos) = self.fifo_buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.fifo_buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line).trim().to_string();
            match parse_devd_line(&line) {
                Ok(Some(cmd)) => {
                    if let Err((_, m)) = self.execute(cmd) {
                        eprintln!("cyore-core: devd.cmd {line:?}: {m}");
                    }
                }
                Ok(None) if line == "reload" => self.reload_cfg(),
                Ok(None) => {}
                Err(e) => eprintln!("cyore-core: devd.cmd {line:?}: {e}"),
            }
        }
    }

    /// Feed real input and timers to the Brain and execute what it decides (live mode).
    fn pump_live(&mut self) {
        let now = self.now_ms();
        let shell_menu = self.shell_menu_active();
        self.brain.shell_keys = shell_menu;
        self.brain.menu_open = shell_menu || self.root.p("/run/cyore/powermenu-open").exists();
        let evs = match self.live.as_mut() {
            Some(l) => l.inputs.poll(&self.root),
            None => return,
        };
        if !evs.is_empty() {
            self.wake_display();
        }
        let mut fx = Vec::new();
        {
            // one X query per touch: shell windows and `touch: mouse` apps keep the mouse
            // behaviour, everything else gets the touchscreen gestures
            let xb = self.xb.as_ref();
            let apps = &self.apps;
            let mut probe = |x: i32, y: i32| match xb.and_then(|b| b.touch_hit(x, y).ok()) {
                Some(crate::xbridge::TouchHit::App(class)) => apps.touch_mode(&class),
                _ => crate::logic::gesture::Mode::Mouse,
            };
            for (role, ev) in evs {
                fx.extend(self.brain.on_event_probe(role, &ev, now, &mut probe));
            }
        }
        let root = self.root.clone();
        let mut g = || read_gsensor(&root);
        let mut b = || read_battery(&root);
        let mut la = || cyore_hw::sysfs::loadavg_1m(&root);
        fx.extend(self.brain.tick(now, &mut g, &mut b, &mut la));
        self.apply(fx, false);
        self.x_maintain();
    }

    /// One iteration: wait for I/O (bounded), then service everything that is ready.
    pub fn step(&mut self, max_wait: Duration) {
        enum Slot {
            Listener,
            Fifo,
            Client(usize),
            Input,
            Uevent,
        }
        let mut slots = Vec::new();
        let ready: Vec<(usize, bool, bool)>;
        let input_fds: Vec<_> = self
            .live
            .as_ref()
            .map(|l| l.inputs.poll_fds().collect())
            .unwrap_or_default();
        {
            let mut fds = Vec::new();
            fds.push(PollFd::new(&self.listener, PollFlags::IN));
            slots.push(Slot::Listener);
            if let Some(f) = &self.fifo {
                fds.push(PollFd::new(f, PollFlags::IN));
                slots.push(Slot::Fifo);
            }
            if let Some(u) = &self.uevent {
                fds.push(PollFd::new(u.fd(), PollFlags::IN));
                slots.push(Slot::Uevent);
            }
            for fd in &input_fds {
                fds.push(PollFd::new(fd, PollFlags::IN));
                slots.push(Slot::Input);
            }
            for (i, c) in self.clients.iter().enumerate() {
                let mut fl = PollFlags::IN;
                if !c.out.is_empty() {
                    fl |= PollFlags::OUT;
                }
                fds.push(PollFd::new(&c.stream, fl));
                slots.push(Slot::Client(i));
            }
            let ms = max_wait.as_millis().min(1000) as i64;
            let t = Timespec {
                tv_sec: ms / 1000,
                tv_nsec: (ms % 1000) * 1_000_000,
            };
            let _ = poll(&mut fds, Some(&t));
            ready = fds
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let r = f.revents();
                    (
                        i,
                        r.intersects(PollFlags::IN | PollFlags::HUP | PollFlags::ERR),
                        r.contains(PollFlags::OUT),
                    )
                })
                .collect();
        }
        let mut did = false;
        for (i, readable, writable) in ready {
            match slots[i] {
                Slot::Listener if readable => {
                    while let Ok((s, _)) = self.listener.accept() {
                        let _ = s.set_nonblocking(true);
                        self.clients.push(Client {
                            stream: s,
                            dec: LineDecoder::new(),
                            hello: false,
                            topics: vec![],
                            out: vec![],
                            stalled_since: None,
                            dead: false,
                            sync_pending: false,
                        });
                    }
                }
                Slot::Fifo if readable => {
                    self.handle_fifo();
                    did = true;
                }
                Slot::Uevent if readable => {
                    self.handle_uevent();
                    did = true;
                }
                Slot::Client(ci) => {
                    if writable {
                        self.clients[ci].flush();
                    }
                    if readable {
                        let mut buf = [0u8; 4096];
                        let mut lines = Vec::new();
                        loop {
                            match self.clients[ci].stream.read(&mut buf) {
                                Ok(0) => {
                                    self.clients[ci].dead = true;
                                    break;
                                }
                                Ok(n) => match self.clients[ci].dec.feed(&buf[..n]) {
                                    Ok(l) => lines.extend(l),
                                    Err(_) => {
                                        self.clients[ci].dead = true;
                                        break;
                                    }
                                },
                                Err(_) => break,
                            }
                        }
                        for l in lines {
                            self.handle_line(ci, &l);
                            did = true;
                        }
                    }
                }
                _ => {}
            }
        }
        // drop dead or stalled clients (a client that does not read for 5 s is disconnected)
        let now = Instant::now();
        self.clients.retain(|c| {
            !c.dead
                && c.stalled_since
                    .is_none_or(|t| now.duration_since(t) < CLIENT_STALL)
        });
        self.tick_subsystems(did);
    }

    fn handle_uevent(&mut self) {
        let Some(u) = self.uevent.as_ref() else {
            return;
        };
        let mut packets = Vec::new();
        let mut buf = [0u8; 4096];
        for _ in 0..16 {
            match u.read_packet(&mut buf) {
                Ok(n) if n > 0 => packets.push(buf[..n].to_vec()),
                _ => break,
            }
        }
        for pkt in packets {
            if let Some(ev) = crate::domain::logic::hotplug::Uevent::parse(&pkt) {
                let acts = self.hotplug.on_uevent(&ev);
                for act in acts {
                    self.apply_hotplug(act);
                }
            }
        }
    }

    fn apply_hotplug(&mut self, act: crate::domain::logic::hotplug::HotplugAct) {
        use crate::domain::logic::hotplug::HotplugAct;
        match act {
            HotplugAct::InputsRediscover => {
                if let Some(live) = self.live.as_mut() {
                    live.inputs.discover(&self.root);
                }
            }
            HotplugAct::BatteryProbe => {
                self.next_battery = Instant::now();
                self.next_soc = Instant::now();
            }
            HotplugAct::DriverUp {
                id,
                cmd,
                timeout_ms,
            } => {
                eprintln!("cyore-core: hotplug {id} up: {cmd}");
                self.run_hotplug_cmd(&cmd, timeout_ms);
            }
            HotplugAct::DriverDown {
                id,
                cmd,
                timeout_ms,
            } => {
                eprintln!("cyore-core: hotplug {id} down: {cmd}");
                self.run_hotplug_cmd(&cmd, timeout_ms);
            }
        }
    }

    /// Run a driver `up`/`down` command (built from `drivers.toml` plus a kernel uevent field)
    /// as its own argv, bounded by `timeout_ms`, never through a shell: the command's tokens are
    /// device-influenced text and must never be re-parsed as shell syntax.
    fn run_hotplug_cmd(&self, cmd: &str, timeout_ms: u64) {
        let secs = timeout_ms.div_ceil(1000).to_string();
        let mut args: Vec<&str> = vec![&secs];
        args.extend(cmd.split_whitespace());
        self.spawn_simple("timeout", &args);
    }

    pub fn run(&mut self, stop: &AtomicBool) {
        while !stop.load(Ordering::Relaxed) {
            if let Some(sh) = self.shadow.as_mut() {
                sh.pump(&self.root);
                self.step(Duration::from_millis(40));
            } else if self.live.is_some() {
                self.pump_live();
                let cap = if self.real_root() { 1000 } else { 40 };
                let now = self.now_ms();
                let wait = self.brain.poll_interval_ms(now).clamp(10, cap);
                self.step(Duration::from_millis(wait));
            } else {
                self.step(Duration::from_millis(200));
            }
        }
        if let Some(mut b) = self.xb.take() {
            b.release_if_down();
        }
        let _ = std::fs::remove_file(&self.sock_path);
    }
}
