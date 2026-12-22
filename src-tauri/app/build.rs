fn main() {
    // tauri-build 在 bundle.active=false 时不跟踪图标文件，
    // 不加则 icons/ 变化不会触发 build script 重跑，exe 资源图标会一直是旧版
    println!("cargo:rerun-if-changed=../tauri.conf.json");
    println!("cargo:rerun-if-changed=../icons");
    tauri_build::try_build(tauri_build::Attributes::new().config_path("../tauri.conf.json"))
        .expect("tauri build script failed");
}
