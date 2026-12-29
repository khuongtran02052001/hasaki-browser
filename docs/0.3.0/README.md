# Gió Browser 0.3.0 • Windows x64

**Bản thử.** Dựa trên mã nguồn Gió 0.1.0 do người dùng cung cấp, kế thừa Ferrite (MIT). Một số tính năng 0.2.0 được dựng lại từ tài liệu. Đã biên dịch chéo ứng dụng Windows trên Linux. Chưa chạy trên Windows hoặc xác nhận đổi IP qua Urban. Tệp EXE chưa ký số.

## Mở trình duyệt

1. Giải nén toàn bộ gói Windows. Để `gio.exe` cạnh `WebView2Loader.dll` rồi mở `gio.exe`. Cần [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section) x64 trên Windows 10/11. DLL đi kèm chỉ làm nhiệm vụ nạp runtime.
2. Dùng **Ctrl+L** để nhập địa chỉ hoặc tìm kiếm qua Google. Tab trống chưa tạo WebView. Khi mở trang web đầu tiên, Gió chép tiện ích và bộ từ điển vào hồ sơ ứng dụng, sau đó đăng ký với WebView2.
3. Hồ sơ của bản thử nằm ở `%LOCALAPPDATA%\GioBrowser\preview-03`. Tách biệt với hồ sơ Gió 0.1/0.2 và Chrome. Dấu trang, phiên đăng nhập và mật khẩu cũ không tự chuyển. Giữ nguyên thư mục của các bản cũ để có thể quay lại.

## Tra ngay trên trang

Bôi đen **browser**, **ran** hoặc **thank you** trên một trang web thông thường. Thẻ hiện ngay cạnh vùng chọn, có nghĩa Anh–Việt và IPA, từ loại khi từ điển cung cấp. Dùng **Esc**, cuộn trang hoặc bấm ra ngoài để đóng. Có hỗ trợ chọn chữ với Shift và phím mũi tên. Đã bỏ nút Dịch, lệnh Ctrl+Shift+Y và luồng Google Dịch mở tab mới.

- **Ngoại tuyến**. Có 285.438 khóa tra cứu, gồm 147.218 từ gốc và cụm từ cùng 138.220 chuyển hướng. Từ điển không dịch trọn mọi câu. Với đoạn tiếng Anh từ 2 đến 10 từ chưa có nghĩa, bấm **Tra từng từ ngoại tuyến** để xem nghĩa rời mà không gửi đi.
- **Dịch một lần** gửi riêng văn bản chọn và cặp ngôn ngữ tới MyMemory qua HTTPS, tối đa 500 byte UTF-8. Dịch vụ nhận được IP và có hạn mức. Trường hợp quá tải, thẻ báo lỗi ngay tại chỗ. Không gửi URL trang cho MyMemory. Không chọn bí mật, thông tin tài khoản hay dữ liệu công việc nhạy cảm.
- **Tự dịch vùng chọn** cho phép gửi các vùng chọn chưa tra được trong tài liệu hiện tại. Dừng bằng **Tắt dịch tự động**, tải lại hoặc điều hướng. Gió không lưu quyền này vào đĩa. Từ có sẵn vẫn ưu tiên dữ liệu cục bộ.
- Chỉ chạy ở trang chính HTTP(S), bỏ qua ô soạn thảo, một số trang đăng nhập và trang có trường mật khẩu, OTP hoặc thẻ thanh toán nhận biết được. Một số ứng dụng, iframe, PDF hoặc trang có biểu mẫu ẩn có thể không hiện thẻ. Bộ lọc không thể nhận biết mọi nội dung nhạy cảm.
- Nguồn mặc định là Anh. Dịch trực tuyến có suy đoán thêm một số ngôn ngữ theo chữ viết và thuộc tính ngôn ngữ của trang. Kết quả có thể sai khi trang trộn nhiều ngôn ngữ.

## Urban VPN Proxy tùy chọn

1. Mở **Tiện ích → Urban VPN · Cài đặt…** hoặc **Ctrl+Shift+E**. Gió chưa tải Urban khi chỉ mở menu. Đọc quyền trước khi chấp nhận. Tính năng của hãng dành cho người từ 18 tuổi.
2. Sau khi xác nhận, Gió tải gói từ Chrome Web Store, kiểm tra hai chữ ký, ID, phiên bản, quyền và đường dẫn giải nén. Nếu không hợp lệ, Gió dừng cài đặt. Bản ZIP Gió không chứa mã của Urban.
3. Khi cài xong, Gió mở **cửa sổ Urban** có hồ sơ WebView2 riêng. Nút **Urban** xuất hiện trên thanh công cụ sau khi cài. Nút này mở lại bảng của hãng. Trong bảng, hoàn thành các yêu cầu của Urban, chọn quốc gia và xem trạng thái. Nếu hãng hiển thị **Connect**, phải bấm để kết nối. Chỉ duyệt trong cửa sổ Urban nếu cần sử dụng proxy đó.
4. Cài tiện ích, tải được bảng và kết nối là ba trạng thái khác nhau. Gió chưa kiểm chứng tự kết nối sau khi chọn quốc gia trên WebView2. **Không coi nút Urban, tên cửa sổ hoặc việc mở bảng là bằng chứng đã đổi IP.** Chưa có khóa mạng khi VPN ngắt.
5. Đóng cửa sổ Urban để ngừng dùng hồ sơ riêng. Gỡ bằng **Tiện ích → Gỡ Urban và xóa hồ sơ Urban…** ở cửa sổ thường. Lệnh này xóa cả cookie và dữ liệu riêng của phiên Urban. Chạy cập nhật thủ công từ cùng menu. Đóng cửa sổ Urban trước khi gỡ hoặc cập nhật.

