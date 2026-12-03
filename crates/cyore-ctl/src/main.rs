use cyore_hw::Root;

fn main() {
    let argv0 = std::env::args().next().unwrap_or_default();
    let is_timeout = std::path::Path::new(&argv0)
        .file_name()
        .and_then(|s| s.to_str())
        == Some("timeout");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if is_timeout {
        std::process::exit(cyore_ctl::timeout_cmd(&args));
    }
    if args.first().map(String::as_str) == Some("timeout") {
        std::process::exit(cyore_ctl::timeout_cmd(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("runas") {
        std::process::exit(cyore_ctl::runas_cmd(&args[1..], &Root::from_env()));
    }
    if args.first().map(String::as_str) == Some("subreap") {
        std::process::exit(cyore_ctl::subreap_cmd(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("--version") {
        println!("cyore-ctl {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if args.first().map(String::as_str) == Some("key-held") {
        std::process::exit(cyore_ctl::key_held_status(&args, &Root::from_env()));
    }
    match cyore_ctl::run(&args, &Root::from_env()) {
        Ok(out) => {
            if !out.is_empty() {
                println!("{out}");
            }
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
