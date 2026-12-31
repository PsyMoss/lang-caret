fn main() {
    for f in ["build.rs", "assets/icon.ico", "assets/app.rc", "assets/app.manifest"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let var = |n: &str| std::env::var(n).expect("set by cargo");
    let version = var("CARGO_PKG_VERSION");
    let macros = [format!("VER_NUM={},0", version.replace('.', ",")), format!("VER_TEXT=\"{version}\"")];
    embed_resource::compile("assets/app.rc", &macros).manifest_required().expect("resources");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}/assets/app.manifest", var("CARGO_MANIFEST_DIR"));
    // Modern look for the sliders.
    println!("cargo:rustc-link-arg-bins=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
}
