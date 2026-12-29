# Hasaki Browser 1.2.3 · Bàn giao ngày 2026-12-29

## Bản Windows dùng ngay

Gói `Hasaki-1.2.3-Windows-x64.zip` dành cho Windows 10/11 x64 có WebView2 Evergreen. Giải nén vào thư mục có quyền ghi, chạy `gio.exe`. Không cần Rust hoặc quyền quản trị. Nếu đang dùng 1.2.2 hoặc cũ hơn, lưu công việc, đóng Hasaki và Urban rồi thay EXE thủ công lần đầu. Giữ nguyên `%LOCALAPPDATA%\GioBrowser\preview-03`. Bản cũ vẫn kiểm tra kho cập nhật trước khi tách.

| Tệp | SHA-256 |
| --- | --- |
| Hasaki-1.2.3-Windows-x64.zip | `3e389379a3ab33e96857ebc51f2c190955b34bcb6097a449dd718d3bcee60743` |
| gio.exe | `45187e1c5fb7dc093efa486dcb494f0caa3ecb0823ac2adc57e211cc6cb6ad4c` |

Đây là bản build chéo MSVC từ commit cục bộ `066208d48223b0246cc1f418048c2906e16e0a4c`. Các thay đổi sau đó chỉ cập nhật tài liệu. Tệp chưa ký Authenticode. Không tắt SmartScreen. Kiểm tra mã băm trước khi chạy. Chưa xác nhận vận hành đầy đủ với WebView2 trên máy Windows thật.

## Nguồn và cách phát hành

