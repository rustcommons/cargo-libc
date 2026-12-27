#![forbid(unsafe_code)]
use std::io::Write;
fn main() {
    match cargo_libc::flags::workspace_rustc(std::env::args_os().skip(1)) {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            let _ = writeln!(std::io::stderr().lock(), "libc-rustc-workspace: {error}");
            std::process::exit(1);
        }
    }
}