Urban xin quyền quản lý proxy, tab và tiện ích, đọc và sửa dữ liệu trên mọi trang trong hồ sơ Urban. Các quyền này có thể hoạt động ngay cả khi proxy đang ngắt. Hồ sơ này không có chức năng mở kho mật khẩu của Gió. Cửa sổ thường dùng hồ sơ khác và không nạp Urban. Bản thân Urban quyết định máy chủ, chính sách dữ liệu, quyền sử dụng, yêu cầu tài khoản và khả năng kết nối. Xem [trang chính thức](https://chromewebstore.google.com/detail/urban-vpn-proxy/eppiocemhmnlbhjplcgkofciiegomcon) và [chính sách dữ liệu](https://www.urban-vpn.com/about-us/privacy/).

## Điều khiển và bộ nhớ

| Thao tác | Phím |
|---|---|
| Thanh địa chỉ, mở tab, đóng tab, khôi phục | Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+Shift+T |
| Chuyển tab, chọn tab cuối | Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+9 |
| Xếp địa chỉ chờ tải, gập thanh bên | Alt+Enter, Ctrl+B |
| Cho tab đủ điều kiện nghỉ | Ctrl+Shift+S |
| Dấu trang, danh sách dấu trang | Ctrl+D, Ctrl+Shift+B |
| Lịch sử, tải về | Ctrl+H, Ctrl+J |
| Tiện ích, bảo mật, mật khẩu | Ctrl+Shift+E, Ctrl+Shift+P, Ctrl+Shift+K |

Thanh bên hiển thị số trang đang chạy và mục tiêu. Chế độ **Tự động** chọn 1–3 trang theo RAM vật lý còn trống. Có thể chọn cố định 1, 3, 6 hoặc tắt. Bấm chuột phải vào tab để giữ, bấm chuột giữa để đóng. Tab chờ chưa tạo WebView. Tab nghỉ tải lại địa chỉ khi được chọn, có thể mất trạng thái soạn thảo hoặc lịch sử lùi/tiến. Phát hiện sửa biểu mẫu, âm thanh, video và tải tệp chỉ có tính hỗ trợ. Giữ các tab họp, soạn thảo và giao dịch quan trọng.

Dùng **RAM → Đo RAM Gió và Chrome** để xem tiến trình trong phiên Windows. Bộ đếm Gió gồm cửa sổ hiện tại và các tiến trình con WebView2 tương ứng. Cửa sổ Urban là tiến trình Gió khác. Đóng nó khi đo riêng cửa sổ thường. Cùng bộ trang, thời gian chờ và cấu hình mới có thể so sánh. Chưa có kết quả đối đầu thật với Chrome trên Windows.

## Riêng tư và mật khẩu

- Khiên bảo mật cho phép kiểm tra nguồn và xóa dữ liệu. Lịch sử Gió mặc định trong phiên, tối đa 500 bản ghi. Bật lưu mới dùng DPAPI cho lịch sử đã lọc. Cookie, lịch sử và bộ nhớ đệm của WebView2 nằm trong hồ sơ riêng trên đĩa. Tắt lưu lịch sử Gió không tạo chế độ ẩn danh. Dấu trang lưu dạng văn bản.
- Chỉ có nhập CSV do người dùng xuất từ Chrome. **Không có Chrome Sync trực tiếp**. Thử với `demo.csv` và `https://example.com/`. Bấm Ctrl+Shift+K trong cửa sổ thường và chọn nhập CSV. Khi xác nhận, toàn bộ kho hiện có của bản 0.3 bị thay. Không gửi CSV, thư mục hồ sơ hoặc tệp DPAPI cho người khác.
- Kho dùng DPAPI theo tài khoản Windows, chưa kiểm toán. Chỉ hiện tài khoản trùng nguồn HTTPS và cổng. Ứng dụng khác có thể đọc clipboard trước khi Gió thử xóa sau khoảng 12 giây. Không dùng bản thử làm nơi lưu duy nhất.

## Nguồn và giấy phép

Dữ liệu từ điển: Từ điển Anh–Việt thichhoc.com (thichhoc-dict), giấy phép CC BY-SA 4.0.
https://github.com/thichhoc-org/thichhoc-dict
Nguồn gốc: WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary.
Đã chỉnh sửa dữ liệu. Bản dữ liệu dẫn xuất áp dụng cùng [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Mã ứng dụng MIT. Xem `licenses/` và tệp ATTRIBUTION.txt đi kèm.

Gói nguồn có `HANDOVER.md`, `WORKLOG.md`, `Cargo.lock`, mã tiện ích, dữ liệu đã nén, công cụ xây dựng, kiểm thử, nhật ký và lịch sử Git. Hướng dẫn cũ trong `docs/` chỉ dùng để đối chiếu.
