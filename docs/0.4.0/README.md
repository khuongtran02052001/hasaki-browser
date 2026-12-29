# Gió Browser 0.4.0 • Windows x64

**Bản thử.** Dựa trên mã nguồn Gió 0.1.0 do người dùng cung cấp, kế thừa Ferrite (MIT). Một số tính năng 0.2.0 được dựng lại từ tài liệu. Đã biên dịch chéo ứng dụng Windows trên Linux. Chưa chạy trên Windows hoặc xác nhận đổi IP qua Urban. Tệp EXE chưa ký số.

## Thông tin lưu trữ

Gói lịch sử Gio-0.4.0-Windows-x64.zip. Xem [bản phát hành hiện hành](https://github.com/khuongtran02052001/hasaki-browser/releases).

- SHA-256 của ZIP: `c2e770f20036daeed287ffe994b82a4d04c7d082c901e3d86369e0e2cb0da38a`.
- Windows 10/11 x64, cần WebView2 Evergreen Runtime. Giải nén toàn bộ ZIP, sau đó mở `gio.exe`.

Mã nguồn và dữ liệu dịch được lưu trực tiếp tại thư mục gốc; các gói build phát hành qua GitHub Releases, không commit lại ZIP vào cây mã nguồn. Bản lưu trữ nguồn và checkpoint cũ vẫn có trong lịch sử Git.

## Điểm mới trong bản 0.4

* Tab mới có ô tìm kiếm giữa trang, bốn lối tắt và hai chủ đề. Bấm biểu tượng mặt trăng hoặc mặt trời để đổi. Các dấu trang lưu gần nhất xuất hiện ở hàng lối tắt. Giao diện và hình nền được vẽ tại máy.
* Bấm dấu × trên tab cuối, chuột giữa, Ctrl+W, Ctrl+F4, Alt+F4 hoặc nút đóng cửa sổ sẽ hiện xác nhận. **Giữ lại** là lựa chọn mặc định. Khi còn nhiều tab, đóng một tab riêng lẻ vẫn thực hiện ngay.
* **Urban** hiện thành bảng bên trong cửa sổ có hồ sơ riêng. Bản cho Windows có đường dẫn riêng khi tiện ích gặp lỗi.
* **Do-RAM-20-tab.exe** đo hai trình duyệt trên cùng một địa chỉ. Chạy riêng công cụ này khi cần.

## Mở trình duyệt

1. Giải nén toàn bộ gói Windows. Để `gio.exe` cạnh `WebView2Loader.dll` rồi mở `gio.exe`. Cần [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section) x64 trên Windows 10/11. DLL đi kèm chỉ làm nhiệm vụ nạp runtime.
2. Dùng **Ctrl+L** để nhập địa chỉ hoặc tìm kiếm qua Google. Tab trống chưa tạo WebView. Khi mở trang web đầu tiên, Gió chép tiện ích và bộ từ điển vào hồ sơ ứng dụng, sau đó đăng ký với WebView2.
3. Hồ sơ của bản thử nằm ở `%LOCALAPPDATA%\GioBrowser\preview-03`. Dùng lại hồ sơ của 0.3. Thoát bản 0.3 trước khi khởi động bản mới. Không xóa hồ sơ khi nâng cấp. Hồ sơ Gió 0.1, 0.2 và Chrome vẫn tách biệt.

## Tra ngay trên trang

Bôi đen **browser**, **ran** hoặc **thank you** trên một trang web thông thường. Thẻ hiện ngay cạnh vùng chọn, có nghĩa Anh–Việt và IPA, từ loại khi từ điển cung cấp. Dùng **Esc**, cuộn trang hoặc bấm ra ngoài để đóng. Có hỗ trợ chọn chữ với Shift và phím mũi tên. Đã bỏ nút Dịch, lệnh Ctrl+Shift+Y và luồng Google Dịch mở tab mới.

- **Ngoại tuyến**. Có 285.438 khóa tra cứu, gồm 147.218 từ gốc và cụm từ cùng 138.220 chuyển hướng. Từ điển không dịch trọn mọi câu. Với đoạn tiếng Anh từ 2 đến 10 từ chưa có nghĩa, bấm **Tra từng từ ngoại tuyến** để xem nghĩa rời mà không gửi đi.
- **Dịch một lần** gửi riêng văn bản chọn và cặp ngôn ngữ tới MyMemory qua HTTPS, tối đa 500 byte UTF-8. Dịch vụ nhận được IP và có hạn mức. Trường hợp quá tải, thẻ báo lỗi ngay tại chỗ. Không gửi URL trang cho MyMemory. Không chọn bí mật, thông tin tài khoản hay dữ liệu công việc nhạy cảm.
- **Tự dịch vùng chọn** cho phép gửi các vùng chọn chưa tra được trong tài liệu hiện tại. Dừng bằng **Tắt dịch tự động**, tải lại hoặc điều hướng. Gió không lưu quyền này vào đĩa. Từ có sẵn vẫn ưu tiên dữ liệu cục bộ.
- Chỉ chạy ở trang chính HTTP(S), bỏ qua ô soạn thảo, một số trang đăng nhập và trang có trường mật khẩu, OTP hoặc thẻ thanh toán nhận biết được. Một số ứng dụng, iframe, PDF hoặc trang có biểu mẫu ẩn có thể không hiện thẻ. Bộ lọc không thể nhận biết mọi nội dung nhạy cảm.
- Nguồn mặc định là Anh. Dịch trực tuyến có suy đoán thêm một số ngôn ngữ theo chữ viết và thuộc tính ngôn ngữ của trang. Kết quả có thể sai khi trang trộn nhiều ngôn ngữ.

### Vì sao vẫn dùng từ điển ngoại tuyến

Tệp nén và chỉ mục chiếm 4.772.285 byte nội dung. Tiện ích đọc chỉ mục 6.909 byte rồi giải nén theo nhu cầu, giữ tối đa hai khối. Dung lượng này không phải tổng RAM của JavaScript. Bản mới chia sẻ tệp khi tạo hồ sơ Urban mới. Hồ sơ Urban đã có từ điển 0.3 giữ nguyên thư mục cũ để WebView2 nhận lại đúng tiện ích.

Chưa tích hợp Cambridge. Chuyển sang API sẽ gửi từ tra cho máy chủ, cần mạng, khóa và quyền phù hợp. Chưa có số đo cho thấy tra qua mạng tiết kiệm RAM.

## Urban VPN Proxy tùy chọn

1. Mở **Tiện ích → Urban VPN · Cài đặt…** hoặc **Ctrl+Shift+E**. Gió chưa tải Urban khi chỉ mở menu. Đọc quyền trước khi chấp nhận. Tính năng của hãng dành cho người từ 18 tuổi.
2. Sau khi xác nhận, Gió tải gói từ Chrome Web Store, kiểm tra hai chữ ký, ID, phiên bản, quyền và đường dẫn giải nén. Nếu không hợp lệ, Gió dừng cài đặt. Bản ZIP Gió không chứa mã của Urban.
3. Khi cài xong, Gió mở **cửa sổ Urban** có hồ sơ WebView2 riêng. Nút **Urban** xuất hiện trên thanh công cụ sau khi cài. Trong cửa sổ thường, nút mở lại phiên Urban. Trong phiên Urban, nút bật hoặc ẩn bảng bên phải. Ẩn bảng không gửi lệnh ngắt. Chọn ngắt ngay trong bảng trước khi thoát. Trong bảng, hoàn thành các yêu cầu của Urban, chọn quốc gia và xem trạng thái. Nếu hãng hiển thị **Connect**, phải bấm để kết nối. Chỉ duyệt trong cửa sổ Urban nếu cần sử dụng proxy đó.
4. Cài tiện ích, tải được bảng và kết nối là ba trạng thái khác nhau. Gió chưa kiểm chứng tự kết nối sau khi chọn quốc gia trên WebView2. **Không coi nút Urban, tên cửa sổ hoặc việc mở bảng là bằng chứng đã đổi IP.** Chưa có khóa mạng khi VPN ngắt.
5. Đóng cửa sổ Urban để ngừng dùng hồ sơ riêng. Gỡ bằng **Tiện ích → Gỡ Urban và xóa hồ sơ Urban…** ở cửa sổ thường. Lệnh này xóa cả cookie và dữ liệu riêng của phiên Urban. Chạy cập nhật thủ công từ cùng menu. Đóng cửa sổ Urban trước khi gỡ hoặc cập nhật.

### Khi bảng Urban không mở hoặc bị trắng

* Nếu WebView2 báo lỗi, ghi lại mã hiển thị. Cập nhật WebView2 Evergreen, đóng cửa sổ Urban rồi chọn **Tiện ích → Tải lại và kiểm tra bản cập nhật Urban**. Việc tải lại cần Internet. Lệnh gỡ xóa dữ liệu của hồ sơ Urban.
* Nếu vẫn lỗi, trong cửa sổ thường chọn **Tiện ích → Urban VPN cho Windows**. Gió chỉ mở [trang chính thức](https://www.urban-vpn.com/free-products/free-windows-vpn/). Sau khi tự cài và mở ứng dụng Windows, nhấp phải biểu tượng Urban ở khay hệ thống và chọn quốc gia. Kiểm tra IP trước và sau trong cùng cửa sổ. Bản Windows có thể ảnh hưởng kết nối toàn máy. Không bật hai phương thức cùng lúc khi kiểm tra.
* Hướng dẫn hãng tại [Urban FAQ](https://www.urban-vpn.com/faq/). WebView2 thiếu một số thành phần giao diện tiện ích của Chrome. Bảng bên vẫn là tính năng thử nghiệm.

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

## Đo 20 tab trên Windows

1. Giải nén cả thư mục. Cần Google Chrome bản cài chuẩn và WebView2 x64. Mở **Do-RAM-20-tab.exe**. Không cần quyền quản trị hay đăng nhập.
2. Công cụ mở Chrome trước, sau đó mở Gió, mỗi bên bằng một hồ sơ tạm mới. Mỗi trình duyệt tải 20 lần đúng một địa chỉ HTTP trên máy. Trang không dùng tài nguyên ngoài. Trình duyệt có thể vẫn chạy dịch vụ nền riêng. Giữ nguyên hai cửa sổ, không mở thêm trang hoặc thu nhỏ trong khi đo.
3. Khi nhận đủ 40 xác nhận, công cụ đo lần A với Gió tạm tắt chế độ cho tab nghỉ. Lần B bật Cân bằng, chờ Gió còn ba trang chạy và 17 tab nghỉ. Mỗi mốc lấy trung vị của bảy cặp mẫu. Mở lại tab nghỉ sẽ tải lại trang.
4. Xem số đo trong cửa sổ công cụ và tệp **Ket-qua-RAM-20-tab-…txt** cạnh chương trình, hoặc đường dẫn dự phòng trong thư mục tạm nếu không ghi được. Dấu âm ở mục chênh lệch nghĩa là Gió dùng ít RAM riêng hơn trong lần đo đó. Nếu chỉ có Working Set, có thể đếm trùng và công cụ không xếp hạng.
5. Công cụ gửi lệnh đóng hai cửa sổ thử rồi dọn hồ sơ tạm. Trường hợp thiếu quyền, thiếu trang, hồ sơ bị khóa hoặc tab không nghỉ đúng số lượng, xem thông báo trên màn hình. Nếu còn thư mục tạm, công cụ sẽ in vị trí.

Nút lá ở chân thanh bên mở lựa chọn bộ nhớ. Lệnh **Đo RAM Gió và Chrome** trong menu này chỉ chụp số liệu tức thời của Gió hiện tại và tất cả Chrome trong phiên người dùng. Bài đo 20 tab dùng tệp EXE riêng để loại bỏ các phiên khác.

## Riêng tư và mật khẩu

- Khiên bảo mật cho phép kiểm tra nguồn và xóa dữ liệu. Lịch sử Gió mặc định trong phiên, tối đa 500 bản ghi. Bật lưu mới dùng DPAPI cho lịch sử đã lọc. Cookie, lịch sử và bộ nhớ đệm của WebView2 nằm trong hồ sơ riêng trên đĩa. Tắt lưu lịch sử Gió không tạo chế độ ẩn danh. Dấu trang lưu dạng văn bản.
- Chỉ có nhập CSV do người dùng xuất từ Chrome. **Không có Chrome Sync trực tiếp**. Thử với `demo.csv` và `https://example.com/`. Bấm Ctrl+Shift+K trong cửa sổ thường và chọn nhập CSV. Khi xác nhận, toàn bộ kho hiện có của hồ sơ dùng chung 0.3 và 0.4 bị thay. Không gửi CSV, thư mục hồ sơ hoặc tệp DPAPI cho người khác.
- Kho dùng DPAPI theo tài khoản Windows, chưa kiểm toán. Chỉ hiện tài khoản trùng nguồn HTTPS và cổng. Ứng dụng khác có thể đọc clipboard trước khi Gió thử xóa sau khoảng 12 giây. Không dùng bản thử làm nơi lưu duy nhất.

## Nguồn và giấy phép

Dữ liệu dựa trên Từ điển Anh–Việt thichhoc.com (thichhoc-dict), giấy phép CC BY-SA 4.0.
https://github.com/thichhoc-org/thichhoc-dict
Các nguồn gồm WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary.
Đã chỉnh sửa dữ liệu. Bản dữ liệu dẫn xuất áp dụng cùng [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Mã ứng dụng MIT. Xem `licenses/` và tệp ATTRIBUTION.txt đi kèm.

Gói nguồn có `HANDOVER.md`, `WORKLOG.md`, `Cargo.lock`, mã tiện ích, dữ liệu đã nén, công cụ xây dựng, kiểm thử, nhật ký và lịch sử Git. Hướng dẫn cũ trong `docs/` chỉ dùng để đối chiếu.
