fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    // Manifest requireAdministrator hanya untuk release; build debug/test tetap jalan tanpa UAC.
    let rc = if std::env::var("PROFILE").as_deref() == Ok("release") { "app.rc" } else { "icon.rc" };
    embed_resource::compile(rc, embed_resource::NONE).manifest_optional().unwrap();
}
