# Hasaki Browser 1.2.3 · Bàn giao ngày 2026-12-30

[Bản phát hành browser-v1.2.3](https://github.com/khuongtran02052001/hasaki-browser/releases/tag/browser-v1.2.3) · [Cài đặt và mở lần đầu](README.md) · [Quy trình build và phát hành](docs/LOCAL_RELEASE.md)

## Gói phân phối

- **Windows 10/11 x64** cần WebView2 Evergreen. Giải nén gói Hasaki vào thư mục có quyền ghi và chạy `gio.exe`. ZIP tên Gio giống hệt từng byte, giữ để tương thích. Tệp chưa ký Authenticode. Chỉ chọn **More info → Run anyway** cho tệp đã xác minh và giữ SmartScreen bật.
- **macOS 14+** dùng WKWebView. Hai ZIP chứa `Hasaki Browser.app` ký ad-hoc, chưa notarize. [Homebrew Cask](Casks/hasaki-browser.rb) dùng mã băm của hai ZIP bên dưới. Nếu Gatekeeper không xác minh được nhà phát triển, làm theo hướng dẫn mở lần đầu trong README.
- **Từ Windows 1.2.2 trở xuống**, lưu công việc, đóng Hasaki và Urban rồi thay EXE thủ công một lần. Giữ nguyên `%LOCALAPPDATA%\GioBrowser\preview-03`.

| Tệp đính kèm | Byte | SHA-256 |
| --- | ---: | --- |
| `Gio-1.2.3-Windows-x64.zip` | 6568638 | `3e389379a3ab33e96857ebc51f2c190955b34bcb6097a449dd718d3bcee60743` |
| `Hasaki-1.2.3-Windows-x64.zip` | 6568638 | `3e389379a3ab33e96857ebc51f2c190955b34bcb6097a449dd718d3bcee60743` |
| `Hasaki-1.2.3-macOS-arm64.zip` | 5524923 | `73935f6fd7ec301c2607974bf07765802f2c811c4258f0576e24bbda43c488c2` |
| `Hasaki-1.2.3-macOS-x86_64.zip` | 5578705 | `7f9cc24067b0b9a494077d0adbf5a9eaa49f55a30ed6d75f635f7e561d2def91` |
| `SHA256SUMS.txt` | 378 | `1765de5cb1065d026269e5295f0882b2c7a4b98db5f75aa76985b553a573d6c6` |

`SHA256SUMS.txt` liệt kê bốn ZIP. Ghi chú phát hành ghi thêm mã của chính tệp này. Chưa có chữ ký rời cho bảng mã băm.

## Nguồn gốc và kiểm định

- Repo [khuongtran02052001/hasaki-browser](https://github.com/khuongtran02052001/hasaki-browser) công khai, nhánh `main`, giấy phép MIT. Trình cập nhật đọc tag `browser-vX.Y.Z` ở repo này. ID release 1.2.3 là `502744209`. Các gói được build tại máy, không qua GitHub Actions.
- Mã nguồn được tách từ bản chụp 1.2.2 tại `a1c4e61ab47881fba44e4d001e503f53c3a8f90b`. Cây nguồn 1.2.3 cục bộ `741f82fc6dd9029019409f2e1200b4ed839c24e5` được nhập qua GitHub web nên lịch sử commit công khai khác lịch sử ban đầu.
- Giữ hai ZIP Windows đã có trong bản nháp. Theo biên bản build trước, chúng đến từ bản build chéo MSVC tại commit cục bộ `066208d48223b0246cc1f418048c2906e16e0a4c`. SHA-256 của `gio.exe` phát hành là `45187e1c5fb7dc093efa486dcb494f0caa3ecb0823ac2adc57e211cc6cb6ad4c`. Bản build đối chứng bằng cargo-xwin trên Mac cũng qua kiểm định PE nhưng khác mã băm và không dùng để phát hành.
- Hai ZIP macOS dùng Rust 1.91.1, `MACOSX_DEPLOYMENT_TARGET=14.0`, `cargo build --release --locked --bin gio` cho từng target Apple và `tools/macos.py`. Công cụ kiểm tra ứng dụng trước khi nén và sau khi giải nén.

## Thay đổi kỹ thuật

1. `src/scene/drag.rs`, `src/motion.rs`, `src/desktop.rs` giữ vị trí chuột mới nhất, xử lý theo timer 16 ms, nội suy tab nhường chỗ và nhận cả tọa độ thả trước nhịp đầu. Mất capture sẽ hoàn tác. Dừng timer kéo khi thả, các hiệu ứng khác giữ vòng đời riêng. `src/ui.rs` dùng lại DC, bitmap dải trên và bộ nhớ đệm GDI+ giới hạn. Chưa đo FPS thực tế.
2. `src/dock.rs`, `src/ui/dock_window.rs` và `src/desktop.rs` dùng chung biên pixel với WebView khi đổi DPI, di chuyển, resize, maximize, restore, Alt+Tab, Split View và đổi thanh dấu trang. Dock gắn là cửa sổ con. Cửa sổ hẹp không tự chuyển sang chế độ rời. Khi đổi tab web, tạo phiên CDP mới và bỏ qua callback đến muộn của phiên cũ.
3. `src/update/install.rs` dùng cùng vùng khóa một byte cho thao tác lấy và nhả khóa Win32. Vùng này giao với khóa toàn tệp của bản cũ. Kiểm tra xung đột khi hai cửa sổ đang giữ khóa, khi đóng cửa sổ thứ hai và khi một cửa sổ khác mở giữa lúc cập nhật. Giữ xác minh SHA-256, sao lưu .old và rollback.
4. Giữ vỏ Win32/GDI+, dữ liệu DPAPI, bảo vệ SmartScreen, bộ lọc và phiên Urban độc lập. Bổ sung kiểm tra tọa độ, đóng mở lại, di chuyển và đổi kích thước trong smoke test Dev Dock.
5. Tách các ngoại lệ localhost và CAPTCHA thành từng quy tắc. WebKit từ chối toàn bộ danh sách khi gặp biểu thức có dấu `|`, khiến trang đầu không tải. Bổ sung kiểm tra quy tắc và bài thử WKWebView bằng trang cục bộ.

## Kiểm tra trên Mac Apple Silicon

| Phép thử | Kết quả |
| --- | --- |
| Rustfmt, Clippy với `-D warnings` và Rust arm64 | PASS. 105 đạt, 0 lỗi, 3 bỏ qua do cần ZIP phiên bản mới hơn hoặc CRX riêng. |
| Python và từ điển | PASS. 11/11 bài Python, 446 khối và 285.438 khóa tra cứu. |
| `tests/verify_release.py` trên ZIP Windows trong bản nháp | PASS. Một `gio.exe` 9.065.472 byte. CRT và WebView2Loader tĩnh, không nhập VCRUNTIME140.dll hoặc WebView2Loader.dll. Có RT_MANIFEST, PerMonitorV2, icon, phiên bản 1.2.3, thông báo giấy phép và 451 tài nguyên dịch. Không có cờ tắt SmartScreen. |
| Hai gói macOS | PASS. `codesign --verify --strict`, `plutil -lint`, `lipo -archs` và liên kết WebKit đúng cho arm64 và x86_64. |
| `tests/smoke_macos.py` | PASS. Thử bản arm64 trực tiếp và x86_64 qua Rosetta. Mỗi bản trong thư mục giải nén riêng mở trang localhost, chạy JavaScript và thoát với mã 0. Chưa thử trên phần cứng Intel. |
| `tests/smoke_standalone.py` và `tests/smoke_sso.py` | Chưa chạy trên Windows thật. Kiểm định PE không xác nhận thao tác SmartScreen, khởi chạy WebView2 hay đăng nhập SSO. |

Lần kiểm tra trước trên Linux ghi nhận 104 bài Rust đạt và 3 bỏ qua. Qua Wine trong QEMU, 123 bài MSVC đạt và 3 bỏ qua. Thử nâng cấp từ 1.2.2 bằng ZIP 1.2.3 với metadata mô phỏng đã đạt, chưa chạy EXE mới trong phép thử đó.

Kiểm tra còn thiếu trên Windows thật gồm Ctrl+Shift+D nhiều lần, chuyển tab, đổi cạnh và tách Dock, bật Split View, Ctrl+Shift+B, Alt+Tab, đổi màn hình 100/125/150% DPI, kéo đảo chiều rồi thả và đăng nhập SSO qua cửa sổ popup. Các lệnh kiểm tra chạy trên Windows có trong [hướng dẫn phát hành](docs/LOCAL_RELEASE.md).
