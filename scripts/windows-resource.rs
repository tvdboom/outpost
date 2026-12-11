// Windows reads this resource for the executable, taskbar, and window icons.
fn main() {
    let resource = "scripts/outpost.rc";
    println!("cargo:rerun-if-changed={resource}");
    println!("cargo:rerun-if-changed=assets/outpost.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    embed_resource::compile(resource, embed_resource::NONE)
        .manifest_required()
        .expect("could not embed the Outpost icon");
}
