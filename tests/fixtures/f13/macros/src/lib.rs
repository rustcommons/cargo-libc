#[cfg(f13_user)]
compile_error!("user target flags leaked into host proc-macro compilation");
extern crate proc_macro;
#[proc_macro]
pub fn host_ok(_: proc_macro::TokenStream) -> proc_macro::TokenStream {
    "const HOST_OK: bool = true;".parse().unwrap()
}