- Nguồn 1.2.2 lấy từ ZIP của `tools/main` tại `a1c4e61ab47881fba44e4d001e503f53c3a8f90b` bằng GitHub web. Lệnh `git pull --ff-only origin main` ở terminal không có thông tin đăng nhập kho riêng. Đã tách `browser/` bằng `git subtree split` trên bản chụp đó. Lịch sử mới bắt đầu từ bản chụp, không mang theo toàn bộ lịch sử cũ, Muse, NeonDeck hoặc workflow.
- Repo đích công khai [khuongtran02052001/hasaki-browser](https://github.com/khuongtran02052001/hasaki-browser), nhánh `main`. Mã nguồn ở gốc. Tag theo mẫu `browser-vX.Y.Z`, lần này là `browser-v1.2.3`. Updater chỉ đọc repo này. Giữ tên ZIP phụ `Gio-1.2.3-Windows-x64.zip` trùng byte với gói Hasaki.
- Đã tăng phiên bản bằng công cụ local. Mã được nhập thủ công qua GitHub web từ cây nguồn 1.2.3 cục bộ `741f82fc6dd9029019409f2e1200b4ed839c24e5`, với phần bàn giao này cập nhật cho phương thức nhập mới. GitHub tạo các commit mới. Dùng nhánh main trên GitHub cho các lần cập nhật tiếp theo. Không push lại Git bundle cũ hoặc tăng version lần hai cho 1.2.3.
- Tệp thực thi thuộc phần Releases. Kiểm tra [trang phát hành](https://github.com/khuongtran02052001/hasaki-browser/releases) để biết trạng thái công khai. Không dùng GitHub Actions.
- Công cụ phát hành kiểm tra visibility, SHA của main, tên, trạng thái, kích thước, digest API và dòng SHA-256 của từng asset trên draft trước khi công khai. Sai lệch sẽ dừng thao tác. Đã thử quy trình push trên kho Git tạm và API mô phỏng.
- Quy trình build các bản tiếp theo ở [docs/LOCAL_RELEASE.md](docs/LOCAL_RELEASE.md). SignTool hỗ trợ PFX hoặc Azure Trusted Signing trước bước ZIP. macOS dùng ad-hoc hoặc Developer ID, notarization và stapler. Mẫu Cask ở `Casks/hasaki-browser.rb`. Chưa build macOS hoặc dùng chứng thư thật trong lần bàn giao này. Chưa có khóa minisign/GPG nên chỉ tạo `SHA256SUMS.txt`.

## Thay đổi kỹ thuật

1. `src/scene/drag.rs`, `src/motion.rs`, `src/desktop.rs` giữ vị trí chuột mới nhất, xử lý theo timer 16 ms, nội suy tab nhường chỗ và nhận cả tọa độ thả trước nhịp đầu. Mất capture sẽ hoàn tác. Dừng timer kéo khi thả, các hiệu ứng khác giữ vòng đời riêng. `src/ui.rs` dùng lại DC, bitmap dải trên và bộ nhớ đệm GDI+ giới hạn. Chưa đo FPS thực tế.
2. `src/dock.rs`, `src/ui/dock_window.rs` và `src/desktop.rs` dùng chung biên pixel với WebView khi đổi DPI, di chuyển, resize, maximize, restore, Alt+Tab, Split View và đổi thanh dấu trang. Dock gắn là cửa sổ con. Cửa sổ hẹp không tự chuyển sang chế độ rời. Khi đổi tab web, tạo phiên CDP mới và bỏ qua callback đến muộn của phiên cũ.
3. `src/update/install.rs` dùng cùng vùng khóa một byte cho thao tác lấy và nhả khóa Win32. Vùng này giao với khóa toàn tệp của bản cũ. Kiểm tra xung đột khi hai cửa sổ đang giữ khóa, khi đóng cửa sổ thứ hai và khi một cửa sổ khác mở giữa lúc cập nhật. Giữ xác minh SHA-256, sao lưu .old và rollback.
4. Giữ vỏ Win32/GDI+, dữ liệu DPAPI, bảo vệ SmartScreen, bộ lọc và phiên Urban độc lập. Bổ sung kiểm tra tọa độ, đóng mở lại, di chuyển và đổi kích thước trong smoke test Dev Dock.

## Kết quả kiểm tra

| Phần | Kết quả |
| --- | --- |
| Rustfmt và Clippy MSVC với `-D warnings` | Đạt, không có cảnh báo. |
| Rust trên Linux | 104 đạt, 3 bỏ qua theo cấu hình. 20 bài layout đều đạt, gồm biên kéo và DPI phân số. |
| Biên dịch test Windows MSVC | Cargo test --no-run biên dịch 12 tệp kiểm thử cho x86_64-pc-windows-msvc. |
| Chạy test Windows | 123 đạt, 3 bỏ qua khi chạy 12 tệp MSVC qua Wine trong QEMU. Lệnh Cargo chạy trực tiếp trên máy Linux bị lỗi khởi động Wine. Chưa chạy trên Windows thật. |
| Kiểm thử Python | 10/10 đạt, gồm kiểm tra digest sai, thiếu tệp và chọn phương thức ký. |
| Build MSVC, dictionary, verify_release.py và ZIP | Đạt. ZIP 6,568,638 byte, chỉ chứa gio.exe. CRT tĩnh, manifest PerMonitorV2, không nhập WebView2Loader.dll hay VCRUNTIME140.dll. |
| Cập nhật bằng ZIP 1.2.3 trong thư mục tạm | Đạt với bộ kiểm thử cục bộ phiên bản 1.2.2, nguồn metadata mô phỏng và ZIP thật. Không tải từ GitHub, không khởi chạy EXE mới. |
| smoke_standalone.py và smoke_sso.py | Đã gọi. Máy Linux thiếu desktop Windows và ctypes.windll, nên cả hai dừng trước khi kiểm tra giao diện. |

Kiểm tra còn thiếu trên Windows thật gồm Ctrl+Shift+D nhiều lần, chuyển tab, đổi cạnh và tách Dock, bật Split View, Ctrl+Shift+B, Alt+Tab, đổi màn hình 100/125/150% DPI, kéo đảo chiều rồi thả và đăng nhập SSO qua cửa sổ popup. Các lệnh kiểm tra chạy trên Windows có trong [hướng dẫn phát hành](docs/LOCAL_RELEASE.md).
