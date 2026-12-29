# Bàn giao Gió Browser 0.4.0

Bản thử Windows x64 ngày 27/12/2026. Mốc mã f396550 trên main, gắn thẻ v0.4.0-preview sau khi ghi chứng cứ kiểm thử. Bản nền v0.3.0-preview tại cb6afcf vẫn có trong lịch sử. Toàn bộ nội dung bàn giao thuộc dự án Gió, không chứa hồ sơ cá nhân hay gói Urban.

## 1. Trạng thái

| Hạng mục | Đã làm và ranh giới kiểm chứng |
| --- | --- |
| Ứng dụng | Đã biên dịch chéo gio.exe và bộ đo Windows bằng Rust 1.91.1, MinGW-w64 GCC 14 POSIX, đích x86_64-pc-windows-gnu. Dùng WebView2 Evergreen. Chưa chạy ứng dụng Windows. Chưa ký số. |
| Giao diện | Đổi bố cục, hai chủ đề, nút và biểu tượng, tìm kiếm ở giữa trang, thanh tab và bộ nhớ. Hai PNG trong docs dựng từ hình học thật với dữ liệu minh họa. Kết quả Windows có thể khác ở phông chữ và thanh tiêu đề. |
| Đóng cửa sổ | Luôn xác nhận khi đóng tab cuối và khi đóng cả cửa sổ. Mặc định giữ lại, kể cả Esc trong hộp thoại mới. Hộp thoại hệ thống dự phòng dùng Yes/No với No là mặc định. |
| Urban | Đã bỏ tab chứa popup. Bảng bên dùng WebView riêng trong tiến trình Urban. Đã xác thực tĩnh gói công khai 5.16.0. Chưa tái hiện được lỗi trên máy người dùng, kiểm chứng giao diện hãng, quyền proxy hay thay đổi IP. Không tuyên bố tự kết nối. |
| Dịch | Tra Anh–Việt trong trang, ưu tiên ngoại tuyến, không có nút Dịch. Cambridge chưa tích hợp. MyMemory cần thao tác đồng ý. Kiểm tra luồng qua môi trường mô phỏng API tiện ích và dịch vụ. |
| RAM | Đã chạy thí nghiệm Linux 5 cặp. Chưa có số đo Chrome và Gió trên Windows. Bộ đo thật được đóng gói riêng, đã biên dịch và kiểm tra cấu trúc. |
| Mật khẩu | Giữ luồng nhập CSV và DPAPI của 0.3. Chưa đồng bộ Chrome trực tiếp. Không kiểm toán, chưa chứng minh an toàn cho dữ liệu thật. |

## 2. Mở bản chạy và phục hồi mã nguồn

* Giải nén toàn bộ Gio-0.4.0-Windows-x64.zip vào một thư mục riêng. Thoát phiên 0.3, mở gio.exe cạnh WebView2Loader.dll. Xem HUONG-DAN.txt. Tệp demo.csv chỉ chứa dữ liệu mẫu. Không nhập lại nếu đang dùng kho cá nhân, vì thao tác nhập thay toàn bộ kho hiện hữu.
* Thư mục %LOCALAPPDATA%\GioBrowser\preview-03 tiếp tục được sử dụng để không bỏ rơi dữ liệu 0.3. Thư mục urban-profile có WebView2 riêng. Chỉ sao lưu hồ sơ cá nhân vào nơi người dùng kiểm soát khi mọi cửa sổ đã đóng. Không thêm hồ sơ vào Git, log hoặc ZIP. Dữ liệu DPAPI còn phụ thuộc tài khoản Windows.
* Giải nén Gio-0.4.0-Full-Source.zip. Thư mục Gio-source chứa mã đã kiểm thử, tài sản, Cargo.lock, đầy đủ từ điển dẫn xuất, log, công cụ và Gio-history.bundle. Không cần Git để biên dịch từ cây nguồn. Khi cần lịch sử, từ thư mục chứa Gio-source dùng các lệnh sau.

~~~sh
git clone Gio-source/Gio-history.bundle Gio-restored
git -C Gio-restored fsck --full
git -C Gio-restored log --oneline --decorate -10
git -C Gio-restored tag --list
~~~

