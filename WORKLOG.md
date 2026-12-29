# 2026-12-30 · Hasaki 1.2.4

- Lưu phiên riêng từng hồ sơ, chỉ tải tab đang xem khi mở lại. Ctrl+Shift+T và ⌘⇧T khôi phục tối đa 25 tab theo đúng vị trí. Lọc URL nhạy cảm và xóa tệp phiên khi xóa lịch sử.
- Windows có tab ghim cố định, biểu tượng âm thanh và tắt tiếng, nhân đôi, cuộn hoặc tách tab, gợi ý nội tuyến, tìm trong trang, huy hiệu zoom và cửa sổ tải tệp GDI+. Đồng bộ màu WebView2 với giao diện, tái dùng cọ và bút, giới hạn vùng vẽ lại khi di chuột và kéo.
- Ctrl+K tìm TCP LISTEN cục bộ, không mở kết nối thử. Một lần đo qua Wine là 3,04 ms. Chia khung hỗ trợ 50/50, Mobile và Tablet.
- Kiểm định 1.2.4 trên Mac Apple Silicon đạt 133 PASS qua Wine cho target MSVC và 113 PASS trên macOS, 0 lỗi, 3 bài bỏ qua mỗi bộ. Chạy riêng bài nâng cấp 1.2.3 qua Wine với ZIP thật, PASS. Python 12 PASS, fmt và Clippy hai target PASS. Hai bản macOS qua kiểm tra chữ ký, kiến trúc, plist và smoke khôi phục phiên với WebKit.
- `gio.exe` 9121792 byte. `verify_release.py` PASS cả EXE và ZIP. Hai smoke test standalone và SSO đều exit 1 trước khi khởi chạy vì cần Windows. Chưa đo độ mượt trên máy Windows. Xem [bàn giao](HANDOVER.md) và [ghi chú phát hành](docs/releases/1.2.4.md).
- Giữ nguyên chính sách ký mã và kiểm tra an toàn. Quy trình phát hành trên Mac đồng bộ phiên bản và hai SHA-256 của Cask trước khi tạo draft.

# 2026-12-29 · Hasaki 1.2.3

- Tách mã trình duyệt từ 1.2.2 thành dự án độc lập. Updater, đóng gói và phát hành cùng dùng kho hasaki-browser, tag browser-vX.Y.Z.
- Giảm số lần vẽ khi kéo tab, dùng lại tài nguyên GDI+, căn Dev Dock và WebView theo chung biên pixel, kiểm tra vòng đời timer và thao tác đóng mở.
- Dùng cùng vùng khóa khi kiểm tra nhiều cửa sổ và bàn giao bộ cập nhật Windows. Bổ sung lựa chọn ký số và kiểm tra toàn bộ tệp trên draft. Kết quả thực thi nằm trong [HANDOVER.md](HANDOVER.md).

## Lịch sử trước khi tách kho

Các đường dẫn và quy trình cũ bên dưới chỉ dùng để đối chiếu lịch sử.

# Hasaki Browser 1.2.0 · Windows x64

**Ctrl+Shift+F** mở menu Frontend. Dùng **Ctrl+Shift+R** để tải lại bỏ cache, **Ctrl+K** để tìm máy chủ local, **Ctrl+Shift+D** để mở Dev Dock. Gõ `fe` trong bộ lọc Console để tìm lỗi và thông báo React, Next.js, Vite, hydration.

- Chia đôi một trang loopback để xem cùng URL trong hai WebView. Khung phụ mô phỏng 390 × 844. Cả hai nhận HMR từ máy chủ. Chọn lại để đóng.
- Tab container dùng tên 1–24 ký tự ASCII gồm chữ, số hoặc dấu gạch ngang. Cùng tên dùng chung dữ liệu web trong một hồ sơ. Tên khác có kho cookie riêng.
- Chọn đo CSS rồi di chuột. Giữ Shift để xem nền, nhấn 1/2/3 để sao chép HEX/HSL/OKLCH, E để hút màu khi runtime hỗ trợ, Esc để thoát.
- Chụp PNG toàn trang hoặc phần tử theo CSS selector vào thư mục hồ sơ. Giới hạn dưới 64 triệu pixel.
- Slow 3G, Offline, CPU ×4 và tắt cache áp dụng cho tab. Khôi phục trong cùng menu. Sửa storage bằng khóa, để trống giá trị để xóa. Trình sửa cookie dùng document.cookie, không đọc cookie HttpOnly.
- AI tắt khi khởi động bình thường. Xem [cấu hình Dev và 18 lệnh MCP](tools/mcp_bridge/README.md). Chỉ dùng trang thử nghiệm cục bộ.

