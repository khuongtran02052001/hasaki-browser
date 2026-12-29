# Bàn giao Gió Browser 0.3.0 • Windows x64

**Trạng thái** — Bản thử đã biên dịch, chưa xác nhận trên Windows. Mốc mã ứng dụng là `8358291`. Commit sau đó và thẻ `v0.3.0-preview` chốt tài liệu. Nhật ký thao tác nằm trong `WORKLOG.md`, bằng chứng kiểm thử ở `logs/`.

## 1. Điểm bắt đầu

Gói nguồn có thư mục `Gio-source/`. Giải nén có thể làm việc trực tiếp ở thư mục chứa `Cargo.toml`. Để khôi phục cả Git, chạy hai lệnh sau bên trong thư mục đó với thư mục đích mới.

```powershell
git clone ./Gio-history.bundle ../Gio-work
git -C ../Gio-work log --oneline --decorate
```

| Mốc Git | Nội dung |
|---|---|
| `f175730` | Mã nguồn 0.1.0 do chủ dự án cung cấp. |
| `261a5e7` | Dữ liệu ngoại tuyến, công cụ tái tạo, tài liệu tham chiếu. |
| `fcb82a0` | Lần tích hợp đầu của tiện ích, hồ sơ riêng, UI và quản lý RAM. |
| `8358291` | Mã build 0.3.0, kiểm thử, giấy phép, xử lý lỗi và công cụ sao lưu. |
| `v0.3.0-preview` | Mốc đầy đủ gồm tài liệu bàn giao này. |

Lịch sử Git bắt đầu tại bản nhập mã. ZIP Windows 0.2.0 chỉ là bản phân phối với 12 mục. Không có mã 0.2.0 để kế thừa trọn vẹn. Đã dùng tài liệu ở `docs/0.2.0-reference.md` để dựng lại các chức năng liên quan. Không khẳng định tương đương tuyệt đối về giao diện, tính năng hoặc dữ liệu. Mã băm đầu vào ở `logs/inputs.sha256`. Không có dữ liệu cá nhân hoặc thông tin đăng nhập cần chuyển cho người nhận.

## 2. Mục tiêu và hành vi

- **Nhẹ khi không dùng**. Khung cửa sổ, thanh bên, menu và trang trống là Win32. Chỉ tạo WebView khi tải trang. Nạp dịch khi tạo WebView đầu tiên. Urban chỉ tải sau xác nhận cài đặt. Không khởi chạy Urban cùng cửa sổ thường, kể cả khi đã cài.
- **Tra nhanh**. Chọn chữ trên trang chính bằng chuột hoặc phím Shift và mũi tên. Dùng thẻ tại vùng chọn, bỏ nút Dịch, Ctrl+Shift+Y và đường dẫn mở Google Dịch. Ưu tiên từ điển Anh–Việt tại máy. Khi không có nghĩa, hỗ trợ tra từng từ ngoại tuyến cho 2–10 từ, dịch một lần hoặc tự dịch vùng chọn trong tài liệu hiện tại qua MyMemory. Không tải mô hình AI.
- **Urban**. Tiện ích → Urban VPN → Cài đặt. Sau xác nhận, tải CRX3 trên luồng riêng. Cửa sổ mới nạp bảng chính thức. Chọn quốc gia, kết nối và ngắt do giao diện Urban đảm nhiệm. Không có lệnh tự động bấm xác nhận điều khoản, không dùng API riêng của hãng. Nếu Urban đòi thêm thao tác Connect, người dùng thực hiện trong bảng. Nút Urban chỉ biểu thị đã có gói cài. Chưa chứng minh đổi IP.
- **Dữ liệu**. Tạo hồ sơ thử nghiệm mới. Không tự chép cookie, dấu trang hoặc kho 0.1/0.2. Hỗ trợ CSV Chrome do người dùng chọn và kho Windows DPAPI cục bộ. Không có đồng bộ tự động với Google. Cửa sổ Urban không mở được chức năng kho cục bộ.

