#![forbid(unsafe_code)]

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("ashell-validate {}", ashell_validate::version());
        }
        _ => {
            eprintln!("usage: ashell-validate <path> [--json]");
            std::process::exit(2);
        }
    }
}
