//! Download only after explicit confirmation. The caller verifies the CRX3
//! signatures before extracting into the requesting profile.
use gio::urban::{self, MAX_DOWNLOAD};

pub fn download() -> Result<Vec<u8>, &'static str> {
    let path = format!(
        "/service/update2/crx?response=redirect&prodversion=148.0.0.0&acceptformat=crx3&x=id%3D{}%26installsource%3Dondemand%26uc",
        urban::ID
    );
    crate::https::get("clients2.google.com", &path, MAX_DOWNLOAD, |_| {})
        .map_err(|_| "Không tải được Urban từ Chrome Web Store. Kiểm tra mạng hoặc thử lại sau.")
}
