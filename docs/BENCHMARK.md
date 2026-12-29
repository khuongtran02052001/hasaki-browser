# Hasaki 1.2.0 · Chưa đo trên Windows

Không chạy benchmark ở đợt phát hành này. Không dùng dữ liệu cũ để kết luận nhanh hơn Chrome. Kịch bản đo cần dùng cùng máy, cùng trang, cùng phiên bản server và hồ sơ sạch, tách lần chạy lạnh khỏi lần có cache.

| Kịch bản | Chỉ số cần ghi |
| --- | --- |
| Mở lạnh một tab localhost | Từ lúc tạo tiến trình tới lần vẽ nội dung đầu, tổng working set cây tiến trình |
| 15 tab FE và Dev Dock | RAM và CPU sau 0, 21, 60, 180 giây, thời gian khôi phục tab |
| Vite 200 module | Thời gian tải trang, độ trễ HMR, số lần WebResourceRequested |

# Đo RAM với 20 tab cùng một địa chỉ

**Chưa có số đo Chrome và Gió trên Windows.** Bảng dưới là kiểm tra cơ chế bằng một engine trên Linux. Không dùng phần trăm này để quảng cáo mức tiết kiệm của trình duyệt.

## Mô phỏng từ bản 0.4.0

Số liệu dưới đây thuộc bản cũ. Bản 0.5.0 chưa thực hiện bài đo RAM.

Chrome Headless Shell 159.0.8154.112 trên Linux x64. Mỗi lượt có một trình duyệt mới, cùng một địa chỉ loopback, cùng HTML, 600 đoạn văn và mảng 6 MiB đã ghi dữ liệu trong từng trang. Không tải quảng cáo hay tài nguyên ngoài. Máy chủ Rust dùng chung với công cụ Windows. Đủ 200/200 xác nhận qua HTTP.

Mỗi lượt chờ ba giây rồi lấy bảy mẫu PSS của cây tiến trình trình duyệt, cách nhau khoảng 250 ms. Bảng dùng trung vị mỗi lượt, đơn vị MiB. PSS phân bổ trang nhớ dùng chung theo tỷ lệ. Không cộng RAM của Playwright, Python hoặc máy chủ. Thứ tự hai điều kiện đảo sau mỗi cặp. Không dùng các con số này để so sánh với Working Set trên Windows.

| Cặp | Đối chứng lúc đủ 20 | Đối chứng giữ 20 | Thử lúc đủ 20 | Thử còn 3 |
| --- | ---: | ---: | ---: | ---: |
| 1 | 806,84 | 806,85 | 806,97 | 271,25 |
| 2 | 807,39 | 807,39 | 808,00 | 272,23 |
| 3 | 805,26 | 805,26 | 806,77 | 271,06 |
| 4 | 807,36 | 807,36 | 807,11 | 271,52 |
| 5 | 807,78 | 807,78 | 806,14 | 271,36 |
| **Trung vị** | **807,36** | **807,36** | **806,97** | **271,36** |

Các lượt có mức khởi đầu gần nhau. Ở mốc sau, giữ ba trang giảm 536,00 MiB, tương đương 66,4% so với đối chứng còn 20 trang. Chênh lệch chủ yếu phản ánh việc giải phóng tài liệu. Trang thử cấp phát dữ liệu nhân tạo nên không đại diện cho YouTube, Gmail hay trang có video, biểu mẫu hoặc quảng cáo.

Trong nhánh thử, ví dụ policy20 gọi hàm candidates thật với 20 trang đủ điều kiện và giới hạn 3. Thời gian không hoạt động là đầu vào giả lập. Playwright đóng 17 trang theo danh sách Rust, không chạy mã WebView2, không giữ 17 đối tượng tab của Gió và không đo chi phí khôi phục. Nhánh đối chứng để nguyên 20 trang. Không có Chrome desktop, giao diện Windows, tiện ích hay các chính sách bộ nhớ của Chrome desktop trong phép thử này.

## Kiểm chứng trên Windows

Chạy Do-RAM-20-tab.exe cạnh gio.exe và WebView2Loader.dll. Cần Chrome bản cài chuẩn. Phiên mới không sử dụng dữ liệu cá nhân hiện có. Công cụ chỉ khởi động khi được mở, không theo dõi thường trực.

1. Dựng máy chủ giới hạn trên 127.0.0.1 ở cổng ngẫu nhiên, chỉ có tài liệu và đường xác nhận sẵn sàng. Mỗi lần chạy có mã phiên ngẫu nhiên. Hai trình duyệt dùng cùng địa chỉ trong một lượt chạy.
2. Chrome nhận 20 URL giống nhau trên dòng lệnh. Đủ 20 lần tải và 20 xác nhận mới mở Gió. Gió thăm đủ từng tab, không dùng tab chờ. Chờ đủ 40 lần tải cùng 40 xác nhận. Số lần tải không đảm bảo Chrome giữ đủ 20 tài liệu trong bộ nhớ sau đó.
3. Ở mốc A cả hai đã tải 20 trang, tự cho tab nghỉ của Gió đang tắt. Ở mốc B Gió chuyển sang Cân bằng, sử dụng cơ chế thăm dò và đóng WebView thật, còn 20 tab và 3 tài liệu. Chrome dùng cài đặt mới mặc định ở cả hai mốc.
4. Mỗi mốc ổn định thêm 5,5 giây. Chụp cây tiến trình hai PID gốc, cộng từng tiến trình con, bao gồm WebView2. Lấy bảy cặp hợp lệ, cách nhau khoảng một giây. Không tính công cụ đo, hồ sơ sẵn có hoặc trình duyệt đang mở từ trước. Thiếu dữ liệu sẽ thử lại trong giới hạn rồi dừng.
5. Nếu mọi tiến trình và cả hai mốc đều có Private Working Set thì so chênh lệch theo trung vị. Khi thiếu bộ đếm này, dùng Working Set cho cả hai mốc và không xếp hạng. Tránh tính nhầm bộ nhớ cam kết thành RAM thực. Chi phí GPU rời không nằm trong phép đo.
6. Dùng file kết quả từng lượt. So mốc A để đánh giá chi phí khi vừa tải đủ 20 trang. Mốc B cho biết đánh đổi giữa bộ nhớ và thời gian tải lại. Chrome được mở trước và Gió thường ở phía trước. Hai cửa sổ có vùng hiển thị khác nhau. Không suy rộng từ một máy hay một trang.

## Tái lập và dữ liệu

* Linux có Rust, Python 3.11+, psutil, playwright và Chrome Headless Shell. Đặt biến CHROMIUM trỏ vào tệp thực thi. Chạy python3 tests/measure20.py từ gốc dự án. Kết quả mới thay hai log đo trong thư mục logs của bản làm việc.
* Xem tests/benchmark.html, tests/measure20.py, examples/policy20.rs, examples/test_server.rs, src/measure.rs, src/windows_bench.rs, src/usage.rs, src/desktop.rs và logs/measure20.json.
* [Thông tin bộ đếm Windows](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2) và [API lấy bộ đếm](https://learn.microsoft.com/en-us/windows/win32/api/psapi/nf-psapi-getprocessmemoryinfo).