Mã trong bundle có ở thẻ v0.4.0-preview. Xem phiên bản cũ bằng một thư mục mới qua git worktree. Các tệp SHA256SUMS.txt dùng để phát hiện lỗi sao chép, không phải chữ ký xác thực nhà phát hành. ZIP không gồm bộ biên dịch, kho crate cục bộ, thư mục target, runtime WebView2 hoặc mã Urban. Lần build đầu có thể cần mạng để tải crate theo Cargo.lock.

## 3. Bản đồ mã

| Tệp | Nhiệm vụ |
| --- | --- |
| src/scene.rs | Tọa độ logic và quy tắc co giãn, hình học vector, vùng bấm và màu sắc. Đầu vào Frame, đầu ra các Mark và Hit. |
| src/ui.rs | GDI+ khử răng cưa, DrawTextW, quản lý font và bộ đệm từng dải, EDIT dùng chung, TaskDialogIndirect và màu tiêu đề DWM. |
| src/desktop.rs, src/actions.rs | Vòng lặp Tao và Wry, tab và giới hạn, đóng an toàn, đăng ký tiện ích, phiên đo và bảng Urban. actions.rs dùng include!, định dạng riêng bằng rustfmt. |
| src/lib.rs, src/safe_to_sleep.js, src/guard.js | Lựa chọn tab, chống kết quả thăm dò cũ, theo dõi thao tác soạn thảo và vị trí cuộn. Giữ tab họp, giao dịch và nội dung quan trọng bằng tay. |
| src/urban.rs, src/provider.rs, src/extension.rs | Tải có xác nhận, kiểm tra gói, tách hồ sơ, đăng ký với WebView2 và triển khai từ điển. |
| extension/translate | Manifest 3.1.0, service worker và thẻ trong trang. Tệp lex đã sẵn sàng, không cần tái tạo cho build thông thường. |
| src/measure.rs, src/windows_bench.rs, src/bin/do-ram-20-tab.rs | Máy chủ HTTP nội bộ, hồ sơ đo, đợi đủ lượt tải và tổng hợp các mẫu. |
| src/usage.rs, src/meter.rs | Bộ đếm tiến trình Windows. Lệnh đo nhanh trong trình duyệt nhận mọi Chrome cùng phiên, công cụ 20 tab chỉ nhận hai cây tiến trình con được mở cho phép thử. |
| tests, examples, tools | Kiểm thử, máy chủ dùng chung, dựng bản xem trước, xác minh bản build, tái tạo dữ liệu và sao lưu. |

Không cần tạo WebView khi chỉ mở một tab mới trống. Khi xem web, ứng dụng chỉ vẽ phần điều khiển. Trên trang mới dùng dải đệm tạm 192 px logic, không lưu ảnh nền toàn màn hình. Các con số thiết kế này không phải số đo mức tiêu thụ RAM của ứng dụng.

## 4. Urban và điểm còn phải xác minh

