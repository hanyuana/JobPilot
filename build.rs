use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=resources/extension/icons/256.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));

    // Generate app.ico from 256.png so shortcuts and installer have a crisp Windows icon
    let png_path = PathBuf::from("resources/extension/icons/256.png");
    let ico_path = out_dir.join("app.ico");
    let img = image::open(&png_path).expect("failed to open 256.png");
    img.save_with_format(&ico_path, image::ImageFormat::Ico)
        .expect("failed to encode app.ico");
}
