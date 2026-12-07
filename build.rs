fn main() {
    println!("cargo:rerun-if-changed=zombo.rc");
    println!("cargo:rerun-if-changed=assets/zombo.ico");
    embed_resource::compile("zombo.rc", embed_resource::NONE)
        .manifest_required()
        .expect("could not embed the Zombo icon");
}
