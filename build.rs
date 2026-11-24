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
    let boss_js_path = PathBuf::from("resources/extension/boss.js");
    let raw_boss_js = fs::read(&boss_js_path).expect("failed to read resources/extension/boss.js");

    let gz_path = out_dir.join("boss.js.gz");
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&raw_boss_js)
        .expect("failed to compress boss.js");
    let compressed = encoder.finish().expect("failed to finish gzip compression");
    fs::write(&gz_path, compressed).expect("failed to write boss.js.gz");
}
