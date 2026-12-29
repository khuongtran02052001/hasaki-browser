# Hasaki Browser 1.2.4 · Bàn giao ngày 2026-12-30

[Bản phát hành browser-v1.2.4](https://github.com/khuongtran02052001/hasaki-browser/releases/tag/browser-v1.2.4) · [Chỉ dẫn cài đặt](README.md) · [SHA256SUMS.txt](https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v1.2.4/SHA256SUMS.txt) · [Quy trình phát hành](docs/LOCAL_RELEASE.md) · [Bàn giao 1.2.3](https://github.com/khuongtran02052001/hasaki-browser/blob/browser-v1.2.3/HANDOVER.md)

## Phiên và thao tác tab

- `src/session.rs` lọc thông tin đăng nhập, trang riêng tư, đường dẫn nhạy cảm và giao thức ngoài HTTP(S). Khi bỏ truy vấn hoặc fragment, Hasaki bỏ cả tiêu đề. Tab trống được biểu diễn bằng URL rỗng. Windows lưu `session.dpapi`, macOS lưu `session.json` với quyền 0600. Khóa theo hồ sơ ngăn cửa sổ thứ hai nạp trùng hoặc ghi đè phiên của cửa sổ đang giữ khóa. Mỗi hồ sơ lưu một cửa sổ, không gộp nhiều cửa sổ.
- Chỉ tab đang chọn tạo WebView khi khôi phục. Tab ghim đã tải được bảo vệ khỏi tự nghỉ và đóng nhầm. Ctrl+Shift+T và ⌘⇧T khôi phục tối đa 25 tab trong bộ nhớ theo thứ tự đóng ngược, giữ vị trí, container và trạng thái tiếng. Xóa lịch sử xóa cả phiên lưu và ngăn xếp này. Đóng cửa sổ sau đó sẽ lưu các tab còn mở.
- Trên Windows, menu chuột phải hỗ trợ ghim, tắt tiếng, nhân đôi và chuyển tab sang cửa sổ mới. Khi thả quá ngưỡng 48 điểm logic bên ngoài dải tab, tiến trình con cùng hồ sơ nhận dữ liệu qua pipe và báo sẵn sàng trước khi cửa sổ cũ bỏ tab. Tách tab sẽ tải lại trang, không chuyển trạng thái biểu mẫu hay JavaScript.
- Phiên đo, phiên điều khiển AI, chế độ Urban và cửa sổ đăng nhập phụ có quy tắc loại trừ để tránh lưu nhầm dữ liệu.

## Giao diện Windows

- Dải tab cuộn ngang, giữ các ô ghim ở đầu, hiển thị tab nghỉ mờ cùng biểu tượng trăng. Vẽ lại dải khi rê hoặc kéo, tái sử dụng bút và cọ GDI+. Nền WebView2 dùng `#0E1117` hoặc `#F3F5F8` ngay lúc tạo và khi đổi giao diện.
- `src/web_controls.rs` theo dõi tiếng và zoom qua WebView2. Ctrl+F mở tìm trong trang. Ctrl+=, Ctrl+- và Ctrl+0 thay đổi mức zoom. Bấm huy hiệu để trở về 100%. Thanh địa chỉ chọn riêng phần gợi ý từ dữ liệu cục bộ. Backspace bỏ phần gợi ý.
- `src/downloads.rs` và `src/ui/shelf.rs` dùng đối tượng tải của WebView2. Ctrl+J hiện tên, tiến độ khi biết tổng dung lượng, hủy, mở tệp có xác nhận và mở thư mục. Giữ kiểm tra tải tệp của WebView2.
- Ctrl+K đọc bảng TCP LISTEN IPv4 và IPv6, lọc địa chỉ cục bộ và không kết nối thử. Có thể thấy cả dịch vụ ngoài HTTP. Ctrl+Shift+F cho chọn 50/50, Mobile 390 × 844 hoặc Tablet 768 × 1024 cho trang loopback.

## Kiểm định cục bộ trên Mac Apple Silicon

| Kiểm tra | Kết quả thực tế |
| --- | --- |
| Rust 1.91.1, `cargo fmt --all -- --check` | PASS |
| `cargo test --locked --target x86_64-pc-windows-msvc` qua Wine | 133 PASS, 0 lỗi, 3 bỏ qua theo cấu hình |
| `cargo test --locked --target aarch64-apple-darwin` | 113 PASS, 0 lỗi, 3 bỏ qua theo cấu hình |
| Clippy cả hai target ở trên, `--all-targets -- -D warnings` | PASS |
| Python `unittest` | 12 PASS |
| `tests/verify_release.py` và `tests/dictionary.py` | PASS. ZIP chỉ chứa `gio.exe` 9121792 byte. CRT và WebView2Loader tĩnh, icon, phiên bản, RT_MANIFEST, DPI và SmartScreen đạt kiểm tra. |
| `tools/macos.py` | PASS arm64 và x86_64, bao gồm codesign strict, plutil và lipo trước và sau đóng gói |
| `tests/smoke_macos.py` | PASS arm64 trực tiếp và x86_64 qua Rosetta. Mỗi gói khởi động hai lần, gọi JavaScript trên localhost, giữ tab nền chưa tải, bảo toàn vị trí active, thoát 0. |
| `tests/smoke_standalone.py` và `tests/smoke_sso.py` | Đã gọi trên Mac, cả hai exit 1 trước khi mở ứng dụng. Script đầu yêu cầu Windows, script sau cần `ctypes.windll`. |

Bài `actual_release_archive` được gọi riêng với bộ kiểm thử MSVC 1.2.3 qua Wine và ZIP 1.2.4 thật. PASS cài vào thư mục thử, bảo toàn dấu trang mẫu và không để lại DLL cũ. Hai bài Urban tùy chọn cần CRX chính thức chưa chạy.

Một lần đo `GetExtendedTcpTable` qua Wine cho kết quả 3,04 ms với cổng loopback ngẫu nhiên. Cần Windows 10/11 x64 và WebView2 Evergreen để đo thời gian thực tế, kiểm tra SmartScreen lần đầu, SSO, âm thanh, tải tệp và độ mượt đồ họa trên thiết bị đích. Chưa có phép so sánh tốc độ với Chrome.

## Phát hành

Chạy `tools/release.py --bump --push --publish` từ nhánh main sạch. Trên Mac lệnh này đóng gói hai tên ZIP Windows giống nhau, hai ZIP macOS, Cask và bảng SHA-256. Cask trong tap khớp với hai gói trước khi tạo draft. Script đối chiếu tên, số byte và mã băm của mọi tệp cùng ghi chú phát hành trước khi chuyển công khai. Windows chưa ký Authenticode. macOS ký ad-hoc, chưa notarize. Giữ SmartScreen và Gatekeeper bật và xác minh mã băm trước khi mở.
