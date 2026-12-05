use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/hone-rs-setup.exe.manifest");
    println!("cargo:rerun-if-changed=assets/hone-rs-setup.rc");
    println!("cargo:rerun-if-changed=../target/release/hone-rs.exe");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let profile = env::var("PROFILE").unwrap_or_default();

    if target_os == "windows" && profile == "release" {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let res_obj = out_dir.join("setup_res.o");
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
        let rc_path = manifest_dir.join("assets").join("hone-rs-setup.rc");

        let windres = if Command::new("x86_64-w64-mingw32-windres")
            .arg("--version")
            .output()
            .is_ok()
        {
            "x86_64-w64-mingw32-windres"
        } else {
            "windres"
        };

        let status = Command::new(windres)
            .args([
                "-I",
                manifest_dir.join("assets").to_str().unwrap(),
                rc_path.to_str().unwrap(),
                "-O",
                "coff",
                "-o",
                res_obj.to_str().unwrap(),
            ])
            .status()
            .expect("failed to run windres");

        assert!(status.success(), "windres failed compiling hone-rs-setup.rc");
        println!("cargo:rustc-link-arg-bin=hone-rs-setup={}", res_obj.display());
    }
}
