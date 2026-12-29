# Gió 0.4.0 • Nhật ký phát triển ngày 27/12/2026

## 01. Nền 0.3.0

Giữ bản phát hành và lịch sử đến cb6afcf. Lưu hồ sơ cũ trong docs/0.3.0 và logs/0.3.0. Không chạm dữ liệu người dùng. Mục tiêu lần này là cải thiện giao diện, xử lý Urban, ngăn mất tab và đo 20 tab cùng một địa chỉ.

## 02. Bảng Urban và xác nhận đóng

* Chuyển popup từ tab thường sang WebView bên phải trong tiến trình riêng. Dùng ID trả về bởi WebView2 khi nạp gói đã xác minh. Điều hướng bảng chỉ cho phép đúng trang popup, tham số và phần sau dấu thăng.
* Mở lại bảng từ phiên chính. Thu hồi WebView bảng khi ẩn. Theo dõi lỗi điều hướng và trạng thái hiển thị sau 15 giây. Dùng mã lần mở để bỏ qua callback cũ.
* Đưa trang Windows chính thức của Urban vào mục Tiện ích. Chỉ mở theo thao tác người dùng. Chưa có Windows để xác nhận bảng hoặc kết nối.
* Hỏi trước khi bỏ tab cuối hoặc đóng cửa sổ. Nút mặc định giữ cửa sổ.
* Dùng chung thư mục tiện ích từ điển chỉ đọc của Gió giữa hai hồ sơ thay vì tạo bản mới trong thư mục Urban. Giữ cách tra theo khối. Không xóa thư mục từ điển cũ của 0.3.

## 03. Giao diện

* Dựng lại giao diện dùng chung hình học Rust giữa Windows GDI+ và bản xem trước SVG. Bổ sung ô tìm kiếm trung tâm dùng lại EDIT thật, phím tắt, đường tắt nhanh, chế độ tối và thanh tab tự thu.
* Minh họa nền vẽ theo kích thước cửa sổ, không tải tài nguyên ngoài. Khi đang xem web chỉ vẽ thanh bên và thanh địa chỉ. Bộ đệm GDI chia dải cao 192 px logic ở vùng nền.
* Kiểm tra bố cục nhiều cỡ cửa sổ, hai chủ đề và khi hiện bảng bên. Kiểm tra thủ công bản dựng vector. Chưa chụp hoặc chạy GDI+ trên Windows.

## 04. Công cụ đo và thí nghiệm

* Bổ sung chương trình Rust do-ram-20-tab.exe, trang cục bộ và chế độ thử riêng của gio.exe. Chỉ dùng địa chỉ loopback và hai hồ sơ mới. Đo theo cây PID, kiểm tra đủ lượt tải, từ chối so sánh thiếu dữ liệu. Xem docs/BENCHMARK.md.
* Đã chạy 5 cặp luân phiên với Chrome Headless Shell 159.0.8154.112. Cả 200 lượt dùng một địa chỉ do máy chủ Rust phục vụ. Trung vị ở mốc sau là 807,36 MiB khi giữ 20 trang và 271,36 MiB khi mô phỏng đóng 17 trang. Chênh lệch 536,00 MiB, khoảng 66,4%. Dữ liệu trong logs/measure20.json và logs/measure20.txt.
* Đây là phép thử một engine trên Linux. Chưa chạy Chrome desktop, gio.exe hoặc bộ đo Windows. Chưa đo thời gian phục hồi tab, GPU rời hay mức dùng trên các trang thực.

## 05. Kiểm tra lần cuối và điều chỉnh

* Gắn manifest Windows, cập nhật biểu tượng ứng dụng, màu thẻ dịch và giao diện xác nhận bằng TaskDialog. Ô tìm kiếm dùng chung EDIT với thanh địa chỉ. Ctrl+F4 dùng chung xử lý với Ctrl+W.
* Nút dự phòng trong thông báo lỗi Urban mở trang chính thức sau khi người dùng chọn. Nếu runtime không cho kiểm tra DOM thì giữ bảng, không tự suy ra lỗi hoặc trạng thái VPN. Hoãn thiết lập từ điển khi chỉ mở bảng Urban.
* Khi nâng từ 0.3 và đã có tiện ích riêng, giữ nguyên đường dẫn trong hồ sơ Urban để không đăng ký hai ID do khác đường dẫn. Chỉ hồ sơ mới dùng chung thư mục từ điển. Thêm khóa khi triển khai dữ liệu và kiểm thử chuyển phiên bản.
* Đã qua 31 kiểm thử Rust trên Linux, gồm 10 kiểm thử thư viện, 18 nghiệp vụ, 2 bố cục và 1 gói Urban chính thức có kiểm tra bản bị thay đổi. Gói 5.16.0 chỉ được kiểm tra tĩnh, không đóng gói vào ZIP. Xem logs/rust.txt.
* Đạt 16 nhóm kiểm tra giao diện dịch trên DOM thật trong Chrome Headless Shell với cầu nối MV3 và MyMemory mô phỏng. Kiểm tra 285.438 khóa của 446 khối. Xem logs/web-headless.txt và logs/dictionary-test.txt.
* Đạt rustfmt, Clippy với cảnh báo là lỗi, biên dịch bộ test Windows không chạy và tạo hai EXE x64. Kiểm tra định dạng PE, manifest, DLL, 451 tệp dịch nhúng và trang đo nhúng. Xem logs/binary.txt, logs/clippy.txt, logs/release.txt và logs/windows-tests-compile.txt.
* Xem trước sáng và tối trong docs/preview-light.png và docs/preview-dark.png dùng cùng nguồn bố cục Rust với giao diện. Chưa xác nhận hiển thị GDI+ trên máy Windows.

## 06. Khôi phục và bước kiểm tra còn lại

Mốc 6271051 chứa bảng Urban và chính sách đóng. Mốc 873aee7 chứa giao diện. Mốc f396550 chứa công cụ đo, cập nhật giao diện và xử lý nâng cấp. Bản sao giữa chừng Gio-0.4.0-Checkpoint-01.zip có lịch sử đến 873aee7. Bản cuối dùng Gio-0.4.0-Full-Source.zip cùng thẻ v0.4.0-preview. Tài liệu HANDOVER.md ghi cách khôi phục, build, thử thực tế và giới hạn. Bản chạy chưa ký số. Chưa kiểm toán bảo mật, chưa có Chrome Sync trực tiếp, chưa dùng API Cambridge.
