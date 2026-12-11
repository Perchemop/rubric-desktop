//! Icon loading (embedded app icon).

use cpui::Bitmap;

fn png_bytes() -> &'static [u8] {
    include_bytes!("../../../../assets/icons/icon_256.png")
}

pub fn load_icon_bitmap() -> Bitmap {
    let bytes = png_bytes();
    match Bitmap::from_png(bytes) {
        Ok(bmp) => bmp,
        Err(_) => {
            // Fallback: solid 256x256 tile.
            let mut px = vec![0u8; 256 * 256 * 4];
            for v in px.chunks_mut(4).step_by(7) {
                v[0] = 255;
                v[1] = 122;
                v[2] = 69;
                v[3] = 255;
            }
            Bitmap::from_rgba(256, 256, px).expect("fallback icon")
        }
    }
}
