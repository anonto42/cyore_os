//! Pure uevent parser and driver matching logic (docs/plans/52 Part 2 A, hotplug-drivers).
//! Parses Linux kernel kobject uevents and matches them against driver rules.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uevent {
    pub action: String,
    pub devpath: String,
    pub subsystem: String,
    pub devname: Option<String>,
    pub devtype: Option<String>,
    pub product: Option<String>,
    pub seqnum: Option<u64>,
    pub properties: Vec<(String, String)>,
}

impl Uevent {
    /// Parse null-separated strings from a kernel kobject uevent netlink payload.
    pub fn parse(buf: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(buf).ok()?;
        let mut parts = text.split('\0').filter(|s| !s.is_empty());
        let first = parts.next()?;

        let mut action = String::new();
        let mut devpath = String::new();
        if let Some((act, path)) = first.split_once('@') {
            action = act.to_string();
            devpath = path.to_string();
        }

        let mut subsystem = String::new();
        let mut devname = None;
        let mut devtype = None;
        let mut product = None;
        let mut seqnum = None;
        let mut properties = Vec::new();

        for kv in parts {
            let Some((k, v)) = kv.split_once('=') else {
                continue;
            };
            match k {
                "ACTION" if action.is_empty() => action = v.to_string(),
                "DEVPATH" if devpath.is_empty() => devpath = v.to_string(),
                "SUBSYSTEM" => subsystem = v.to_string(),
                "DEVNAME" => devname = Some(v.to_string()),
                "DEVTYPE" => devtype = Some(v.to_string()),
                "PRODUCT" => product = Some(v.to_string()),
                "SEQNUM" => seqnum = v.parse().ok(),
                _ => {}
            }
            properties.push((k.to_string(), v.to_string()));
        }

        if action.is_empty() || subsystem.is_empty() {
            return None;
        }

        Some(Self {
            action,
            devpath,
            subsystem,
            devname,
            devtype,
            product,
            seqnum,
            properties,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverRule {
    pub id: String,
    pub subsystem: String,
    pub devname_prefix: Vec<String>,
    pub usb_id: Option<String>,
    pub up: String,
    pub down: String,
    pub timeout_ms: u64,
}

impl DriverRule {
    pub fn matches(&self, uevent: &Uevent) -> bool {
        if self.subsystem != uevent.subsystem {
            return false;
        }
        if let Some(ref target_usb) = self.usb_id {
            let Some((target_vid, target_pid)) = target_usb.split_once(':') else {
                return false;
            };
            let mut matches_usb = false;
            if let Some(ref prod) = uevent.product {
                let parts: Vec<&str> = prod.split('/').collect();
                if parts.len() >= 2
                    && parts[0].eq_ignore_ascii_case(target_vid)
                    && parts[1].eq_ignore_ascii_case(target_pid)
                {
                    matches_usb = true;
                }
            }
            if !matches_usb {
                let vid = uevent
                    .properties
                    .iter()
                    .find(|(k, _)| k == "ID_VENDOR_ID")
                    .map(|(_, v)| v.as_str());
                let pid = uevent
                    .properties
                    .iter()
                    .find(|(k, _)| k == "ID_MODEL_ID")
                    .map(|(_, v)| v.as_str());
                if let (Some(v), Some(p)) = (vid, pid) {
                    if v.eq_ignore_ascii_case(target_vid) && p.eq_ignore_ascii_case(target_pid) {
                        matches_usb = true;
                    }
                }
            }
            if !matches_usb {
                return false;
            }
        }
        if !self.devname_prefix.is_empty() {
            let Some(ref devname) = uevent.devname else {
                return false;
            };
            let leaf = devname.rsplit('/').next().unwrap_or(devname);
            if !self
                .devname_prefix
                .iter()
                .any(|prefix| leaf.starts_with(prefix))
            {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriverTable {
    pub rules: Vec<DriverRule>,
}

impl DriverTable {
    pub fn parse_toml(content: &str) -> Self {
        let mut rules = Vec::new();
        let mut cur_id: Option<String> = None;
        let mut cur_subsystem = String::new();
        let mut cur_prefixes = Vec::new();
        let mut cur_usb_id = None;
        let mut cur_up = String::new();
        let mut cur_down = String::new();
        let mut cur_timeout = 5000;

        let flush = |id: &mut Option<String>,
                     subsystem: &mut String,
                     prefixes: &mut Vec<String>,
                     usb_id: &mut Option<String>,
                     up: &mut String,
                     down: &mut String,
                     timeout: &mut u64,
                     out: &mut Vec<DriverRule>| {
            // Always clear every accumulator, whether or not a rule is pushed below: a section
            // with no (or an empty) `subsystem` is dropped, but its other fields must never leak
            // into whichever `[driver.*]` section parses next.
            let name = id.take();
            let subsystem = std::mem::take(subsystem);
            let prefixes = std::mem::take(prefixes);
            let usb_id = usb_id.take();
            let up = std::mem::take(up);
            let down = std::mem::take(down);
            let timeout_ms = std::mem::replace(timeout, 5000);
            if let Some(name) = name {
                if !subsystem.is_empty() {
                    out.push(DriverRule {
                        id: name,
                        subsystem,
                        devname_prefix: prefixes,
                        usb_id,
                        up,
                        down,
                        timeout_ms,
                    });
                }
            }
        };

        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                let sec = sec.trim();
                if let Some(name) = sec.strip_prefix("driver.") {
                    flush(
                        &mut cur_id,
                        &mut cur_subsystem,
                        &mut cur_prefixes,
                        &mut cur_usb_id,
                        &mut cur_up,
                        &mut cur_down,
                        &mut cur_timeout,
                        &mut rules,
                    );
                    cur_id = Some(name.trim().to_string());
                }
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim().trim_matches('"').trim_matches('\'');
            match k {
                "subsystem" => cur_subsystem = v.to_string(),
                "devname_prefix" => {
                    cur_prefixes = v
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                "usb_id" => cur_usb_id = Some(v.to_string()),
                "up" => cur_up = v.to_string(),
                "down" => cur_down = v.to_string(),
                "timeout_ms" => cur_timeout = v.parse().unwrap_or(5000),
                _ => {}
            }
        }
        flush(
            &mut cur_id,
            &mut cur_subsystem,
            &mut cur_prefixes,
            &mut cur_usb_id,
            &mut cur_up,
            &mut cur_down,
            &mut cur_timeout,
            &mut rules,
        );
        Self { rules }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugAct {
    DriverUp {
        id: String,
        cmd: String,
        timeout_ms: u64,
    },
    DriverDown {
        id: String,
        cmd: String,
        timeout_ms: u64,
    },
    InputsRediscover,
    BatteryProbe,
}

#[derive(Debug, Clone, Default)]
pub struct HotplugLogic {
    pub table: DriverTable,
}

impl HotplugLogic {
    pub fn new(table: DriverTable) -> Self {
        Self { table }
    }

    pub fn on_uevent(&self, ev: &Uevent) -> Vec<HotplugAct> {
        let mut out = Vec::new();
        match ev.action.as_str() {
            "add" => {
                if ev.subsystem == "input" {
                    out.push(HotplugAct::InputsRediscover);
                }
                if ev.subsystem == "power_supply" {
                    out.push(HotplugAct::BatteryProbe);
                }
                for r in &self.table.rules {
                    if r.matches(ev) && !r.up.is_empty() {
                        let cmd = Self::format_cmd(&r.up, ev);
                        out.push(HotplugAct::DriverUp {
                            id: r.id.clone(),
                            cmd,
                            timeout_ms: r.timeout_ms,
                        });
                    }
                }
            }
            "remove" => {
                if ev.subsystem == "power_supply" {
                    out.push(HotplugAct::BatteryProbe);
                }
                for r in &self.table.rules {
                    if r.matches(ev) && !r.down.is_empty() {
                        let cmd = Self::format_cmd(&r.down, ev);
                        out.push(HotplugAct::DriverDown {
                            id: r.id.clone(),
                            cmd,
                            timeout_ms: r.timeout_ms,
                        });
                    }
                }
            }
            "change" if ev.subsystem == "power_supply" => {
                out.push(HotplugAct::BatteryProbe);
            }
            _ => {}
        }
        out
    }

    fn format_cmd(template: &str, ev: &Uevent) -> String {
        let dev = ev.devname.as_deref().unwrap_or(&ev.devpath);
        let dev_leaf = dev.rsplit('/').next().unwrap_or(dev);
        template
            .replace("{dev}", dev_leaf)
            .replace("{devpath}", &ev.devpath)
    }
}

#[cfg(test)]
mod tests;
