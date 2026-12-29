# Phát hành Hasaki Browser từ máy cục bộ

Mã nguồn và bản phát hành cùng ở [khuongtran02052001/hasaki-browser](https://github.com/khuongtran02052001/hasaki-browser). Chạy lệnh tại thư mục gốc chứa `Cargo.toml`. Nhánh chính là `main`, tag có dạng `browser-v<major>.<minor>.<patch>`, ví dụ `browser-v1.2.3`. Repo không có workflow tự động. Mọi lệnh bên dưới chạy trên máy cục bộ.

## Chuẩn bị

- Dùng Python 3.11 trở lên, Rust 1.91.1 với rustfmt và Clippy, Git và GitHub CLI. Máy phát hành cần quyền ghi repo qua Git và `gh`. Tài khoản tải ứng dụng không cần token.
- Trên Windows x64, cài Visual Studio Build Tools C++ với Windows SDK, thêm `rc.exe` vào PATH, cài target `x86_64-pc-windows-msvc` và WebView2 Evergreen. Dùng phiên desktop tương tác để kiểm tra cửa sổ.
- Trên macOS, cài Xcode, cả hai target `aarch64-apple-darwin` và `x86_64-apple-darwin`. Khi build chéo Windows cần thêm cargo-xwin, llvm-rc và lld-link. Build chéo không chạy được hai smoke test Windows. Luôn kiểm tra trên máy Windows với đúng mã nguồn trước khi phát hành chung.

```sh
git switch main
git pull --ff-only origin main
git status --short
python -m venv .venv
```

Kích hoạt môi trường bằng `.\.venv\Scripts\Activate.ps1` trên PowerShell hoặc `source .venv/bin/activate` trên macOS. Sau đó chạy

```sh
python -m pip install --require-hashes --only-binary=:all: -r tests/requirements-release.txt
python tools/release.py --dry-run
```

Kiểm tra trước khi phát hành trên Windows

```sh
cargo fmt --all -- --check
cargo test --locked --target x86_64-pc-windows-msvc
cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets -- -D warnings
cargo build --release --locked --target x86_64-pc-windows-msvc
python tests/verify_release.py
python -m unittest discover -s tests -p "test_*.py"
python tests/smoke_standalone.py
python tests/smoke_sso.py
```

Để thử đúng ZIP đã tải trên Windows, từ gốc repo mở PowerShell và dùng một thư mục trống dưới `target`. Kiểm tra SHA-256 của ZIP với ghi chú phát hành trước khi chạy EXE. Các lệnh sau giả định tệp nằm trong Downloads.

```powershell
$zip = "$HOME\Downloads\Hasaki-1.2.3-Windows-x64.zip"
$target = "smoke-" + [guid]::NewGuid().ToString("N")
Expand-Archive -LiteralPath $zip -DestinationPath "target\$target\release"
python tests/verify_release.py --target $target --zip $zip
if ($LASTEXITCODE -ne 0) { throw "ZIP verification failed" }
python tests/smoke_standalone.py --target $target
if ($LASTEXITCODE -ne 0) { throw "Standalone smoke failed" }
python tests/smoke_sso.py --target $target
```

Trên Mac, thử mở từng gói sau khi build. Chạy bản arm64 trên Apple Silicon và bản x86_64 trên Intel hoặc qua Rosetta. Bài thử mở hồ sơ tạm, tải trang localhost và đợi JavaScript gọi lại máy chủ trước khi yêu cầu ứng dụng thoát.

```sh
tmp=$(mktemp -d)
unzip -q dist/Hasaki-1.2.3-macOS-arm64.zip -d "$tmp"
python tests/smoke_macos.py "$tmp/Hasaki Browser.app"
```

Thay `arm64` bằng `x86_64` và dùng thư mục tạm mới để thử bản Intel.

## Ký số

Mặc định không cần chứng thư trả phí. Windows để EXE chưa ký. macOS ký ad-hoc. Không lưu khóa, mật khẩu hoặc chứng thư trong repo.

- Windows dùng `HASAKI_WIN_SIGN_PFX` và tùy chọn `HASAKI_WIN_SIGN_PASSWORD`, hoặc dùng đồng thời `HASAKI_TRUSTED_SIGNING_DLIB` và `HASAKI_TRUSTED_SIGNING_METADATA` với đăng nhập Azure. Có thể đặt `HASAKI_SIGNTOOL` và `HASAKI_TIMESTAMP_URL`. Ký và kiểm tra bằng SignTool trước khi tạo ZIP. Dự án OSS có thể [nộp đơn SignPath](https://signpath.org/apply) với giấy phép, URL kho công khai và quy trình build.
- macOS dùng `APPLE_SIGN_IDENTITY` cho Developer ID Application. Lưu thông tin notarization trong Keychain bằng notarytool với profile `hasaki-notary` hoặc tên trong `APPLE_NOTARY_PROFILE`. Script gửi notarization, gắn và xác minh ticket rồi mới nén. Sau khi có hai ZIP, script dùng Cask hiện tại để tạo `dist/hasaki-browser.rb` với phiên bản và SHA-256 mới. Trên Mac, lệnh đầy đủ `--bump --push --publish` đối chiếu hai mã rồi commit và đẩy riêng `Casks/hasaki-browser.rb` trước khi tạo draft. Tag trỏ tới commit chứa Cask. Nếu dùng riêng `--publish`, hãy đối chiếu và đồng bộ tap với Cask chính thức sau khi phát hành. Đóng gói lại có thể đổi SHA-256.
- Đặt `HASAKI_MINISIGN_KEY` là đường dẫn khóa bí mật hoặc `HASAKI_GPG_KEY` là định danh khóa để ký `SHA256SUMS.txt`. Chọn một cơ chế. Khi chưa có khóa, chỉ xuất checksum.

## Tạo bản phát hành

Commit thay đổi và bảo đảm cây làm việc sạch. Xác thực bằng `gh auth login` và kiểm tra quyền Git. Để tăng patch đúng một lần, commit, push và phát hành, chạy

```sh
python tools/release.py --bump --push --publish
```

Windows mặc định đóng gói hai tên ZIP `Hasaki-<version>-Windows-x64.zip` và `Gio-<version>-Windows-x64.zip`, cùng một `gio.exe`. Trên Mac mặc định `--platform all` gồm cả hai ZIP macOS và Cask. Chọn nền tảng trước khi phát hành. Mỗi tag dùng một lần.

Nếu đã tăng version và đẩy lên main, dùng `python tools/release.py --publish` trên đúng commit. Không lặp lại `--bump`. Khi đã có draft, dừng và đối chiếu draft cùng revision trước khi xử lý. Không thay thế tag đã công bố. Hook tùy chọn `python tools/install_hook.py` chỉ kiểm định local, không phát hành.

Script kiểm tra repo public, SHA của main, tag và draft trùng. Sau khi tải lên draft, script đối chiếu toàn bộ tên, trạng thái, số byte, digest `sha256:` từ GitHub API và dòng `SHA-256 (<filename>): <64-hex>` trong ghi chú với tệp local. Nếu thiếu hoặc lệch, giữ draft. Sau khi công khai, kiểm tra lại tag, release và từng tệp. File checksum không tự băm chính nó.
