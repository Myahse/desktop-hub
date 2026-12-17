fn main() {
    // Rebuild when app.manifest changes (include_str embeds it at compile time).
    println!("cargo:rerun-if-changed=app.manifest");
    let manifest = include_str!("app.manifest");
    tauri_build::try_build(
        tauri_build::Attributes::new().windows_attributes(
            tauri_build::WindowsAttributes::new().app_manifest(manifest),
        ),
    )
    .expect("failed to run build script");
}
