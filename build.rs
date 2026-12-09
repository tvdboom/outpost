fn main() {
    println!("cargo:rerun-if-changed=outpost.rc");
    println!("cargo:rerun-if-changed=assets/outpost.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    embed_resource::compile("outpost.rc", embed_resource::NONE)
        .manifest_required()
        .expect("could not embed the Outpost icon");
}
