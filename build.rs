/// Loaded when they are first used and not at the start. The guard uses none of them while it waits, and is half the size for it.
const LATER: &str = "advapi32 api-ms-win-shcore-scaling-l1-1-1 bcrypt combase comctl32 crypt32 d2d1 d3d11 dcomp dwmapi dwrite dxgi gdi32 iphlpapi \
                     mmdevapi ole32 oleaut32 powrprof propsys psapi shcore shell32 shlwapi user32 uxtheme version winhttp winmm wlanapi wtsapi32";

fn main() {
    println!("cargo:rerun-if-changed=res");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        for name in LATER.split_whitespace() {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{name}.dll");
        }
        // Some of them may not be needed at all, which is no reason to complain.
        println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        // Those that are loaded at the start come from System32 and not from beside the program, which may lie among downloads. For
        // the later ones main() has to say so.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("res/icon.ico").set_manifest_file("res/suave.manifest").set("ProductName", "Suave").set("FileDescription", "Suave");
    if let Err(e) = r.compile() {
        println!("cargo:warning=no icon and no manifest: {e}");
    }
}
