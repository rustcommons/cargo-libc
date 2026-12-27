f13_macros::host_ok!();
fn main() {
    assert!(cfg!(f13_user));
    println!("host={HOST_OK}, target=true, second={}", cfg!(f13_second));
}
