# Nhật ký phát triển Gió 0.3.0

Các mốc theo thứ tự thực hiện, giờ Việt Nam. Không ghi nhật ký duyệt web của người dùng.

## 01 • 26/12/2026 • Xác định nguồn và chuẩn bị

- Gói Windows 0.2.0 có 12 tệp, khớp SHA256SUMS bên trong, chỉ có tệp chạy, DLL, tài liệu, ví dụ và giấy phép. Giữ bản mô tả tại docs/0.2.0-reference.md.
- Nhận ZIP nguồn 0.1.0 bổ sung, bắt đầu lịch sử Git cục bộ từ mã này. Không dịch ngược tệp chạy. Hai mã băm đầu vào ở logs/inputs.sha256.
- Dựng Rust 1.91.1, đích x86_64-pc-windows-gnu, gcc-mingw-w64 14, Chrome for Testing cho Linux. Kiểm tra chéo mã gốc thành công.
- Đọc manifest Urban VPN Proxy do Chrome Web Store phân phối, ID eppiocemhmnlbhjplcgkofciiegomcon. Bản quan sát 5.16.0, action.default_popup là popup/index.html, có proxy, tabs, management, scripting và quyền trên mọi trang. Chỉ lưu hai khóa công khai để xác minh. Không lưu bản cài của hãng.
- Tạo tools/dictionary.py và 446 khối dữ liệu CC BY-SA 4.0 từ thichhoc-org/thichhoc-dict. Có thể tra 285.438 khóa. Xem extension/translate/ATTRIBUTION.txt, logs/dictionary.txt.

## 02 • 27/12/2026 • Tích hợp

- Thay nội dung MV3 và gỡ hành động Google Dịch khỏi mã. Mở thẻ nghĩa trong Shadow DOM đóng, kiểm tra vùng chọn và trang nhạy cảm. Tự dịch chỉ có hiệu lực khi cho phép ở tài liệu hiện tại. Không cấp quyền clipboard hoặc lưu trữ cho tiện ích.
- Dùng Chrome Headless Shell 159.0.8154.112 với trang tổng hợp và cầu nối MV3 giả lập. 11 nhóm kiểm tra đạt, gồm dữ liệu từ điển thật, đổi vùng chọn, nhập liệu, hết hiệu lực đồng ý và không bật tab. Phản hồi MyMemory giả lập. Chrome for Testing đầy đủ bị chặn khi tạo socket trong môi trường Linux.
- Xác minh hai proof RSA/SHA-256 trên CRX3 công khai 5.16.0 bằng ring, kiểm tra manifest, đường dẫn và giới hạn giải nén. Thử thay đổi bốn vị trí trong gói, cả bốn đều bị từ chối. Không chạy mã bên thứ ba trong kiểm thử.
- Thêm trình cài WinHTTP trên luồng riêng, nút Urban có điều kiện, cửa sổ dùng hồ sơ riêng, khóa liên tiến trình và chức năng gỡ dữ liệu. Giao diện chọn quốc gia thuộc nhà cung cấp. Chưa thử VPN thật.
- Tích hợp tab dọc, sidebar thu gọn, sáng tối, quản lý bộ nhớ tự động, xếp URL chờ, khiên bảo mật và lịch sử DPAPI tùy chọn. 21 kiểm thử Rust mặc định đạt trên Linux, kiểm tra biên dịch Windows x64 đạt. Chưa chạy trên Windows.

## 03 • 27/12/2026 • Kiểm thử mở rộng và bàn giao

