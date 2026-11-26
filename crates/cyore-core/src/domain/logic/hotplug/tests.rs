use super::*;

#[test]
fn parse_block_add_uevent() {
    let payload = b"add@/devices/platform/soc/11230000.mmc/mmc_host/mmc1/mmc1:0001/block/mmcblk1/mmcblk1p1\0ACTION=add\0DEVPATH=/devices/platform/soc/11230000.mmc/mmc_host/mmc1/mmc1:0001/block/mmcblk1/mmcblk1p1\0SUBSYSTEM=block\0DEVNAME=mmcblk1p1\0DEVTYPE=partition\0SEQNUM=1024\0";
    let ev = Uevent::parse(payload).expect("should parse");
    assert_eq!(ev.action, "add");
    assert_eq!(ev.subsystem, "block");
    assert_eq!(ev.devname.as_deref(), Some("mmcblk1p1"));
    assert_eq!(ev.devtype.as_deref(), Some("partition"));
    assert_eq!(ev.seqnum, Some(1024));
}

#[test]
fn parse_usb_add_uevent() {
    let payload = b"add@/devices/platform/soc/11200000.usb/musb-hdrc/usb1/1-1\0ACTION=add\0DEVPATH=/devices/platform/soc/11200000.usb/musb-hdrc/usb1/1-1\0SUBSYSTEM=usb\0DEVNAME=bus/usb/001/002\0DEVTYPE=usb_device\0PRODUCT=2310/1a2b/100\0";
    let ev = Uevent::parse(payload).expect("should parse");
    assert_eq!(ev.action, "add");
    assert_eq!(ev.subsystem, "usb");
    assert_eq!(ev.product.as_deref(), Some("2310/1a2b/100"));
}

#[test]
fn parse_power_supply_change_uevent() {
    let payload = b"change@/devices/platform/soc/mtk-pmic/power_supply/battery\0ACTION=change\0DEVPATH=/devices/platform/soc/mtk-pmic/power_supply/battery\0SUBSYSTEM=power_supply\0POWER_SUPPLY_NAME=battery\0";
    let ev = Uevent::parse(payload).expect("should parse");
    assert_eq!(ev.action, "change");
    assert_eq!(ev.subsystem, "power_supply");
}

#[test]
fn parse_driver_table_toml() {
    let toml = r#"
# Sample driver config
[driver.storage]
subsystem = "block"
devname_prefix = "sd,mmcblk1"
up = "cyore-storage mount {dev}"
down = "cyore-storage unmount {dev}"
timeout_ms = 4000

[driver.zt9101]
subsystem = "usb"
usb_id = "2310:1a2b"
up = "cyore-usbmode up"
down = "cyore-usbmode down"
"#;
    let table = DriverTable::parse_toml(toml);
    assert_eq!(table.rules.len(), 2);
    assert_eq!(table.rules[0].id, "storage");
    assert_eq!(table.rules[0].subsystem, "block");
    assert_eq!(table.rules[0].devname_prefix, vec!["sd", "mmcblk1"]);
    assert_eq!(table.rules[0].timeout_ms, 4000);
    assert_eq!(table.rules[1].id, "zt9101");
    assert_eq!(table.rules[1].usb_id.as_deref(), Some("2310:1a2b"));
    assert_eq!(table.rules[1].timeout_ms, 5000); // default
}

#[test]
fn storage_hotplug_actions() {
    let toml = r#"
[driver.storage]
subsystem = "block"
devname_prefix = "sd,mmcblk1"
up = "cyore-storage mount {dev}"
down = "cyore-storage unmount {dev}"
"#;
    let logic = HotplugLogic::new(DriverTable::parse_toml(toml));

    // SD card partition added
    let add_sd = Uevent {
        action: "add".into(),
        devpath: "/devices/platform/soc/11230000.mmc/block/mmcblk1/mmcblk1p1".into(),
        subsystem: "block".into(),
        devname: Some("mmcblk1p1".into()),
        devtype: Some("partition".into()),
        product: None,
        seqnum: None,
        properties: Vec::new(),
    };
    let acts = logic.on_uevent(&add_sd);
    assert_eq!(
        acts,
        vec![HotplugAct::DriverUp {
            id: "storage".into(),
            cmd: "cyore-storage mount mmcblk1p1".into(),
            timeout_ms: 5000,
        }]
    );

    // USB disk removed
    let rm_usb = Uevent {
        action: "remove".into(),
        devpath: "/devices/platform/soc/11200000.usb/block/sda/sda1".into(),
        subsystem: "block".into(),
        devname: Some("sda1".into()),
        devtype: Some("partition".into()),
        product: None,
        seqnum: None,
        properties: Vec::new(),
    };
    let acts = logic.on_uevent(&rm_usb);
    assert_eq!(
        acts,
        vec![HotplugAct::DriverDown {
            id: "storage".into(),
            cmd: "cyore-storage unmount sda1".into(),
            timeout_ms: 5000,
        }]
    );
}

#[test]
fn zt9101_usb_dongle_actions() {
    let toml = r#"
[driver.zt9101]
subsystem = "usb"
usb_id = "2310:1a2b"
up = "cyore-usbmode up"
down = "cyore-usbmode down"
timeout_ms = 8000
"#;
    let logic = HotplugLogic::new(DriverTable::parse_toml(toml));

    let add_dongle = Uevent {
        action: "add".into(),
        devpath: "/devices/platform/soc/11200000.usb/usb1/1-1".into(),
        subsystem: "usb".into(),
        devname: Some("bus/usb/001/002".into()),
        devtype: Some("usb_device".into()),
        product: Some("2310/1a2b/100".into()),
        seqnum: None,
        properties: vec![
            ("ID_VENDOR_ID".into(), "2310".into()),
            ("ID_MODEL_ID".into(), "1a2b".into()),
        ],
    };
    let acts = logic.on_uevent(&add_dongle);
    assert_eq!(
        acts,
        vec![HotplugAct::DriverUp {
            id: "zt9101".into(),
            cmd: "cyore-usbmode up".into(),
            timeout_ms: 8000,
        }]
    );

    // Unrelated USB device does not trigger ZT9101 driver
    let add_mouse = Uevent {
        action: "add".into(),
        devpath: "/devices/platform/soc/11200000.usb/usb1/1-2".into(),
        subsystem: "usb".into(),
        devname: Some("bus/usb/001/003".into()),
        devtype: Some("usb_device".into()),
        product: Some("046d/c077/200".into()),
        seqnum: None,
        properties: Vec::new(),
    };
    assert!(logic.on_uevent(&add_mouse).is_empty());
}

#[test]
fn input_subsystem_triggers_inputs_rediscover() {
    let logic = HotplugLogic::default();
    let ev = Uevent {
        action: "add".into(),
        devpath: "/devices/virtual/input/input8".into(),
        subsystem: "input".into(),
        devname: Some("input/event6".into()),
        devtype: None,
        product: None,
        seqnum: None,
        properties: Vec::new(),
    };
    assert_eq!(logic.on_uevent(&ev), vec![HotplugAct::InputsRediscover]);
}

#[test]
fn power_supply_triggers_battery_probe() {
    let logic = HotplugLogic::default();
    for action in ["add", "remove", "change"] {
        let ev = Uevent {
            action: action.into(),
            devpath: "/devices/platform/soc/mtk-pmic/power_supply/charger".into(),
            subsystem: "power_supply".into(),
            devname: None,
            devtype: None,
            product: None,
            seqnum: None,
            properties: Vec::new(),
        };
        assert_eq!(logic.on_uevent(&ev), vec![HotplugAct::BatteryProbe]);
    }
}
