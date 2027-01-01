use std::fs;
use std::path::Path;

fn main() {
    let extras_dir = Path::new("src/extras");
    let _ = fs::create_dir_all(extras_dir);

    let mut mods = String::new();
    if let Ok(entries) = fs::read_dir(extras_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    mods.push_str(&format!(
                        "#[path = \"{}/{}.rs\"]\npub mod {};\n",
                        "extras", stem, stem
                    ));
                }
            }
        }
    }

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let dest = Path::new(&out_dir).join("auto_extras.rs");
    fs::write(dest, mods).unwrap();
    println!("cargo:rerun-if-changed=src/extras");
}