# Hasaki Browser 1.1.2 · 2026-12-29

- Đưa Muse cục bộ và Urban VPN có chữ ký vào menu **Tiện ích** của từng hồ sơ Windows. Hồ sơ trống không nạp hai tiện ích này. Gỡ dọn bản cài, tắt giữ mục để bật lại. Xóa hồ sơ dọn cả dữ liệu WebView2. Không nhập tự động từ cửa sổ Urban cũ.
- Kiểm định trên Mac Apple Silicon bằng Rust 1.91.1. Định dạng, 6 bài Python, 93 bài Rust mặc định trên mỗi kiến trúc Mac, build và Clippy hai kiến trúc đều đạt. Trên arm64, 96/96 đạt khi thêm CRX3 Urban 5.16.0 thật và ZIP 1.1.2. Đã sửa bài thử cập nhật ZIP Windows vốn chọn gói theo máy chạy test.
- MSVC x64 đạt Clippy, biên dịch 12 chương trình test và kiểm tra PE, ZIP, từ điển. Lệnh thực thi test Windows thiếu Wine. Chưa chạy smoke WebView2 trên Windows. Muse được kiểm tra bằng gói mẫu.
- `gio.exe` tăng từ 8.947.712 lên 8.961.536 byte (+13.824 byte). Dùng pipeline local với `--platform windows` để phát hành browser-v1.1.2.

# Hasaki 1.1.0 · Tiện ích theo hồ sơ và macOS

Nền mã là main `47d2b62` (1.0.2). Windows vẫn dùng Wry đã vá trong vendor, chạy bằng gio.exe. macOS dùng Wry 0.57.0 từ registry, Tao và AppKit. Mã chung trong thư viện Rust gồm dữ liệu Dock, Scene, hồ sơ, gợi ý, tìm nhanh và chọn gói cập nhật.

- Windows quản lý `extensions.json` trong từng hồ sơ. ID thư mục ổn định tách khỏi ID WebView2 trả về. Không quét thư mục của hồ sơ khác. Kiểm thử ZIP, tên thiết bị, liên kết, đường dẫn, kích thước, MV2, MV3 và xóa hồ sơ tại tests/addons.rs. Smoke kiểm tra dấu hiệu thực thi script trên cùng origin ở hai hồ sơ.
- macOS dùng src/macos/native.m cho AppKit, Keychain, WKUserScript tách biệt và WKContentRuleList. Chạy cargo test và Clippy trên từng CPU, sau đó `cargo build --release --locked --bin gio --target aarch64-apple-darwin` và `python tools/macos.py arm64`. Với Intel dùng x86_64-apple-darwin và x86_64. Dùng máy Mac có Xcode. Tạo lại ICO và ICNS bằng tools/icon.py.
- Kiểm tra thủ công phím tắt, chế độ hệ thống, Keychain, CAPTCHA và cập nhật trên bản sao ứng dụng. Không coi cross-check Rust trên Linux là kiểm thử AppKit. Không có chứng chỉ Developer ID trong kho.
- CI kiểm tra PR trước merge. Chỉ publish bản chính khi Windows và cả hai kiến trúc Mac đạt. Giữ gói Gio trùng byte với Hasaki Windows cho trình cập nhật cũ. Không ghi đè tag đã tồn tại.

# Hasaki Browser 1.0.0 Final · 28/12/2026

- Dùng main `c240c50` của Gió 0.6.6. Tách tên hiển thị và icon Hasaki khỏi các tên tệp, thư mục, định danh và hợp đồng cập nhật cũ.
- Dùng bảng màu sáng và tối, logo H, dải profile, thanh địa chỉ, các nút trạng thái, trang tab mới và bảng Proxy & DNS theo mẫu Stitch. Bổ sung bảy ảnh dựng từ bộ vẽ chung.
- Thêm chuyển tab, nội suy màu hover, hiệu ứng vào bảng, kiểm tra cài đặt animation Windows và thu hồi timer. Không giữ bitmap nền cho hiệu ứng. Kiểm tra chiều cao tab, kích thước bảng và thời điểm dừng.
- Thêm đăng ký trình duyệt cho tài khoản hiện tại, chuyển URL sang Mặc định, mở tệp HTML cục bộ và tạo lối tắt theo lựa chọn. Bài smoke chạy thêm một lượt mở liên kết khi hai hồ sơ cùng hoạt động.
- CI giữ tự tăng phiên bản. Từ 1.0.0 phát hành Final. Kiểm tra tiêu đề, kênh phát hành, số lượng, tên, kích thước và SHA-256 của gói sau khi tải lên. Trạng thái kiểm định Windows nằm trong Actions của commit phát hành.