## 3. Bản đồ mã

| Tệp | Vai trò |
|---|---|
| `src/main.rs`, `src/desktop.rs` | Tao, Wry, WebView2, tab, điều hướng, hàng đợi sự kiện, bảo vệ khi cho tab nghỉ. |
| `src/actions.rs`, `src/ui.rs` | Lệnh tiện ích, quyền, menu, thanh dọc 242/64, GDI, chế độ sáng tối. `actions.rs` được include từ desktop. |
| `src/lib.rs`, `guard.js`, `safe_to_sleep.js` | Chuẩn hóa URL, lọc lịch sử, giới hạn RAM, chọn tab lâu không dùng, tránh hủy tab đang nhập liệu. Hai tệp JS nằm trong src. |
| `src/privacy.rs`, `src/vault.rs`, `src/meter.rs` | Quyền WebView2, DPAPI, clipboard, đối chiếu tiến trình Windows theo yêu cầu. |
| `src/extension.rs`, `build.rs` | Tạo tài nguyên, đăng ký tiện ích MV3 qua Profile7. Bản GNU cần WebView2Loader.dll. |
| `extension/translate/` | Tiện ích hoàn chỉnh, manifest, mã thẻ, worker, chỉ mục và 446 tệp gzip. Dùng độc lập bằng cách nạp thư mục đã giải nén ở trình duyệt hỗ trợ MV3. |
| `src/provider.rs`, `src/urban.rs` | WinHTTP, kiểm tra CRX3, giới hạn quyền, giải nén, khóa giữa các tiến trình, chuyển đến cửa sổ Urban. |
| `assets/keys/` | Hai khóa công khai DER để kiểm tra chữ ký. Không phải bí mật. |
| `tools/dictionary.py` | Tạo lại dữ liệu từ bản công khai đã cố định theo commit và SHA-256. Không cần chạy để build từ bản ZIP. |
| `tools/checkpoint.py` | Đóng gói nguồn, lịch sử Git tùy chọn, phát hành GNU và kiểm tra CRC, SHA-256. |
| `tests/`, `examples/policy.rs`, `logs/` | Kiểm thử chính sách, kiểm tra gói công khai, kịch bản trình duyệt, phép đo mô phỏng và log thực chạy. |

### Từ điển và quyền riêng tư

Dữ liệu dẫn xuất theo CC BY-SA 4.0, mã ứng dụng MIT. Giữ ghi nguồn hiển thị trong Gió, thẻ tra và tệp ATTRIBUTION.txt khi sửa hoặc phân phối. Tập nguồn thichhoc-dict ở commit `4d6e92e8bcf8e3e762410c2b0a9f98fea8e62e5b`. Tra theo thứ tự UTF-16 trên `lex/index.json`, đọc một khối hoặc thêm một khối để theo chuyển hướng. Worker giữ tối đa hai khối dữ liệu trong bộ nhớ đệm của nó. Mỗi khối giải nén tối đa 49.128 byte JSON trước khi chuyển thành đối tượng. Đây không phải mức RAM tối đa của tiến trình.

Thẻ dùng Shadow DOM đóng. Nội dung trả về là văn bản. Kiểm tra sự kiện do người dùng tạo, vùng chọn và tài liệu còn hiệu lực, bỏ kết quả cũ. Bộ lọc trang nhạy cảm có giới hạn. MyMemory nhận nội dung và cặp ngôn ngữ trong truy vấn HTTPS GET sau khi cho phép, giới hạn 500 byte. Dịch vụ có thể ghi nhật ký và giới hạn theo IP. Không lưu đồng ý lâu dài. Khi có lỗi hạn mức, không tự gửi lại hoặc chuyển sang dịch vụ khác.

### Urban và ranh giới hồ sơ

