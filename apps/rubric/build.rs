//! Build script for the Rubric binary (spec F-703, Q-PACK-2).
//!
//! On Windows targets it embeds the application icon
//! (`assets/icons/rubric.ico`, generated from the original
//! `assets/icons/icon_*.png` set with ImageMagick — see
//! `docs/design/branding.md`) into the executable resource table. That is
//! what gives `rubric.exe` its icon in Explorer, the Start Menu shortcut,
//! and the Add/Remove Programs entry referenced by `ARPPRODUCTICON` in
//! `packaging/wix/Product.wxs`.
//!
//! On every other target this script is a no-op: the icon reaches users
//! through packaging instead (hicolor PNGs in the Linux AppImage and the
//! `.icns` in the macOS bundle are assembled by `.github/workflows/package.yml`).

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    // build.rs runs with CWD set to this crate's manifest directory
    // (apps/rubric); the icon lives in the repository-root assets tree.
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let icon = std::path::Path::new(&manifest_dir)
        .join("../../assets/icons/rubric.ico");
    if !icon.is_file() {
        panic!(
            "Windows icon not found at {} — regenerate it from \
             assets/icons/icon_*.png (see docs/design/branding.md)",
            icon.display()
        );
    }

    winresource::WindowsResource::new()
        .set_icon(icon.to_str().expect("icon path is valid UTF-8"))
        .compile()
        .expect("compile Windows resources (icon embedding)");
}