- Tái sử dụng cửa sổ Urban đang chạy. Bổ sung thông báo khi WebView2 báo điều hướng bảng thất bại, điều chỉnh lại thanh địa chỉ khi tải và gỡ, giới hạn giao tiếp giữa các cửa sổ ở lệnh mở bảng.
- Cải thiện vị trí thẻ, ưu tiên phía trên khi đủ chỗ. Kiểm tra thẻ trong giao diện tối và vùng nhìn 360 × 620.
- Thử GET MyMemory trực tiếp bằng câu tiếng Anh tổng hợp. Máy build nhận HTTP 429. Đã xử lý lỗi hạn mức ngay trong thẻ và bổ sung tra từng từ trên máy cho 2–10 từ. Không bắt buộc có kết nối để tra từ điển.
- Thêm kiểm tra phản hồi đến trễ, lỗi mạng, giới hạn 500 byte, thu hồi quyền và tra riêng từng từ. Kiểm tra đủ mọi chuyển hướng trong 446 khối.
- Chạy lại kiểm thử CRX với biến GIO_TEST_CRX trỏ tới bản 5.16.0 công khai sau một lần chạy thiếu biến. Mã thử yêu cầu rõ tệp đầu vào. Không đưa CRX của nhà cung cấp vào bản phát hành.
- Chạy lại Rustfmt, Clippy, kiểm thử và build phát hành Windows x64. Bổ sung thông báo giấy phép Rust, CMUdict và WordNet. Kiểm tra tệp PE, danh sách thư viện nhập và 451 tài nguyên tiện ích nhúng nguyên vẹn. Log chỉ chứa dữ liệu mẫu và số liệu build.
- Bổ sung công cụ sao lưu ZIP có kiểm tra mã băm, tùy chọn Git bundle và máy chủ thử cục bộ chỉ phục vụ hai trang mẫu. Mã ứng dụng chốt ở commit 8358291.

### Kết quả kiểm tra

| Nhóm | Kết quả | Log |
|---|---|---|
| Rust trên Linux | 22 kiểm thử mặc định và 1 kiểm thử tích hợp gói có chữ ký đều đạt | logs/rust.txt |
| CRX3 | Xác minh hai proof, ID, kiểm tra gói bị sửa | logs/crx.txt |
| Dữ liệu | 147.218 từ gốc hoặc cụm, 138.220 chuyển hướng, 285.438 khóa. Không có chuyển hướng thiếu đích | logs/dictionary-test.txt |
| Thẻ dịch | 16 nhóm đạt trong Headless Shell. Cầu nối MV3 và MyMemory giả lập | logs/web-headless.txt |
| MyMemory trực tiếp | HTTP 429 từ máy build. Chưa xác nhận dịch trực tuyến thành công | logs/online.txt |
| Clippy Windows | Đạt với cảnh báo coi là lỗi | logs/clippy.txt |
| Build Windows | Release x64 thành công. Bốn tệp kiểm thử Windows biên dịch thành công, chưa chạy trên Windows | logs/release.txt, logs/windows-tests-compile.txt |
| Kiểm tra tĩnh | PE32+ GUI x64, DLL x64, tài nguyên nhúng đầy đủ, không còn đích mở Google Dịch | logs/binary.txt, logs/embed.txt |

### Thử nghiệm bộ nhớ có giới hạn

Chrome Headless Shell 159.0.8154.112 trên Linux, ba lượt tải 12 trang dựng sẵn, mỗi trang có 600 đoạn văn và 6 MiB dữ liệu. Kịch bản dùng chính sách Rust chọn 9 tab để Playwright đóng rồi đo lại PSS. Mỗi số là trung vị ba mẫu trong một lượt.

| Lượt | 12 trang (MiB) | Còn 3 trang (MiB) |
|---|---:|---:|
| 1 | 455,0 | 245,7 |
| 2 | 457,0 | 247,7 |
| 3 | 456,2 | 246,8 |
| Trung vị | 456,2 | 246,8 |

Đây là phép thử cơ chế cho tab nghỉ trên dữ liệu tổng hợp. Không đo khung Win32, WebView2, tiện ích Urban hay đối đầu với Chrome trên Windows. Log gốc tại logs/measure.txt.

### Việc còn mở

- Chạy trực tiếp Gió trên Windows, xác nhận nạp MV3, tình huống co giãn và DPI, đăng nhập, trình quản lý tệp tải về, DPAPI, clipboard và độ trễ khi chuyển tab.
- Kiểm chứng bảng chọn quốc gia, thao tác cần thiết sau khi chọn và thay đổi IP thật ở hồ sơ Urban. Gió không tuyên bố đã kết nối.
- Xác nhận phản hồi dịch thật khi MyMemory có hạn mức. Không đồng bộ trực tiếp Google Password Manager.
- Bản thử chưa ký số, chưa kiểm toán an toàn hoặc kiểm tra cập nhật cho mọi bản Urban mới. Không có máy chủ lưu mật khẩu riêng của Gió.
