fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/rocabuzon.ico");
        println!("cargo:rerun-if-changed=assets/rocabuzon.rc");
        let _ = embed_resource::compile("assets/rocabuzon.rc", embed_resource::NONE);
    }
}
