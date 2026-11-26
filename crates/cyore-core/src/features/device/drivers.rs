//! Driver configuration loader for hotplug matching (docs/plans/52 Part 2 A).
use crate::domain::logic::hotplug::DriverTable;
use cyore_hw::Root;

pub struct DriversConfig;

impl DriversConfig {
    pub fn load(root: &Root) -> DriverTable {
        let explicit = root.p("/etc/cyore/drivers.toml");
        if let Ok(c) = std::fs::read_to_string(&explicit) {
            return DriverTable::parse_toml(&c);
        }
        let platform = root.p("platforms/walton/walpad-8g/drivers.toml");
        if let Ok(c) = std::fs::read_to_string(&platform) {
            return DriverTable::parse_toml(&c);
        }
        DriverTable::parse_toml(include_str!(
            "../../../../../platforms/walton/walpad-8g/drivers.toml"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_builtin_fallback_table() {
        let root = Root::new("");
        let table = DriversConfig::load(&root);
        assert!(!table.rules.is_empty());
        assert!(table.rules.iter().any(|r| r.id == "storage"));
        assert!(table.rules.iter().any(|r| r.id == "zt9101"));
    }
}
