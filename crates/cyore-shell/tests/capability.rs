//! The binary's `--capabilities` output must contain what cyore-runtime requires for CYORE_SHELL.
use std::path::Path;
use std::process::Command;

#[test]
fn shell_capability_matches_cyore_runtime() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../config/rootfs/usr/local/sbin/cyore-runtime");
    let text = std::fs::read_to_string(&script).unwrap();
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("CYORE_SHELL)"))
        .expect("CYORE_SHELL case in cyore-runtime");
    let cap = line
        .split("cap=")
        .nth(1)
        .expect("cap= in the CYORE_SHELL case")
        .trim_end_matches(';')
        .trim();
    assert_eq!(cap, "shell");
    let out = Command::new(env!("CARGO_BIN_EXE_cyore-shell"))
        .arg("--capabilities")
        .output()
        .unwrap();
    let got = String::from_utf8(out.stdout).unwrap();
    assert!(got.split_whitespace().any(|c| c == cap), "got {got:?}");
}
