use std::fs;
use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let extras_dir = Path::new(&manifest_dir).join("src").join("extras");
    let _ = fs::create_dir_all(&extras_dir);

    let mut mods = String::new();
    if let Ok(entries) = fs::read_dir(&extras_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    // Convierte la ruta a formato seguro para Windows (/)
                    let full_path = path.to_string_lossy().replace('\\', "/");
                    mods.push_str(&format!(
                        "#[path = \"{}\"]\npub mod {};\n",
                        full_path, stem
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
