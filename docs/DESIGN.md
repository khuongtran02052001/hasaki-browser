# Hasaki 1.0

[Mẫu Desktop UI/UX trong dự án Stitch](https://stitch.withgoogle.com/projects/11180847866972639129)

## Bề mặt và độ tương phản

| Vai trò | Tối | Sáng |
|---|---|---|
| Khung, trang mới | `#0E1117` | `#F3F5F8` |
| Tab chọn, thanh công cụ, thẻ, bảng | `#161B22` | `#FFFFFF` |
| Ô nhập | `#0D1117` | `#F3F5F8` |
| Viền và rê chuột | `#262C36`, `#30363D` | `#D8DEE6`, `#E4EAF2` |
| Chữ chính và phụ | `#F0F6FC`, `#8B949E` | `#0F172A`, `#475569` |
| Nhấn chính, phụ, kết nối | `#14B8A6`, `#38BDF8`, `#22C55E` | `#0D9488`, `#0369A1`, `#16A34A` |

Dùng Segoe UI cho nhãn và Consolas cho bộ nhớ. Chỉ monogram H chuyển màu. Tránh làm mờ nền, hiệu ứng kính, ảnh nền lưu thường trực hoặc WebView để dựng vỏ.

## Hình học

- Dùng DIP và làm tròn biên theo DPI thực. Dải tab 42, thanh công cụ 44, dấu trang 28. Vùng bấm nút + là 36 × 36, nút × là 26 × 26. Tab chung trục icon và tiêu đề, bo trên 8, dải nhấn cao 2. Chân tab tiếp giáp thanh công cụ.
- Logo H kích thước 18 ở góc cửa sổ, 16 trong tab và 64 trên trang mới. Lưới bốn cột gồm tối đa một hàng URL gần đây và hai hàng cố định, bo 12, viền 1. Khi thiếu chiều cao, thu gọn logo và các ô để giữ đủ hàng.
- Bảng Proxy & DNS 368 × 324, bo 14. Nút bấm và vùng nhập phải sẵn sàng ngay khi hiện. Hủy bằng Esc hoặc bấm ngoài.

## Chuyển động

WM_TIMER theo sự kiện, khoảng 16 ms. Tab mở 140 ms, đóng 120 ms, dải chọn trượt 120 ms, màu rê chuột đổi trong 90 ms. Bảng hiện trong 110 ms, trượt xuống 6 DIP, không đổi kích thước. Tôn trọng SPI_GETCLIENTAREAANIMATION. Dừng khi hết hiệu ứng và không còn tab đang tải trong vùng hiển thị. Không dùng số liệu mẫu trong ảnh để suy ra RAM, CPU hoặc tốc độ khung hình thực.

## Dựng ảnh từ thư mục browser

Dùng Rust đã khóa phiên bản phụ thuộc và `rsvg-convert`. Ảnh minh họa không chụp Windows, không chứa lịch sử thật.

~~~bash
cargo build --locked --example preview
for mode in dark light menu network profiles extensions update; do
  opts="dark $mode marks"
  if [ "$mode" = light ]; then opts="light marks"; fi
  cargo run --quiet --locked --example preview -- $opts | rsvg-convert > "docs/preview-$mode.png"
done
~~~
