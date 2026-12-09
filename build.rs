use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let png_path = PathBuf::from("assets/icon.png");
    let ico_path = out_dir.join("app.ico");
    let img = image::open(&png_path).expect("failed to open assets/icon.png");
    img.save_with_format(&ico_path, image::ImageFormat::Ico)
        .expect("failed to encode app.ico");
}
