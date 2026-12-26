fn main() {
    // package.json 是应用版本的唯一来源，版本变化时让 Cargo 重新执行构建脚本，
    // 以刷新 Windows 资源里的 FileVersion / ProductVersion。
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build()
}
