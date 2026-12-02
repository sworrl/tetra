use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/branding/tetra-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if env == "gnu" {
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR set"));
        let ico_src = PathBuf::from("../../assets/branding/tetra-icon.ico");
        let ico_dst = out_dir.join("tetra-icon.ico");
        let rc_path = out_dir.join("tetra.rc");
        let obj_path = out_dir.join("tetra-icon.res.o");

        if std::fs::copy(&ico_src, &ico_dst).is_ok()
            && std::fs::write(&rc_path, "1 ICON \"tetra-icon.ico\"\n").is_ok()
        {
            let status = Command::new("windres")
                .current_dir(&out_dir)
                .args(["-i", "tetra.rc", "-o", "tetra-icon.res.o"])
                .status();
            match status {
                Ok(s) if s.success() && obj_path.exists() => {
                    println!("cargo:rustc-link-arg={}", obj_path.display());
                    return;
                }
                _ => {
                    println!("cargo:warning=windres icon embed skipped");
                }
            }
        }
    } else {
        #[cfg(windows)]
        {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/branding/tetra-icon.ico");
            if let Err(e) = res.compile() {
                println!("cargo:warning=winresource icon embed skipped: {e}");
            }
        }
    }
}
