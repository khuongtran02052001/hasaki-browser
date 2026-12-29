//! The source stream and decoder live only until a DPI-sized copy has been drawn.
use super::*;
use windows_core::{IUnknown, Interface};
use windows_sys::Win32::UI::Shell::SHCreateMemStream;
pub const MAX_BYTES: usize = 128 * 1024;
pub struct Favicon(*mut gp::GpBitmap);
impl Drop for Favicon {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDisposeImage(self.0.cast());
        }
    }
}
impl Favicon {
    pub fn decode(bytes: &[u8], scale: f64) -> Option<Self> {
        if bytes.len() > MAX_BYTES || !bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
            return None;
        }
        // Reject oversized dimensions before asking GDI+ to decompress the image.
        for n in [16, 20] {
            let dimension = u32::from_be_bytes(bytes.get(n..n + 4)?.try_into().ok()?);
            if !(1..=1024).contains(&dimension) {
                return None;
            }
        }
        if !graphics_ready() {
            return None;
        }
        unsafe {
            let raw = SHCreateMemStream(bytes.as_ptr(), bytes.len() as u32);
            if raw.is_null() {
                return None;
            }
            let stream = IUnknown::from_raw(raw);
            let mut input = null_mut();
            if gp::GdipCreateBitmapFromStream(stream.as_raw(), &mut input) != 0 {
                return None;
            }
            let source = Self(input);
            let side = px(16, scale).clamp(1, 128);
            let mut bitmap = null_mut();
            const FORMAT_32BPP_PARGB: i32 = 0x000e200b;
            if gp::GdipCreateBitmapFromScan0(side, side, 0, FORMAT_32BPP_PARGB, null(), &mut bitmap)
                != 0
            {
                return None;
            }
            let icon = Self(bitmap);
            let mut g = null_mut();
            if gp::GdipGetImageGraphicsContext(icon.0.cast(), &mut g) != 0 {
                return None;
            }
            gp::GdipGraphicsClear(g, 0);
            gp::GdipSetInterpolationMode(g, gp::InterpolationModeHighQualityBicubic);
            let result = gp::GdipDrawImageRectI(g, source.0.cast(), 0, 0, side, side);
            gp::GdipDeleteGraphics(g);
            (result == 0).then_some(icon)
        }
    }
    pub(super) fn draw(&self, g: *mut gp::GpGraphics, x: i32, y: i32, size: i32) {
        unsafe {
            gp::GdipDrawImageRectI(g, self.0.cast(), x - size / 2, y - size / 2, size, size);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn decodes_cached_png_at_monitor_dpi() {
        let ico = include_bytes!("../../assets/hasaki.ico");
        let n = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
        let offset = u32::from_le_bytes(ico[18..22].try_into().unwrap()) as usize;
        for (scale, side) in [(1., 16), (1.25, 20), (1.5, 24)] {
            let icon = Favicon::decode(&ico[offset..offset + n], scale).unwrap();
            let (mut w, mut h) = (0, 0);
            unsafe {
                assert_eq!(gp::GdipGetImageWidth(icon.0.cast(), &mut w), 0);
                assert_eq!(gp::GdipGetImageHeight(icon.0.cast(), &mut h), 0);
            }
            assert_eq!((w, h), (side, side));
        }
    }
    #[test]
    fn reject_non_png_huge_payload_and_unbounded_dimensions() {
        assert!(Favicon::decode(b"not a png", 1.).is_none());
        assert!(Favicon::decode(&vec![0; MAX_BYTES + 1], 1.).is_none());
        assert!(
            Favicon::decode(
                b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\xff\xff\xff\xff\0\0\0\x10",
                1.
            )
            .is_none()
        );
    }
}