1. Tiện ích chỉ tải sau khi người dùng chấp thuận. Kiểm tra chữ ký nhà phát triển và cửa hàng, ID, manifest, quyền, giới hạn và đường dẫn trước khi giải nén. Thư mục urban-addon được dựng lại từ urban.crx có xác minh khi mở phiên. Thay đổi định dạng, phiên bản lớn hoặc quyền mới có thể làm bước này từ chối. Không tắt kiểm tra để ép cài.
2. Tiến trình --urban dùng khóa độc quyền và thư mục WebView2 khác. Chỉ URL popup cố định thuộc ID từ callback AddBrowserExtension của chính gói đã kiểm tra được nạp trong bảng. Tab duyệt thông thường tiếp tục giới hạn HTTP và HTTPS. Bảng tách khỏi mảng tab, thanh địa chỉ, lịch sử và cơ chế cho nghỉ.
3. Bấm Urban trong phiên riêng để ẩn hoặc hiện bảng. Khi ẩn, thả WebView của bảng. Không coi thao tác đó là lệnh ngắt. Nếu mọi WebView đã đóng, vòng đời worker do runtime quyết định. Kiểm tra lại trạng thái hãng và IP trước khi dựa vào proxy.
4. Sau khoảng 15 giây ứng dụng kiểm tra nút gốc của giao diện có phần tử con hay không. Nếu runtime chặn phép kiểm tra thì giữ nguyên bảng. Lỗi điều hướng hoặc nút trống sẽ báo lỗi và cho mở trang Windows chính thức trong Gió thường. Không tự cài ứng dụng hay tự đổi proxy Windows. Lỗi khởi tạo trước khi vào phiên có thể phải xử lý từ menu Tiện ích của cửa sổ thường.
5. Không có mã lỗi gốc từ người dùng. Bảng này là WebView đặt bên phải, WebView2 có thể vẫn tạo ngữ cảnh tab thay cho popup của Chrome. Bảng nạp được cũng không chứng minh dịch vụ nền và proxy đều hoạt động. Khi gặp lỗi, ghi phiên bản Windows, WebView2, Urban, bước cài hoặc mở, mã HRESULT hoặc mã điều hướng. Không thu địa chỉ IP cá nhân, mật khẩu, cookie hay bản ghi trang duyệt.