# Gió Browser 0.6.3 • 28/12/2026

1. Giới hạn hình tab trong dải 38 DIP và dành sẵn chiều rộng cho nút đóng. Vẽ lại khi đổi kích thước. Giảm các nút chữ trên thanh địa chỉ và thêm chú thích khi rê chuột.
2. Dùng chung bảng Win32/GDI+ cho menu ⋮, hồ sơ, tiện ích, danh sách tab và menu ngữ cảnh. Hiện phím tắt, trạng thái, nhóm lệnh và thao tác quay lại. Giữ lệnh cập nhật trong cửa sổ thường.
3. Neo Proxy và DNS dưới thanh địa chỉ ở mép phải. Chọn trực tiếp kiểu proxy và nhà cung cấp DNS. Hủy giữ nguyên cấu hình đã lưu.
4. Dựng thẻ lối tắt từ dấu trang và địa chỉ HTTPS có sẵn. Cập nhật bản xem trước, kiểm thử dải tab, menu dài, DPI, bàn phím và kiểm thử giao diện Win32.

# Gió Browser 0.6.2 • 28/12/2026

1. Nhận phím tắt trên khung chính từ tab đầu. Khi kích hoạt lại cửa sổ, cập nhật vùng vẽ và vị trí WebView, khôi phục focus mà không chọn lại toàn bộ văn bản.
2. Giới hạn khung phóng to theo vùng làm việc. Tô nền vùng chuyển từ tab mới sang trang web, căn mép dải tab theo pixel và loại vùng cửa sổ con khỏi lượt vẽ.
3. Hủy Proxy, Tìm nhanh và xác nhận đóng khi bấm ngoài hoặc đổi ứng dụng. Bấm ngoài không kích hoạt nút đóng hay áp dụng thay đổi.
4. Xử lý khi tiến trình WebView2 dừng, giữ URL và cho phép tải lại. Lưu một dòng chẩn đoán cục bộ. Chưa xác định được nguyên nhân sự cố thoát ứng dụng ban đầu từ ảnh.
5. Bổ sung kiểm thử định tuyến bàn phím, phân loại lỗi, bố cục khi chuyển tab, màn hình tải lại và kiểm tra cửa sổ thật bằng thông điệp Win32. Dựng lại ảnh sáng, tối từ mã vẽ.
6. Tự tăng phiên bản vá sau mỗi push của Gió vào main khi số chưa đổi. Ghi lại bản nguồn dùng để build, đồng bộ Cargo.lock và kiểm thử chạy lại trên kho Git tạm.

# Gió Browser 0.6.1 • 28/12/2026

1. Giữ một hồ sơ mặc định, thêm thao tác xóa có kiểm tra khóa. Dùng cùng biên tab cho trạng thái chọn và rê chuột, nối chân tab với thanh địa chỉ. Dựng lại hai ảnh bằng example preview.
2. Bổ sung gợi ý cục bộ có giới hạn 10 dòng bằng Win32/GDI+, điều hướng chuột và phím.
3. Bỏ qua URL tiện ích, panel và toàn bộ cửa sổ Urban trong bộ lọc. Giữ môi trường tiện ích và tính lại vùng panel theo thanh dấu trang.
4. Đưa proxy, DNS và kiểm tra IP của kết nối đang dùng lên thanh điều hướng. Thay đổi môi trường đang chạy có bước xác nhận mở lại.
5. Dùng một timer hiệu ứng theo nhu cầu, hoạt ảnh mở/đóng tab và hộp xác nhận sáng/tối với mặc định giữ lại.
6. Lấy PNG từ GetFavicon, giải phóng khi nghỉ/đóng, hiển thị vòng tải và đổi Reload thành Stop trong lúc tải.

Đã kiểm tra định dạng, kiểm thử logic trên Linux và Clippy cho MSVC. CI Windows kiểm tra thêm bitmap theo DPI, PE, đóng và hủy hộp thoại, cô lập hồ sơ và ZIP một EXE. Danh sách kiểm tra thủ công trong HANDOVER.md bao gồm kết nối VPN và DNS thực tế.

# Gió Browser 0.6.0 • 27/12/2026

