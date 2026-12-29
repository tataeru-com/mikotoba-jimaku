use std::path::PathBuf;

fn main() {
    let dir = std::env::var("SPEECH_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vendor/speech"));
    let dir = dir.canonicalize().unwrap_or_else(|_| panic!("{} がありません。scripts/fetch-speech を実行してください", dir.display()));
    println!("cargo:rerun-if-env-changed=SPEECH_DIR");
    println!("cargo:rustc-link-search=native={}", dir.display());
    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display()),
        // Put the DLLs beside the exe so `tauri dev` finds them; the bundle
        // ships them through bundle.resources in tauri.windows.conf.json.
        Ok("windows") => {
            let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
            let profile = out.ancestors().nth(3).unwrap();
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "dll") {
                    std::fs::copy(&path, profile.join(path.file_name().unwrap())).unwrap();
                }
            }
        }
        _ => {}
    }
    tauri_build::build()
}