Thư mục chính là `%LOCALAPPDATA%\GioBrowser\preview-03`. WebView2 của cửa sổ thường dùng `webview`. Dữ liệu nhà cung cấp ở `urban.crx`, `urban-addon` và `urban-profile\webview`. Cờ `--urban` dành cho cửa sổ riêng, chỉ làm việc với gói đã cài. `urban.lock` dùng khóa tệp hệ điều hành. Việc tồn tại của tệp khóa không đồng nghĩa cửa sổ vẫn chạy.

Gió kiểm tra ID `eppiocemhmnlbhjplcgkofciiegomcon`, hai proof RSA SHA-256 và chữ ký trên payload bằng ring. Cho phép cấu trúc 5.x từ 5.16.0, kiểm tra danh sách quyền, đường dẫn bảng và manifest MV3. Giới hạn tải 24 MiB, giải nén 80 MiB, tối đa 1.400 mục. Gói xác minh trước khi giải nén. Thư mục giải nén bỏ metadata dành cho kho, thêm khóa công khai để giữ ID, bỏ update_url để quản lý cập nhật thủ công. Không sửa mã JavaScript của hãng. Mỗi lần khởi động cửa sổ Urban, tạo lại thư mục từ CRX đã xác minh.

WebView2 hỗ trợ nạp tiện ích đã giải nén, thiếu các điểm vào giao diện kiểu Chrome. Gió điều hướng riêng đến `chrome-extension://eppiocemhmnlbhjplcgkofciiegomcon/popup/index.html`. Quyền, trang chào, tài khoản, API proxy hoặc hành vi popup có thể khác trên WebView2. Nếu phiên bản, quyền hoặc khóa ký thay đổi làm cài đặt bị từ chối, đối chiếu bản công khai mới và cập nhật kiểm thử trước khi nới danh sách. Xác minh được gói phát hành chính thức chưa bảo đảm nhà cung cấp an toàn với dữ liệu cá nhân. Không có cơ chế chặn lưu lượng khi proxy gián đoạn.

## 4. Build và kiểm tra lại

Mốc đã chạy dùng Rust 1.91.1, MinGW-w64 GCC 14 trên Linux, đích x86_64-pc-windows-gnu. Cargo tải các crate trong Cargo.lock khi cache trống. Không commit hoặc đóng gói target. Trên Windows, dùng Developer PowerShell có Windows SDK, MSVC x64 và Rust. Nhánh MSVC chưa được kiểm chứng ở mốc này.

```powershell
cargo test --locked
cargo build --release --locked
.\target\release\gio.exe
```

Biên dịch chéo Linux có x86_64-w64-mingw32-gcc, windres và Python 3.11 trở lên.

```bash
rustup target add x86_64-pc-windows-gnu
cargo fmt --check
rustfmt --edition 2024 --check src/actions.rs
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --release --locked --target x86_64-pc-windows-gnu
python3 tests/dictionary.py
```

Kiểm thử CRX tích hợp dùng biến GIO_TEST_CRX trỏ đến tệp Urban CRX3 chính thức công khai. Không cần tài khoản hoặc cấu hình Chrome cá nhân. Gói CRX không đi kèm. Các kiểm thử Python trình duyệt cần Playwright, phép đo cần thêm psutil. Đặt CHROMIUM trỏ đến Chrome for Testing để thử tiện ích thật. Dùng SCRIPT_ONLY=1 với Chrome Headless Shell để thử cùng mã JS và từ điển bằng cầu nối giả lập.

```bash
GIO_TEST_CRX=/path/to/urban.crx cargo test --locked --test package -- --ignored --nocapture
CHROMIUM=/path/to/chrome python3 tests/web_smoke.py
SCRIPT_ONLY=1 CHROMIUM=/path/to/chrome-headless-shell python3 tests/web_smoke.py
CHROMIUM=/path/to/chrome-headless-shell python3 tests/measure_policy.py
```

## 5. Cần kiểm tra thực tế trên Windows

