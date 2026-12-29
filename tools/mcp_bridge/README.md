# Hasaki Dev · MCP trên Windows

Giải nén nguyên gói. Dùng Python 3.11 hoặc 3.12, chạy PowerShell trong thư mục chứa thư mục tools.

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r tools\mcp_bridge\requirements.txt
.\gio.exe --profile Dev --ai-debug-port=9222 http://localhost:5173/
```

Đặt gio.exe từ ZIP Windows cạnh thư mục tools hoặc dùng đường dẫn đầy đủ. Mở máy chủ FE trước. Xác nhận trong cửa sổ Dev. Thay đường dẫn dưới đây bằng đường dẫn đã giải nén. Máy khách hỗ trợ MCP stdio dùng cùng lệnh và tham số.

```json
{
  "mcpServers": {
    "hasaki": {
      "command": "C:\\Hasaki\\.venv\\Scripts\\python.exe",
      "args": ["C:\\Hasaki\\tools\\mcp_bridge\\server.py"],
      "env": {"HASAKI_PORT": "9222"}
    }
  }
}
```

Cấu hình TOML cho Codex

```toml
[mcp_servers.hasaki]
command = 'C:\Hasaki\.venv\Scripts\python.exe'
args = ['C:\Hasaki\tools\mcp_bridge\server.py']
env = { HASAKI_PORT = "9222" }
```

Dùng list_tabs rồi switch_tab với id vừa nhận. Log bắt đầu khi kết nối tab, tối đa 200 sự kiện. Dùng reload để ghi lại lỗi lúc khởi tạo. Đổi tab sẽ bỏ log cũ. Nếu WebView2 thay target, gọi lại list_tabs. Với màn hình nhạy cảm, không dùng chế độ AI.

| Nhóm | Lệnh |
| --- | --- |
| Tab | list_tabs, open_tab, switch_tab, navigate, reload |
| Giao diện | screenshot, resize_viewport, get_dom_snapshot, get_computed_styles |
| Thao tác | click, fill, press_key, scroll, evaluate_js |
| Chẩn đoán | get_console_logs, get_page_errors, get_failed_requests, get_web_vitals |

Chỉ dùng localhost, 127.0.0.1 hoặc [::1] và tài khoản thử nghiệm. CDP cục bộ không có xác thực. Phần mềm khác trên máy có thể kết nối trực tiếp. Các giới hạn của MCP không ràng buộc máy khách CDP trực tiếp. evaluate_js thực thi mã với quyền của trang, ảnh chụp và console có thể chứa thông tin riêng. Không cấp quyền tự động cho tác nhân không tin cậy. Stop AI đóng cửa sổ Dev. Dữ liệu thử nghiệm còn trong hồ sơ Dev cho đến khi xóa hồ sơ.
