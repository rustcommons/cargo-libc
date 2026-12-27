#[cfg(f13_user)]
compile_error!("user target flags leaked into host build-script compilation");
fn main() {
    assert!(std::env::var_os("CARGO_CFG_CARGO_LIBC_PROFILE").is_some());
    assert!(std::env::var_os("CARGO_CFG_F13_USER").is_some());
}
