use std::{env, fs, path::PathBuf};
fn main() {
    let src = PathBuf::from(file!())
        .parent()
        .unwrap()
        .join("../vendor/axAudio/src/dsp");
    println!("cargo:rerun-if-changed={}", src.display());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("dsp");
    fs::create_dir_all(&out).unwrap();
    for file in fs::read_dir(src).expect("Initialize DSP with git submodule update --init") {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|x| x == "rs") && !path.ends_with("decoder.rs") {
            let text = fs::read_to_string(&path).unwrap();
            fs::write(
                out.join(path.file_name().unwrap()),
                text.replace("pub mod decoder;", "")
                    .replace("pub use decoder::{DspDecoder, inject_dsp};", ""),
            )
            .unwrap();
        }
    }
    fs::write(
        out.parent().unwrap().join("bindings.rs"),
        format!(
            "#[allow(clippy::all, clippy::pedantic)]\n#[path={:?}] mod dsp;",
            out.join("mod.rs")
        ),
    )
    .unwrap();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=icon.rc");
        println!("cargo:rerun-if-changed=icon.ico");
        embed_resource::compile("icon.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("compile Windows icon resource");
    }
}
