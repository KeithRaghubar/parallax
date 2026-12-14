fn main() {
    // The loader unloads layers in vkDestroyInstance. A writer thread stuck on
    // a stalled disk would then wake up in unmapped code and take the
    // application down with it, so ask the dynamic linker never to unload us.
    println!("cargo:rustc-cdylib-link-arg=-Wl,-z,nodelete");
    println!("cargo:rerun-if-changed=build.rs");
}
