f13_macros::host_ok!();
fn main() {
    assert!(cfg!(f13_user));
    assert!(f13_external::external());
    println!("host={HOST_OK}, target=true, second={}", cfg!(f13_second));
}