1. Thay thanh bên bằng tab ngang và khung DWM. Kiểm thử hit-test, DPI 100/125/150%, 650×420 và nút cập nhật. Dựng lại hai ảnh xem trước.
2. Thêm hồ sơ tách thư mục, proxy và tùy chọn DoH. Kiểm thử tên không hợp lệ, tham số proxy, cấu hình lưu và đọc. Bài thử Windows kiểm tra cùng origin ở hai hồ sơ.
3. Thêm adblock 0.14.0 với filter nén, bộ đếm từng trang và ngoại lệ theo hồ sơ. Kiểm thử loopback, tracker và HTTP theo origin.
4. Thêm Ctrl+K và Ctrl+Shift+B native. Kiểm thử lọc 50 tab, tab ngủ, dấu trang, lịch sử và vùng tràn.
5. Thêm F12/Ctrl+Shift+I, chỉ báo RAM theo nhóm tiến trình và lối tắt nghỉ tab nền. Giữ nguyên lex, DPAPI, CRT tĩnh, xác minh gói và rollback.

Đã chạy kiểm thử logic và Clippy target MSVC sau từng bước. Bản cuối qua 52 bài mặc định trên Linux. Mọi bản phát hành phải qua CI Windows, kiểm tra PE, smoke test và xác minh ZIP trước khi công bố. Không dùng ảnh dựng để kết luận về RAM thực tế.

# Gió Browser 0.5.2 • 27/12/2026

- Đổi CI sang MSVC x64 với CRT tĩnh. Nhúng icon, manifest phiên bản, PerMonitorV2 và giấy phép. ZIP chỉ còn gio.exe.
- Trình cập nhật xác thực một EXE, sao lưu .old, khôi phục khi mở lỗi và dọn loader cũ sau khi mở thành công. Cần thay tay một lần từ 0.5.1.
- Thêm kiểm thử ZIP sai, rollback, hồ sơ, DLL cũ và phân trang. Kiểm tra trên Linux đạt 45 bài mặc định, Clippy sạch và 446 khối từ điển nguyên vẹn.
- CI Windows kiểm tra import PE, chạy riêng EXE với trang thử WebView2 rồi đối chiếu ZIP và digest khi phát hành.

# Gió Browser 0.5.1 • 27/12/2026

## Thay đổi

- Kiểm tra GitHub Releases cho Gió trên luồng nền, dùng lại WinHTTP và các thư viện có sẵn. Giữ cập nhật Urban độc lập.
- Thêm nút mũi tên, chấm đỏ, phần trăm tải, kiểm tra thủ công và một lần xác nhận trước khi khởi động lại.
- Xác minh tên, nguồn, kích thước, SHA-256, tệp Windows x64 và phiên bản trong manifest. Sao lưu, thay các tệp cần thiết và khôi phục nếu thao tác thất bại.
- Đồng bộ phiên bản từ Cargo. Thêm workflow Windows cho tag browser-v và tùy chọn đóng gói riêng ZIP Windows.

## Kết quả

| Phép kiểm tra | Kết quả |
| --- | --- |
| Rust trên Linux | 44 phép thử mặc định đạt. Hai phép thử cần dữ liệu ngoài được tách riêng. |
| ZIP nâng cấp | Đạt thêm một phép thử với gói Windows 0.5.1 biên dịch riêng. Mô phỏng API và lệnh mở lại. Kiểm tra đúng các tệp đã thay và tệp dấu trang mẫu. |
| Gói Urban có chữ ký | Không chạy lại phép thử tùy chọn cần CRX riêng. |
| Giao diện | Đạt kiểm thử vùng bấm cả chấm đỏ, sáng và tối, 650–1920 px, có và không có nút Urban. |
| Build | Rust 1.91.1, MinGW-w64 GCC 14 POSIX, Windows x64 GNU. Clippy sạch trên Linux và Windows target. Biên dịch bộ kiểm thử Windows với --no-run. |
| Dữ liệu | Xác nhận 446 khối từ điển và 451 tài nguyên dịch được nhúng vào gio.exe. |
| Workflow | actionlint 1.7.7 đạt. Chưa chạy trên GitHub. |
| Dịch vụ trực tiếp | Lượt truy cập công khai tới kho và API Releases trả 404. Chưa thử xác thực kho riêng hay chạy trình duyệt trên Windows thật. |

Tài liệu dùng bản 0.5.0 nằm trong [HANDOVER.md](HANDOVER.md). [Nhật ký 0.4.0](docs/0.4.0/WORKLOG.md) và các log đo RAM của 0.4.0 được giữ lại để đối chiếu.

## 0.5.1

- Chuyển kênh cập nhật sang kho phát hành công khai riêng.
- Đồng bộ phiên bản Cargo và kiểm thử URL.
- Fix CI: lấy WebView2Loader.dll x64 từ webview2-com-sys đúng phiên bản khóa.
- Phát hành ZIP qua RELEASES_TOKEN, giữ mã nguồn riêng tư ở phiên bản này.
