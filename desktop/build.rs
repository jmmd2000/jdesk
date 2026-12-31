fn main() {
    // The version comes from it.
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build();
}