| Thứ tự | Thao tác | Điều kiện đạt |
|---|---|---|
| 1 | Giải nén ZIP, kiểm tra SHA-256, mở gio.exe với WebView2 Evergreen x64. | Giao diện vẽ được ở 100%, 125%, 150% DPI. Tab trống chưa tải web. Chưa có nút Urban hoặc nút Dịch. |
| 2 | Từ thư mục nguồn chạy `python tests/local_page.py C:\Gio\gio.exe` với đường dẫn thực. Bôi đen browser, ran, thank you và trường thử nhạy cảm. | Thẻ tại vùng chọn. Nghĩa cục bộ hoạt động khi mất mạng, không bật tab, không hiện trên biểu mẫu mẫu. Dừng máy chủ thử bằng Ctrl+C. |
| 3 | Chọn câu mẫu vô hại, thử dịch một lần, bật tự dịch rồi rời trang. | Chỉ gửi sau đồng ý. Kết quả đúng vùng chọn hoặc báo hạn mức. Quyền tự dịch hết sau khi điều hướng. |
| 4 | Mở Tiện ích, hủy cài. Sau đó chỉ khi chấp nhận quyền nhà cung cấp, thử cài Urban. | Hủy không tải tệp. Đồng ý mới tải. Xem được chính xác tên tiện ích, bảng quốc gia và thao tác đồng ý của hãng. |
| 5 | So sánh IP công khai trước và sau khi chọn quốc gia trên một trang kiểm tra ở cửa sổ Urban, rồi kiểm tra cửa sổ thường, ngắt và gỡ. | Chỉ đánh dấu đạt khi IP đổi như mong đợi ở đúng cửa sổ, cửa sổ thường không đổi, gỡ không còn nạp tiện ích. Không ghi IP thật vào nhật ký bàn giao. |
| 6 | Dùng demo.csv, mở example.com qua HTTPS, kiểm tra lưu kho, clipboard và xóa. | Chỉ khớp đúng nguồn và cổng. Thay clipboard bằng nội dung khác phải giữ lại nội dung đó. |
| 7 | Cùng bộ trang trên Gió và Chrome, so sánh RAM sau 30 giây và 3 phút, thời gian mở lại tab nghỉ và biểu mẫu chưa lưu. | Ghi riêng cấu hình và số đo thật. Không dùng phép đo mô phỏng Linux làm kết quả Windows. |

## 6. Lưu mốc tiếp theo

Ghi phần thay đổi và kiểm tra vào WORKLOG.md, cập nhật HANDOVER.md. Từ thư mục nguồn chạy `python tools/checkpoint.py` để tạo ZIP có dấu thời gian dưới dist. Lệnh này lấy trạng thái hiện tại của các thư mục nguồn kể cả phần sửa chưa commit. Chỉ dùng `--bundle` khi cần thêm lịch sử **đã commit**. Kiểm tra dữ liệu riêng trước khi đóng gói mọi nhánh.

```bash
python3 tools/checkpoint.py --bundle --windows --name Full-Source --out dist/release-03
```

Tham số --windows dùng tệp GNU đã biên dịch, không tự build. Dùng thư mục đích mới cho mỗi lần đóng gói. Công cụ không ghi đè ZIP đã tồn tại. Chép ZIP đi cùng công việc, không chỉ chuyển tệp chạy. Chưa có kho từ xa được cấu hình cho bản này.

## 7. Tài liệu kỹ thuật

- [WebView2 Profile7 và giới hạn giao diện tiện ích](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7)
- [Định dạng CRX3 của Chromium](https://chromium.googlesource.com/chromium/src/+/main/components/crx_file/crx3.proto)
- [Urban VPN Proxy](https://chromewebstore.google.com/detail/urban-vpn-proxy/eppiocemhmnlbhjplcgkofciiegomcon) và [chính sách của hãng](https://www.urban-vpn.com/about-us/privacy/)
- [Từ điển thichhoc-dict](https://github.com/thichhoc-org/thichhoc-dict) và [đặc tả MyMemory](https://mymemory.translated.net/doc/spec.php)
