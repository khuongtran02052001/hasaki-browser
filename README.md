# Hasaki Browser 1.2.4 · Windows và macOS

## Tải, cài đặt và mở lần đầu

[Tất cả tệp của bản 1.2.4](https://github.com/khuongtran02052001/hasaki-browser/releases/tag/browser-v1.2.4) · [Mã SHA-256](https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v1.2.4/SHA256SUMS.txt)

Chọn đúng hệ điều hành bên dưới. Nếu tải ZIP, hãy so sánh SHA-256 với dòng có cùng tên tệp trước khi mở. Nếu mã khác nhau hoặc hệ thống báo phát hiện mã độc, **dừng cài đặt**.

### Windows 10/11 x64

1. Tải [**Hasaki-1.2.4-Windows-x64.zip**](https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v1.2.4/Hasaki-1.2.4-Windows-x64.zip). Máy cần [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/#download-section). Nếu thiếu, cài **Evergreen Bootstrapper** của Microsoft.
2. Mở PowerShell trong thư mục chứa ZIP và chạy `Get-FileHash .\Hasaki-1.2.4-Windows-x64.zip -Algorithm SHA256`. So sánh cột **Hash** với mã ở trên, bỏ qua chữ hoa và chữ thường.
3. Nhấp phải vào ZIP → **Extract All…** → chọn thư mục bất kỳ có quyền ghi. Mở thư mục vừa giải nén và nhấp đúp **`gio.exe`**. Đây là tệp duy nhất cần giải nén.
4. Bản mã nguồn mở này chưa ký Authenticode. Nếu [Windows SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app) hiện **Windows protected your PC**, sau khi xác minh nguồn và mã băm, chọn **More info → Run anyway**. Thường chỉ cần làm một lần cho tệp này. Nếu máy do tổ chức quản lý và không có nút đó, hãy liên hệ quản trị viên. Giữ SmartScreen bật.

**Nâng cấp từ 1.2.2 trở xuống** — Lưu công việc, đóng mọi cửa sổ Hasaki và Urban rồi thay `gio.exe` thủ công một lần. Giữ nguyên thư mục hồ sơ. Các bản từ 1.2.3 kiểm tra cập nhật tại repo này. ZIP mang tên `Gio` có nội dung giống hệt ZIP Windows ở trên, chỉ cần tải một tệp.

### macOS 14 Sonoma trở lên

**Cài bằng [Homebrew](https://docs.brew.sh/Taps)** — Chạy hai lệnh sau trong Terminal. [Cask của dự án](Casks/hasaki-browser.rb) tự chọn kiến trúc và kiểm tra SHA-256.

```sh
brew tap khuongtran02052001/hasaki-browser https://github.com/khuongtran02052001/hasaki-browser.git
brew install --cask khuongtran02052001/hasaki-browser/hasaki-browser
```

Nếu Homebrew báo **untrusted tap**, hãy kiểm tra [nội dung Cask](Casks/hasaki-browser.rb). Nếu tin cậy, chạy `brew trust --cask khuongtran02052001/hasaki-browser/hasaki-browser` rồi lặp lại lệnh cài đặt. [Hướng dẫn của Homebrew](https://docs.brew.sh/Tap-Trust) giải thích quyền này.

**Hoặc tải ZIP** — Xem **menu Apple → About This Mac** để chọn bản phù hợp.

| Máy Mac | Tệp tải về |
| --- | --- |
| Apple Silicon (chip dòng M) | [Hasaki-1.2.4-macOS-arm64.zip](https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v1.2.4/Hasaki-1.2.4-macOS-arm64.zip) |
| Intel | [Hasaki-1.2.4-macOS-x86_64.zip](https://github.com/khuongtran02052001/hasaki-browser/releases/download/browser-v1.2.4/Hasaki-1.2.4-macOS-x86_64.zip) |

Trong Terminal, chạy `shasum -a 256 ~/Downloads/Hasaki-1.2.4-macOS-*.zip` nếu ZIP nằm trong Downloads. Sau khi kiểm tra, nhấp đúp ZIP rồi kéo **Hasaki Browser.app** vào **Applications** (`/Applications`).

**Mở lần đầu** — Mở Hasaki Browser từ Applications. Bản này ký ad-hoc và chưa được Apple công chứng (notarize). Nếu [Gatekeeper](https://support.apple.com/en-us/102445) chặn vì chưa xác minh được nhà phát triển, sau khi kiểm tra nguồn và SHA-256, chọn **System Settings → Privacy & Security → Open Anyway → Open**. Hoặc dùng lệnh sau cho riêng ứng dụng đã kiểm tra rồi mở lại.

```sh
xattr -dr com.apple.quarantine "/Applications/Hasaki Browser.app"
```

[Phím tắt macOS](#macos) · [Kết quả kiểm tra](HANDOVER.md) · [Cách đóng gói](docs/LOCAL_RELEASE.md)

## Phiên làm việc và tab

Khi đóng cửa sổ, Hasaki lưu phiên riêng cho từng hồ sơ. Lần mở tiếp theo chỉ tải tab đang xem. Chọn một tab nghỉ để tải trang đó. **Ctrl+Shift+T** trên Windows hoặc **⌘⇧T** trên macOS mở lại tab vừa đóng ở vị trí cũ. Có thể lặp lại tối đa 25 lần trong cửa sổ hiện tại.

Hasaki lưu tiêu đề, vị trí, trạng thái ghim, container và địa chỉ HTTP(S) hợp lệ. Bộ lọc bỏ trang riêng tư, đường dẫn đăng nhập nhạy cảm, truy vấn và phần sau dấu #. Với địa chỉ có truy vấn hoặc phần sau dấu #, tiêu đề cũng bị loại. Tệp phiên dùng DPAPI trên Windows và quyền riêng của chủ tài khoản trên macOS. **Xóa lịch sử** xóa cả tệp phiên và danh sách tab vừa đóng. Tab còn mở có thể được lưu lại khi thoát. Phiên không lưu nội dung biểu mẫu hay lịch sử lùi/tiến. Hãy lưu công việc trước khi thoát.

### Thao tác nhanh trên Windows

| Thao tác | Cách dùng |
| --- | --- |
| Ghim, nhân đôi, tắt tiếng | Nhấp phải vào tab. Tab ghim nằm ở đầu dải, không tự nghỉ sau khi tải. Bỏ ghim trước khi đóng. Bấm biểu tượng loa trên tab để tắt hoặc bật tiếng. |
| Tìm và tách tab | Lăn chuột trên dải tab để xem các tab nằm ngoài khung. Khi có từ hai tab, kéo một tab lên hoặc xuống ra khỏi dải rồi thả. Cửa sổ mới mở lại địa chỉ trong cùng hồ sơ. Lưu dữ liệu đang nhập trước khi tách. |
| Nhập địa chỉ | Nhấn **Ctrl+L** rồi gõ đầu địa chỉ. Nếu đã mở `http://localhost:5173/`, thử gõ `loc`. Enter mở gợi ý, Backspace xóa phần được chọn. |
| Tìm và thu phóng | **Ctrl+F** tìm trong trang. **Ctrl+=** phóng to, **Ctrl+-** thu nhỏ. **Ctrl+0** hoặc bấm huy hiệu phần trăm để về 100%. |
| Tải tệp | Bấm nút tải về hoặc **Ctrl+J** để xem tên tệp và tiến độ, hủy lượt tải, mở tệp hoặc thư mục chứa tệp. Chỉ mở tệp từ nguồn tin cậy. |

## Công cụ frontend trên Windows

Kéo tab để sắp xếp. Trình duyệt lấy vị trí chuột mới nhất theo nhịp 16 ms và dịch các tab bên cạnh. **Ctrl+Shift+D** mở Dev Dock. Chọn trái, dưới hoặc phải để gắn vào vùng web. Chỉ nút tách cửa sổ mới chuyển Dock sang chế độ rời.

**Ctrl+Shift+F** mở menu Frontend. Dùng **Ctrl+Shift+R** để tải lại bỏ cache, **Ctrl+K** để tìm máy chủ local, **Ctrl+Shift+D** để mở Dev Dock. Gõ `fe` trong bộ lọc Console để tìm lỗi và thông báo React, Next.js, Vite, hydration.

- Chia đôi một trang loopback để xem cùng URL trong hai WebView. Chọn **50/50**, **Mobile 390 × 844** hoặc **Tablet 768 × 1024**. Cả hai nhận HMR từ máy chủ. Chọn lại cùng chế độ hoặc **Đóng khung phụ** để trở về một trang.
- **Ctrl+K** đọc bảng TCP LISTEN trên Windows cho `127.0.0.1`, `0.0.0.0` và `::1`. Gõ số cổng để lọc. Danh sách có thể gồm dịch vụ không dùng HTTP. Hasaki chỉ mở địa chỉ khi bạn chọn.
- Tab container dùng tên 1–24 ký tự ASCII gồm chữ, số hoặc dấu gạch ngang. Cùng tên dùng chung dữ liệu web trong một hồ sơ. Tên khác có kho cookie riêng.
- Chọn đo CSS rồi di chuột. Giữ Shift để xem nền, nhấn 1/2/3 để sao chép HEX/HSL/OKLCH, E để hút màu khi runtime hỗ trợ, Esc để thoát.
- Chụp PNG toàn trang hoặc phần tử theo CSS selector vào thư mục hồ sơ. Giới hạn dưới 64 triệu pixel.
- Slow 3G, Offline, CPU ×4 và tắt cache áp dụng cho tab. Khôi phục trong cùng menu. Sửa storage bằng khóa, để trống giá trị để xóa. Trình sửa cookie dùng document.cookie, không đọc cookie HttpOnly.
- AI tắt khi khởi động bình thường. Xem [cấu hình Dev và 18 lệnh MCP](tools/mcp_bridge/README.md). Chỉ dùng trang thử nghiệm cục bộ.


## Tiện ích trên Windows

Mở đúng hồ sơ, nhấn **Ctrl+Shift+E** hoặc chọn **⋮ → Tiện ích**. Kiểm tra tên hồ sơ trên đầu menu. Hồ sơ mới không cài Muse hoặc Urban VPN. Hai tiện ích này không có sẵn trong `gio.exe`. Từ điển tích hợp vẫn hoạt động như trước.

- Chọn **Muse extension → Cài từ máy…**, rồi chọn ZIP hoặc thư mục có `manifest.json` ở gốc. Chỉ dùng gói từ nguồn bạn tin cậy. Hasaki không xác thực nhà phát hành gói cục bộ. Các mẫu `content_scripts.matches` khai báo trong manifest phải giới hạn trên HTTPS của `muse.ai` và các tên miền con. Hasaki từ chối phạm vi rộng và giữ nguyên mã nguồn.
- Chọn **Urban VPN → Cài đặt…** để đọc quyền và xác nhận tải từ Chrome Web Store. Xem [cách dùng Urban VPN](#urban-vpn-proxy-tùy-chọn).
- Dùng **Nạp tiện ích khác** cho gói cục bộ khác. Cả hai đường nhập cục bộ đều giới hạn 4.096 mục và 64 MiB sau giải nén, kiểm tra manifest MV2/MV3 và chặn liên kết, đường dẫn không an toàn. Khả năng chạy tùy phiên bản và API WebView2.

Đóng các cửa sổ khác của cùng hồ sơ trước khi thay đổi. Chọn tên tiện ích để **Bật**, **Tắt**, **Gỡ khỏi hồ sơ** hoặc **Mở bảng bên** nếu có popup. Dấu ✓ cho biết tiện ích đang bật. Tắt giữ bản cài để bật lại. Gỡ xóa bản sao trong hồ sơ, giữ nguyên gói gốc. Nhấn Esc để đóng bảng và tải lại các trang đã mở sau khi thay đổi.

Mỗi hồ sơ lưu danh sách tại `extensions.json`, mã tại `extensions/<id>/` và dữ liệu WebView2 tại `webview/`. Xóa hồ sơ tự tạo sẽ xóa toàn bộ thư mục đó. Hồ sơ tạo lại cùng tên bắt đầu trống.

## macOS

Giao diện AppKit dùng chung Scene. WKWebView chỉ dùng cho nội dung trang. Không nạp tiện ích Chrome hay Urban trên macOS.

- ⌘L nhập địa chỉ, ⌘T mở tab, ⌘W đóng tab, ⌘K tìm nhanh, ⇧⌘B bật dấu trang, ⌥⌘I mở Web Inspector.
- Từ **⋮**, chọn giao diện theo hệ thống, sáng hoặc tối. Chọn Hồ sơ để tạo, chuyển hoặc đổi tên. Có thể chạy `open -n "/Applications/Hasaki Browser.app" --args --profile Dev`. Dữ liệu đặt dưới `~/Library/Application Support/HasakiBrowser/` và kho WebKit riêng theo mã hồ sơ.
- Trên trang HTTPS, mục Mật khẩu cho phép lưu, thay hoặc xóa mật khẩu theo hồ sơ và origin trong Keychain. Không tự điền vào trang. Chọn văn bản để tra từ điển ngoại tuyến trong khung chính.
- Kiểm tra cập nhật ở cửa sổ mặc định. Trước khi cài, lưu công việc và đóng các cửa sổ khác. Gói macOS phải đúng kiến trúc, SHA-256, chữ ký và định danh ứng dụng.

## Hướng dẫn Windows và tương thích 1.0.x

[Các bản đã phát hành và SHA-256](https://github.com/khuongtran02052001/hasaki-browser/releases?q=browser-v) · [Quy chuẩn phát hành](docs/LOCAL_RELEASE.md)

Dùng [quy trình phát hành local](docs/LOCAL_RELEASE.md) để tăng phiên bản trong `Cargo.toml` và `Cargo.lock`, kiểm định và công bố gói.

## Dữ liệu từ các phiên bản cũ

[Thiết kế Hasaki 1.0](docs/DESIGN.md)

**Nâng cấp từ Gió**. Dấu trang, cấu hình, danh sách cho phép, lịch sử đã lưu, kho DPAPI và hồ sơ con tiếp tục dùng `%LOCALAPPDATA%\GioBrowser\preview-03` dưới cùng tài khoản Windows.

### Dùng Hasaki với Windows

- Chọn **⋮ → Đặt làm trình duyệt mặc định**. Hasaki đăng ký HTTP, HTTPS, .htm và .html cho tài khoản hiện tại. Xác nhận trong **Settings → Apps → Default apps**. Windows quyết định danh sách ứng dụng gợi ý và trình duyệt mặc định. Nếu di chuyển EXE, chạy lại lệnh này ở vị trí mới.
- Khi cửa sổ Mặc định của cùng tệp chương trình đang mở, liên kết web từ Windows được chuyển vào một tab mới trong cửa sổ đó. Các hồ sơ khác vẫn tách biệt.
- Chọn **⋮ → Tạo lối tắt Desktop & Start Menu** để ghi lại cả hai lối tắt trỏ tới EXE hiện tại. Lần đầu chạy bình thường, chọn **Tạo lối tắt** hoặc **Để sau**. Esc hủy. Phiên đo RAM, kiểm thử và `--profile` bỏ qua thao tác này.

### Giao diện và điều khiển

Hồ sơ mới dùng **Theo hệ thống** và đổi màu cùng Windows. Hồ sơ cũ giữ chế độ sáng hoặc tối đã chọn. Vào **⋮ → Giao diện** để chọn **Theo hệ thống**, **Sáng** hoặc **Tối** cho từng hồ sơ. Tab, thanh công cụ, dấu trang, tìm nhanh, menu và trang mới dùng Win32 và GDI+. Tắt hiệu ứng trong Windows sẽ bỏ chuyển động mở, đóng, trượt và mờ dần. Vòng tải chỉ chạy khi có tab hiển thị đang tải.

- Mở **⋮** bằng chuột, **F10** hoặc **Alt+F**. Dùng ↑ / ↓ để chọn, Enter để mở, Esc hoặc bấm ngoài để hủy. Trên danh sách dài, cuộn chuột hoặc dùng Page Up / Page Down. Mũi tên ở đầu bảng quay lại menu chính.
- Bấm **avatar tròn** để đổi hồ sơ hoặc tạo hồ sơ. Dấu ✓ cho biết hồ sơ đang dùng. Biểu tượng **quả địa cầu** mở Proxy và DNS. Chấm xanh cho biết hồ sơ đã cấu hình proxy. Dùng **Kiểm tra IP** để xem IP hiện hành.
- **⋮ → Tiện ích** hoặc **Ctrl+Shift+E** mở trình quản lý tiện ích của hồ sơ. Các lệnh mở lại tab, danh sách tab và thanh dấu trang nằm trong **⋮ → Tab và dấu trang**.
- Tiêu đề tab giữ sẵn chỗ cho nút ×. Tab mới hiển thị hai hàng gồm tám lối tắt mặc định. Nếu hồ sơ có lịch sử phù hợp, hàng trên cùng hiển thị tối đa bốn URL gần đây theo thứ tự mới nhất trước. Mở lại một địa chỉ sẽ đưa ô đó lên đầu. Địa chỉ thứ năm đẩy ô cũ nhất khỏi hàng này. Xóa lịch sử cũng xóa hàng gần đây. Các ô không tải trang trước.

![Menu chính Hasaki](docs/preview-menu.png)

[Hồ sơ](docs/preview-profiles.png) · [Proxy và DNS](docs/preview-network.png) · [Tiện ích](docs/preview-extensions.png) · [Nút cập nhật](docs/preview-update.png)

### Hasaki Dev Dock

Mở trang cần kiểm tra rồi nhấn **Ctrl+Shift+D**. Bốn nút trên đầu bảng cho phép tách cửa sổ, gắn trái, gắn dưới hoặc gắn phải. Kéo mép ngăn với trang web để chỉnh kích thước. Mỗi hồ sơ nhớ vị trí đã chọn. Khi đổi sang tab web khác, bảng đang gắn sẽ mở phiên kiểm tra mới cho trang đó. Đóng bảng sẽ kết thúc phiên kiểm tra.

- **Network** ghi nhận request từ lúc mở. Nhấn **F5** để xem quá trình tải trang, lọc theo loại, URL hoặc mã trạng thái rồi chọn một dòng để xem Headers, Payload và Response. **Copy cURL** tạo lệnh cho PowerShell 7. Hãy kiểm tra dữ liệu riêng tư trước khi chạy hoặc chia sẻ lệnh.
- **Console** lọc theo nội dung hoặc mức độ. Trong **Network** và **Console**, bấm thùng rác đỏ **Xóa danh sách** để xóa các dòng đang lưu của tab đó.
- **Storage & JWT** đọc cookie và dữ liệu lưu trữ của trang trong hồ sơ hiện tại. Chọn một mục để xem giá trị. Hasaki giải mã JWT ngay trên máy để xem header, payload và hạn dùng. Chữ ký chưa được xác minh.
- **Vitals & Viewport** cho phép thử Desktop, Tablet 768 và Mobile 390. Tab RAM lấy từ tiến trình kết xuất khung chính, có thể dùng chung với tab khác. Dấu **—** cho biết chưa có số liệu. **F12 Full**, **F12** hoặc **Ctrl+Shift+I** mở DevTools đầy đủ.

Dock dùng Win32 và GDI+, gọi CDP qua COM của WebView2 hiện tại. Dữ liệu kiểm tra nằm trong bộ nhớ của phiên. Bảng giữ tối đa 256 request và 512 dòng console. Nội dung quá lớn có thể bị rút gọn.

### Phím tắt và khôi phục trang

- Nhấp lần đầu vào thanh địa chỉ hoặc nhấn Ctrl+L để chọn toàn bộ URL. Nhấp tiếp để đặt con trỏ hoặc kéo chuột để chọn một đoạn. Ctrl+K mở bảng tìm nhanh. Cả hai phím tắt hoạt động cả khi khung chính giữ bàn phím ở tab đầu hoặc sau Alt+Tab.
- Bấm ngoài hộp Proxy hoặc Tìm nhanh để hủy. Bấm ngoài hộp xác nhận đóng tương đương **Giữ lại**.
- Nếu tiến trình hiển thị trang dừng, Hasaki giữ địa chỉ và hiện **Tải lại**. F5 cũng mở lại trang. Dữ liệu chưa gửi trên trang có thể mất.
- Khi phát hiện lỗi tiến trình WebView2 hoặc panic Rust, Hasaki ghi đè một dòng trong `last-failure.txt` tại hồ sơ. Dòng này chỉ ghi thời gian, phiên bản, loại lỗi và vị trí mã nếu có. Hasaki không gửi nhật ký đi. Một số trường hợp Windows kết thúc ứng dụng có thể không tạo được tệp.

## Hasaki dành cho lập trình viên

Thanh tab ngang nằm ngay trên khung cửa sổ. Kéo vùng trống để di chuyển, nhấp đúp để phóng to hoặc thu về. Cuộn trên dải tab để xem thêm. Tab đang nghỉ có biểu tượng trăng khuyết. Tab trống, menu, ô địa chỉ, dấu trang và tìm nhanh đều dùng Win32/GDI+. Chỉ nội dung web và tiện ích cần WebView2.

![Hasaki nền tối, hồ sơ Dev với thanh dấu trang](docs/preview-dark.png)

[Ảnh giao diện sáng](docs/preview-light.png). Các ảnh được dựng từ cùng mã vẽ với ứng dụng. Tab, dấu trang và số MB trong ảnh là dữ liệu mẫu.

### Tab và thanh địa chỉ

- Kéo ngang thân tab hơn 6 px để sắp xếp lại. Thả chuột để giữ thứ tự mới, hoặc bấm **Esc** để hủy. Kéo tab nền vẫn giữ nguyên trang đang xem.
- Mỗi hồ sơ tự lưu tối đa 300 địa chỉ HTTPS gần đây, kể cả khi tắt lưu lịch sử đầy đủ. Hasaki lọc đường dẫn nhạy cảm, bỏ truy vấn và phần sau dấu #. Khi gõ, tên miền khớp đầu chuỗi được ưu tiên theo thời điểm và số lần truy cập. Windows mã hóa bằng DPAPI, macOS giới hạn quyền đọc và ghi tệp cho chủ tài khoản. Khi bật Urban, Hasaki tạm dừng đọc và lưu danh sách này. **Xóa lịch sử** cũng xóa các địa chỉ gần đây của hồ sơ.

- Bấm ô địa chỉ hoặc **Ctrl+L**. Hasaki tìm cục bộ trong tên miền, lịch sử phiên, lịch sử đã lưu bằng DPAPI và dấu trang. Danh sách có tối đa 10 mục, kèm tiêu đề và địa chỉ. Dùng ↑ / ↓ rồi Enter, hoặc bấm một dòng. Esc và bấm ra ngoài sẽ đóng danh sách. Dòng tìm kiếm gửi từ khóa đến Google khi được chọn.
- Biểu tượng trang lấy từ WebView2. Vòng xoay và nút **Dừng tải** xuất hiện khi tải trang. Tab mở trong 140 ms, thu lại trong 120 ms. Đóng tab cuối hoặc cửa sổ sẽ hỏi xác nhận. **Giữ lại** là mặc định, Esc hủy đóng.
- Bộ lọc quảng cáo vẫn áp dụng với tab web và bỏ qua các bảng `chrome-extension://`. Urban quản lý kết nối VPN trong hồ sơ đã bật tiện ích.

### Mở nhiều phiên song song

Chọn **Hồ sơ → Đổi tên hồ sơ…** để đặt tên hiển thị từ 1 đến 32 ký tự, kể cả cho hồ sơ Mặc định. Tên này nằm trong tệp `name`. Thư mục dữ liệu, ID truyền vào `--profile`, mật khẩu DPAPI, dấu trang và lịch sử vẫn giữ nguyên.

Bấm avatar để mở **Mặc định** hoặc **Tạo hồ sơ mới…**. Menu chỉ liệt kê Mặc định và hồ sơ đã tạo trong `profiles/p-*`. Tên từng dùng trên bản cũ vẫn xuất hiện nếu có thư mục tương ứng. Đóng mọi cửa sổ của hồ sơ cần xóa, chọn **Xóa hồ sơ…** từ một hồ sơ khác và xác nhận. Xóa sẽ mất cả dữ liệu web và kho mật khẩu của hồ sơ đó. Mỗi hồ sơ có cửa sổ riêng, dải màu trên tab, cookie, localStorage, cache, lịch sử, kho mật khẩu DPAPI, dấu trang và ngoại lệ quảng cáo riêng. Dữ liệu Default cũ được giữ nguyên. Chọn các **tên khác nhau** để thử nhiều tài khoản.

~~~powershell
.\gio.exe --profile Dev http://localhost:5173
.\gio.exe --profile QA http://localhost:5173
~~~

- Bấm biểu tượng quả địa cầu hoặc **⋮ → Proxy và DNS** trong cửa sổ thường. Chọn HTTP hoặc SOCKS5 và nhập `host:port`. Có thể dán cả `http://host:port` hoặc `socks5://host:port` không kèm tài khoản. Chọn **Trực tiếp** để dùng lại kết nối hệ thống. Chọn DNS rồi bấm **Áp dụng**. Nếu môi trường web đã chạy, lưu công việc trước khi xác nhận đóng tab và mở lại hồ sơ.
- Chọn DNS hệ thống, Cloudflare (1.1.1.1) hoặc AdGuard (94.140.14.14). Đây là cấu hình gửi cho WebView2. Runtime, chính sách máy hoặc proxy phân giải từ xa có thể thay đổi kết quả. **Kiểm tra IP** hiển thị IP qua [ipify](https://api.ipify.org?format=json) bằng kết nối HTTPS hiện hành của hồ sơ. Cấu hình chưa áp dụng chưa có hiệu lực. IP thoát không xác nhận nhà cung cấp DNS.
- Khiên hiển thị số yêu cầu bị chặn trên trang hiện tại. Bấm để tắt hoặc bật cho đúng tên miền rồi tải lại. Quy tắc tối giản chặn một số quảng cáo và tracker. `localhost`, `127.0.0.1` và `[::1]` luôn được bỏ qua. HTTP bên ngoài vẫn cần bạn xác nhận đúng origin trong tab hiện tại.
- **Ctrl+K** lọc theo tên và URL, kể cả tab nghỉ. Dùng ↑ / ↓ và Enter để chọn, Esc để đóng. **Ctrl+Shift+B** bật thanh dấu trang 28 px. Bấm trái mở trong tab hiện tại, bấm giữa mở tab mới, bấm phải để sửa hoặc xóa.
- **F12** hoặc **Ctrl+Shift+I** mở DevTools. Nút RAM cập nhật khoảng 6 giây một lần khi cửa sổ ở phía trước. Hasaki ưu tiên bộ nhớ riêng đang nằm trong RAM của ứng dụng và WebView2 cùng hồ sơ. Nếu Windows không cung cấp chỉ số riêng, Hasaki dùng working set. Bấm **Nghỉ tab nền** trên tab mới hoặc **Ctrl+Shift+S** để giải phóng các tab đủ điều kiện.

Các tài nguyên HTTPS của nhà cung cấp CAPTCHA được miễn lọc tại tên miền hoặc đường dẫn tương ứng. Hasaki để người dùng tự hoàn tất thử thách trên trang. Trình theo dõi nhập liệu chỉ chạy ở khung chính.

## Cập nhật Hasaki từ GitHub Releases

1. Khi chuyển sang kho phát hành mới, cài thủ công một lần theo hướng dẫn ở đầu trang.
2. Cửa sổ thường kiểm tra phiên bản sau 5 giây và mỗi 6 giờ. Khi mất mạng, Hasaki thử lại sau 1 giờ. Mở menu ba chấm → Kiểm tra cập nhật Hasaki để kiểm tra ngay hoặc xem lỗi. Phiên đo RAM không tự kiểm tra.
3. Khi có bản mới, nút **Cập nhật** có chấm đỏ xuất hiện bên phải thanh địa chỉ. Cửa sổ hẹp chỉ hiện mũi tên và chấm đỏ. Bấm để tải gói Windows x64 từ GitHub. Chờ Hasaki kiểm tra dung lượng, SHA-256 và phiên bản trong tệp chạy.
4. Lưu nội dung đang soạn và đóng các cửa sổ Hasaki khác. Chọn **Cài đặt và mở lại** để thay tệp chương trình. Từ 1.2.4, Hasaki lưu phiên trước khi khởi động lại và chỉ tải tab được chọn. Chọn **Để sau** hoặc Esc để hủy, giữ cửa sổ và chấm đỏ. Lần bấm sau sẽ tải lại.
5. Mở menu ba chấm → Giới thiệu Hasaki Browser để xem phiên bản đã cài. Nếu có lỗi khi thay tệp hoặc khởi động ngay sau khi thay, Hasaki thử khôi phục các tệp cũ. Nếu không khôi phục được, giữ thư mục .gio-update-… chứa bản sao .old và giải nén gói đầy đủ vào một thư mục khác.

Hasaki đọc [GitHub Releases](https://github.com/khuongtran02052001/hasaki-browser/releases) công khai. GitHub nhận địa chỉ IP và phiên bản Hasaki khi kiểm tra. Ứng dụng không yêu cầu token.

Mã nguồn nằm ở gốc repo. [HANDOVER.md](HANDOVER.md) ghi trạng thái bản dựng. Các ảnh trong docs/preview-light.png và docs/preview-dark.png được dựng bằng examples/preview.rs.

## Mở trình duyệt

1. Giải nén gio.exe vào thư mục có quyền ghi và chạy. Cần [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section) x64 trên Windows 10/11.
2. Dùng **Ctrl+L** để nhập địa chỉ hoặc tìm kiếm qua Google. Tab trống chưa tạo WebView. Khi mở trang web đầu tiên, Hasaki chép tiện ích từ điển và dữ liệu tra cứu vào hồ sơ ứng dụng, sau đó đăng ký với WebView2.
3. Hồ sơ của ứng dụng nằm ở `%LOCALAPPDATA%\GioBrowser\preview-03`. Dùng lại hồ sơ từ 0.3. Thoát bản cũ trước khi khởi động bản mới. Không xóa hồ sơ khi nâng cấp. Hồ sơ Gió 0.1, 0.2 và Chrome vẫn tách biệt.

## Tra ngay trên trang

Bôi đen **browser**, **ran** hoặc **thank you** trên một trang web thông thường. Thẻ hiện ngay cạnh vùng chọn, có nghĩa Anh–Việt và IPA, từ loại khi từ điển cung cấp. Dùng **Esc**, cuộn trang hoặc bấm ra ngoài để đóng. Có hỗ trợ chọn chữ với Shift và phím mũi tên. Đã bỏ nút Dịch, lệnh Ctrl+Shift+Y và luồng Google Dịch mở tab mới.

- **Ngoại tuyến**. Có 285.438 khóa tra cứu, gồm 147.218 từ gốc và cụm từ cùng 138.220 chuyển hướng. Từ điển không dịch trọn mọi câu. Với đoạn tiếng Anh từ 2 đến 10 từ chưa có nghĩa, bấm **Tra từng từ ngoại tuyến** để xem nghĩa rời mà không gửi đi.
- **Dịch một lần** gửi riêng văn bản chọn và cặp ngôn ngữ tới MyMemory qua HTTPS, tối đa 500 byte UTF-8. Dịch vụ nhận được IP và có hạn mức. Trường hợp quá tải, thẻ báo lỗi ngay tại chỗ. Không gửi URL trang cho MyMemory. Không chọn bí mật, thông tin tài khoản hay dữ liệu công việc nhạy cảm.
- **Tự dịch vùng chọn** cho phép gửi các vùng chọn chưa tra được trong tài liệu hiện tại. Dừng bằng **Tắt dịch tự động**, tải lại hoặc điều hướng. Hasaki không lưu quyền này vào đĩa. Từ có sẵn vẫn ưu tiên dữ liệu cục bộ.
- Chỉ chạy ở trang chính HTTP(S), bỏ qua ô soạn thảo, một số trang đăng nhập và trang có trường mật khẩu, OTP hoặc thẻ thanh toán nhận biết được. Một số ứng dụng, iframe, PDF hoặc trang có biểu mẫu ẩn có thể không hiện thẻ. Bộ lọc không thể nhận biết mọi nội dung nhạy cảm.
- Nguồn mặc định là Anh. Dịch trực tuyến có suy đoán thêm một số ngôn ngữ theo chữ viết và thuộc tính ngôn ngữ của trang. Kết quả có thể sai khi trang trộn nhiều ngôn ngữ.

### Vì sao vẫn dùng từ điển ngoại tuyến

Tệp nén và chỉ mục chiếm 4.772.285 byte nội dung. Tiện ích đọc chỉ mục 6.909 byte rồi giải nén theo nhu cầu, giữ tối đa hai khối. Dung lượng này không phải tổng RAM của JavaScript.

Chưa tích hợp Cambridge. Chuyển sang API sẽ gửi từ tra cho máy chủ, cần mạng, khóa và quyền phù hợp. Chưa có số đo cho thấy tra qua mạng tiết kiệm RAM.

## Urban VPN Proxy tùy chọn

1. Chọn một hồ sơ riêng nếu bạn có dữ liệu nhạy cảm. Tắt proxy thủ công trước khi bật Urban. Tiện ích dành cho người từ 18 tuổi, có quyền quản lý proxy, tab, tiện ích và đọc, sửa dữ liệu trên mọi trang trong hồ sơ ngay cả khi VPN ngắt. Khi Urban đang bật, Hasaki khóa kho mật khẩu và điều khiển proxy của hồ sơ đó. Xem [trang của tiện ích](https://chromewebstore.google.com/detail/urban-vpn-proxy/eppiocemhmnlbhjplcgkofciiegomcon) và [chính sách dữ liệu](https://www.urban-vpn.com/about-us/privacy/).
2. Chọn **⋮ → Tiện ích → Urban VPN**, đọc quyền và xác nhận. Hasaki tải CRX3 vào bộ nhớ, kiểm tra chữ ký của nhà phát hành và cửa hàng, ID, phiên bản, quyền và đường dẫn trước khi đăng ký với WebView2 của hồ sơ này.
3. Nút **U** hiện hoặc ẩn bảng Urban. Chọn quốc gia rồi bấm **Connect** nếu cần. Kiểm tra trạng thái kết nối và IP trong chính hồ sơ này. Ẩn bảng vẫn có thể giữ kết nối. Ngắt trong Urban trước khi thoát. WebView2 có thể thiếu một số API của Chrome và Hasaki không tự khóa mạng khi VPN ngắt.
4. Để cài bản mới, gỡ Urban khỏi hồ sơ rồi cài lại. Nếu bảng trống, cập nhật WebView2 Evergreen. Mục **Urban VPN cho Windows** chỉ mở [trang chính thức](https://www.urban-vpn.com/free-products/free-windows-vpn/). Ứng dụng Windows riêng có thể ảnh hưởng tới kết nối của cả máy.

**Nâng cấp từ bản có cửa sổ Urban riêng.** Hasaki không tự chuyển gói hay dữ liệu cũ vào bất kỳ hồ sơ nào. Vào **Mặc định → Tiện ích → Dọn dữ liệu Urban bản cũ…** nếu muốn xóa gói và dữ liệu web của cửa sổ cũ.

## Điều khiển và bộ nhớ

| Thao tác | Phím |
|---|---|
| Thanh địa chỉ, mở tab, đóng tab, khôi phục | Ctrl+L, Ctrl+T, Ctrl+W, Ctrl+Shift+T |
| Chuyển tab, chọn tab cuối | Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+9 |
| Xếp địa chỉ chờ tải, danh sách tab | Alt+Enter, Ctrl+B |
| Cho tab đủ điều kiện nghỉ | Ctrl+Shift+S |
| Lưu trang, ẩn/hiện thanh dấu trang | Ctrl+D, Ctrl+Shift+B |
| Tìm nhanh tab, dấu trang, lịch sử | Ctrl+K, ↑ / ↓, Enter, Esc |
| Mở DevTools | F12 hoặc Ctrl+Shift+I |
| Lịch sử, tải về | Ctrl+H, Ctrl+J |
| Tiện ích, bảo mật, mật khẩu | Ctrl+Shift+E, Ctrl+Shift+P, Ctrl+Shift+K |

Nút RAM hiển thị bộ nhớ của Hasaki và nhóm tiến trình WebView2 trong hồ sơ. Chế độ **Tự động** chọn 1–3 trang theo RAM vật lý còn trống. Có thể chọn cố định 1, 3, 6 hoặc tắt. Nhấp phải để ghim tab, bấm chuột giữa để đóng tab chưa ghim. Tab chờ chưa tạo WebView. Tab nghỉ tải lại địa chỉ khi được chọn, có thể mất trạng thái soạn thảo hoặc lịch sử lùi/tiến. Phát hiện sửa biểu mẫu, âm thanh, video và tải tệp chỉ có tính hỗ trợ. Giữ các tab họp, soạn thảo và giao dịch quan trọng.

## Đo 20 tab trên Windows

1. Công cụ đo chỉ có trong bản tự build từ mã nguồn. Chạy do-ram-20-tab.exe cạnh gio.exe trong target/x86_64-pc-windows-msvc/release. Cần Chrome và WebView2 x64. Không cần quyền quản trị hay đăng nhập.
2. Công cụ mở Chrome trước, sau đó mở Hasaki, mỗi bên bằng một hồ sơ tạm mới. Mỗi trình duyệt tải 20 lần đúng một địa chỉ HTTP trên máy. Trang không dùng tài nguyên ngoài. Trình duyệt có thể vẫn chạy dịch vụ nền riêng. Giữ nguyên hai cửa sổ, không mở thêm trang hoặc thu nhỏ trong khi đo.
3. Khi nhận đủ 40 xác nhận, công cụ đo lần A với Hasaki tạm tắt chế độ cho tab nghỉ. Lần B bật Cân bằng, chờ Hasaki còn ba trang chạy và 17 tab nghỉ. Mỗi mốc lấy trung vị của bảy cặp mẫu. Mở lại tab nghỉ sẽ tải lại trang.
4. Xem số đo trong cửa sổ công cụ và tệp **Ket-qua-RAM-20-tab-…txt** cạnh chương trình, hoặc đường dẫn dự phòng trong thư mục tạm nếu không ghi được. Dấu âm ở mục chênh lệch nghĩa là Hasaki dùng ít RAM riêng hơn trong lần đo đó. Nếu chỉ có Working Set, có thể đếm trùng và công cụ không xếp hạng.
5. Công cụ gửi lệnh đóng hai cửa sổ thử rồi dọn hồ sơ tạm. Trường hợp thiếu quyền, thiếu trang, hồ sơ bị khóa hoặc tab không nghỉ đúng số lượng, xem thông báo trên màn hình. Nếu còn thư mục tạm, công cụ sẽ in vị trí.

Bấm nút RAM trên thanh công cụ để chọn chế độ bộ nhớ. Lệnh **Đo RAM Hasaki và Chrome** trong menu này chỉ chụp số liệu tức thời của Hasaki hiện tại và tất cả Chrome trong phiên người dùng. Bài đo 20 tab dùng tệp EXE riêng để loại bỏ các phiên khác.

## Riêng tư và mật khẩu

- Menu Bảo mật (Ctrl+Shift+P) cho phép kiểm tra nguồn và xóa dữ liệu. Lịch sử Hasaki mặc định trong phiên, tối đa 500 bản ghi. Bật lưu mới dùng DPAPI cho lịch sử đã lọc. Cookie, lịch sử và bộ nhớ đệm của WebView2 nằm trong hồ sơ riêng trên đĩa. Tắt lưu lịch sử Hasaki không tạo chế độ ẩn danh. Dấu trang lưu dạng văn bản.
- Chỉ có nhập CSV do người dùng xuất từ Chrome. **Không có Chrome Sync trực tiếp**. Trong mã nguồn, thử với `demo.csv` và `https://example.com/`. Bấm Ctrl+Shift+K trong cửa sổ thường và chọn nhập CSV. Khi xác nhận, toàn bộ kho hiện có của hồ sơ dùng chung từ 0.3 bị thay. Không gửi CSV, thư mục hồ sơ hoặc tệp DPAPI cho người khác.
- Kho dùng DPAPI theo tài khoản Windows, chưa kiểm toán. Chỉ hiện tài khoản trùng nguồn HTTPS và cổng. Ứng dụng khác có thể đọc clipboard trước khi Hasaki thử xóa sau khoảng 12 giây. Không dùng bản thử làm nơi lưu duy nhất.

## Nguồn và giấy phép

Dữ liệu dựa trên Từ điển Anh–Việt thichhoc.com (thichhoc-dict), giấy phép CC BY-SA 4.0.
https://github.com/thichhoc-org/thichhoc-dict
Các nguồn gồm WordNet 3.1 (Princeton), CMUdict (CMU), Wiktionary.
Đã chỉnh sửa dữ liệu. Bản dữ liệu dẫn xuất áp dụng cùng [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). Mã ứng dụng MIT. Giấy phép nằm trong mã nguồn ở LICENSE, licenses/ và extension/translate/ATTRIBUTION.txt. Gói phát hành nhúng các thông báo này trong gio.exe.

Gói nguồn có `HANDOVER.md`, `WORKLOG.md`, `Cargo.lock`, mã tiện ích, dữ liệu đã nén, công cụ xây dựng, kiểm thử, nhật ký và quy trình phát hành. Hướng dẫn cũ trong `docs/` chỉ dùng để đối chiếu.

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and Reviewers**: [khuongtran02052001](https://github.com/khuongtran02052001)
- **Approvers**: [khuongtran02052001](https://github.com/khuongtran02052001)
- **Privacy**: This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.