Nguồn đối chiếu gồm [tài liệu Microsoft về tiện ích](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2profile7), [yêu cầu hỗ trợ popup và side panel](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5805), [hướng dẫn Urban](https://www.urban-vpn.com/faq/) và [bản Windows](https://www.urban-vpn.com/free-products/free-windows-vpn/).

## 5. Lựa chọn từ điển và dữ liệu

Tổng dung lượng tệp lex là 4.772.285 byte, kể cả chỉ mục 6.909 byte. Có 446 khối, khối lớn nhất sau giải nén 49.128 byte theo JSON. Worker giữ tối đa hai khối đã phân tích. Dữ liệu nằm trong EXE và được triển khai ra đĩa khi cần. Không đồng nhất kích thước JSON với số byte heap sau phân tích hoặc RAM của WebView2.

Hồ sơ Urban mới dùng cùng thư mục tiện ích với Gió thường. Tệp khóa bảo vệ quá trình chuẩn bị đồng thời. Hồ sơ 0.3 đã có thư mục GioTranslate3 riêng tiếp tục dùng đường dẫn cũ để tránh trùng script do thay đổi ID. Không tự xóa bản cũ.

Cambridge có thể giảm số byte dữ liệu cần phân phối nếu bỏ hẳn bản offline. Cần xác minh bộ Anh–Việt, chi phí, quyền hiển thị, lưu đệm và cách giữ khóa trước khi tích hợp. Không nhúng khóa dùng chung vào EXE hoặc tiện ích. Tra từ qua mạng thêm độ trễ và chuyển từ đã chọn cho nhà cung cấp. Mốc 3.000 lượt trong 30 ngày áp dụng cho đánh giá theo [điều khoản CDO](https://dev.eim-ciip-cambridge.org/api/terms-and-conditions). Xem thêm [cấp phép Cambridge](https://dictionary.cambridge.org/license) và [đăng ký API](https://dev.eim-ciip-cambridge.org/apply).

MyMemory vẫn có thể bị giới hạn. Không có yêu cầu Cambridge nào trong phiên bản này. Xem giấy phép CC BY-SA 4.0, thông tin tác giả và thay đổi dữ liệu trong extension/translate/ATTRIBUTION.txt cùng thư mục licenses.

## 6. Build và kiểm thử

Trên Linux x64 cần Rust với đích x86_64-pc-windows-gnu và MinGW-w64 có gcc, windres. Trên Windows có thể dùng đúng đích GNU với MinGW trong PATH. Nhánh MSVC có trong build.rs, chưa kiểm chứng. Phiên Windows chạy thật cần [WebView2 Evergreen x64](https://developer.microsoft.com/microsoft-edge/webview2/#download-section). Lệnh sau chạy ở gốc mã. Đổi đường dẫn minh họa phù hợp môi trường.

~~~sh
rustup target add x86_64-pc-windows-gnu
cargo fmt --all -- --check
rustfmt --edition 2024 --check src/actions.rs src/windows_bench.rs
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --release --locked --target x86_64-pc-windows-gnu
python3 tests/dictionary.py
python3 tests/verify_release.py
~~~

Kiểm tra chữ ký tích hợp mặc định bỏ qua khi không có CRX. Chỉ dùng gói công khai chính thức. Khi có tệp, chạy riêng lệnh dưới. Playwright và psutil phục vụ các thử nghiệm Python. Chế độ SCRIPT_ONLY chỉ mô phỏng cầu nối và nhà cung cấp trực tuyến.

~~~sh
GIO_TEST_CRX=/path/to/urban.crx cargo test --locked --test package -- --ignored --nocapture
SCRIPT_ONLY=1 CHROMIUM=/path/to/chrome-headless-shell python3 tests/web_smoke.py
CHROMIUM=/path/to/chrome-headless-shell python3 tests/measure20.py
cargo run --locked --example preview > light.svg
cargo run --locked --example preview -- dark > dark.svg
~~~

Bản GUI và do-ram-20-tab.exe ở target/x86_64-pc-windows-gnu/release. Công cụ đóng gói đổi tên chương trình đo thành Do-RAM-20-tab.exe. Đọc docs/BENCHMARK.md trước khi diễn giải kết quả.

## 7. Tiêu chí thử trên Windows thật

| Thử nghiệm thủ công | Kết quả cần kiểm tra |
| --- | --- |
| DPI 100%, 125%, 150%, tối và sáng, thu về 650 × 420 | Thanh điều khiển không đè ô nhập. Gõ được ở giữa trang. Ctrl+L chuyển lên thanh địa chỉ. |
| Đóng tab cuối từng đường vào, hủy bằng Giữ lại | Giữ nguyên URL, WebView và nội dung. Chọn đóng chỉ hỏi một lượt. Đóng một trong nhiều tab không hỏi. Đóng cả cửa sổ hỏi đúng số tab. |
| Tra browser, ran, thank you, đổi vùng chọn nhanh, ô nhập và trang đăng nhập | Thẻ hiện tại chỗ, không mở tab dịch, không gửi dữ liệu ngoài khi chưa đồng ý. Xem tests/local_page.py cho trang mẫu. |
| Hồ sơ Urban 0.3 và hồ sơ sạch | Nạp một script dịch trên mỗi trang. Chưa cài thì không có Urban. Thử từ chối trước. Nếu đồng ý, kiểm tra bảng, chuyển quốc gia, IP chỉ đổi trong hồ sơ tương ứng, ngắt, cập nhật và gỡ. |
| Do-RAM-20-tab.exe | Đủ 40 xác nhận, hai giai đoạn và bảy cặp mẫu mỗi giai đoạn. Cùng 20 tab Gió sau khi 17 tab đã nghỉ. Hai hồ sơ thử được dọn khi ứng dụng đóng. Kiểm tra riêng thời gian khôi phục và tab đang soạn thảo ngoài lần đo. |
| Kho mật khẩu | Chỉ dùng hồ sơ thử rỗng với demo.csv. Kiểm tra DPAPI, khớp nguồn HTTPS và bảo vệ clipboard. Không nhập đè kho cá nhân để thử. |

## 8. Lưu mốc tiếp theo

Cập nhật WORKLOG.md, HANDOVER.md và phiên bản trước khi phát hành. Kiểm tra git status và chỉ commit tệp thuộc dự án. Kiểm tra mọi nhánh vì bundle dùng --all. Tạo bản sao bằng lệnh dưới. Chọn thư mục đầu ra mới để tránh ghi đè.

~~~sh
python3 tools/checkpoint.py --bundle --windows --name Full-Source --out dist/release-04
~~~

Bản sao mã lấy cả tệp đang chỉnh trong các thư mục cho phép. Bundle chỉ chứa lịch sử đã commit. Không dựa vào bundle cũ để phục hồi chỉnh sửa chưa commit. Lệnh đóng gói xác minh CRC và SHA-256 từng mục. Tài liệu và log 0.3 được lưu riêng trong docs/0.3.0 và logs/0.3.0.
