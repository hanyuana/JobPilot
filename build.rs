use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

use flate2::write::GzEncoder;
use flate2::Compression;

fn main() {
    println!("cargo:rerun-if-changed=resources/extension/boss.js");
    println!("cargo:rerun-if-changed=resources/extension/content-scripts/content.css");
    println!("cargo:rerun-if-changed=resources/extension/assets/boss.css");
    println!("cargo:rerun-if-changed=resources/extension/icons/256.png");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));

    // 1. Compress boss.js with best gzip level for lightweight single-file embedding
    let boss_js_path = PathBuf::from("resources/extension/boss.js");
    let raw_boss_js = fs::read(&boss_js_path).expect("failed to read resources/extension/boss.js");

    let gz_path = out_dir.join("boss.js.gz");
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&raw_boss_js)
        .expect("failed to compress boss.js");
    let compressed = encoder.finish().expect("failed to finish gzip compression");
    fs::write(&gz_path, compressed).expect("failed to write boss.js.gz");

    // 2. Generate app.ico from 256.png so shortcuts and installer have a crisp Windows icon
    let png_path = PathBuf::from("resources/extension/icons/256.png");
    let ico_path = out_dir.join("app.ico");
    let img = image::open(&png_path).expect("failed to open 256.png");
    img.save_with_format(&ico_path, image::ImageFormat::Ico)
        .expect("failed to encode app.ico");
}
