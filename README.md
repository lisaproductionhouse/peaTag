# peaTag – giao diện desktop (GPUI)

Bước 1: khung bố cục tổng thể, chạy hoàn toàn bằng dữ liệu giả lập (chưa đọc HTML thật, chưa gọi API).

## Chạy thử

```bash
cargo run
```

Cần Rust stable bản mới (`rustup update`). Lần biên dịch đầu tiên khá lâu vì GPUI có nhiều phụ thuộc.

- **Windows:** Visual Studio Build Tools (MSVC + Windows SDK).
- **macOS:** cần Xcode đầy đủ vì GPUI biên dịch shader Metal. Nếu báo thiếu công cụ `metal`, chạy `xcodebuild -downloadComponent MetalToolchain`.
- **Linux (Debian/Ubuntu):** `sudo apt install build-essential pkg-config libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev libvulkan1` và driver hỗ trợ Vulkan.

## Cấu trúc

```
src/
  main.rs            mở cửa sổ, đặt theme ban đầu theo hệ thống
  theme.rs           bảng màu sáng/tối, màu nhấn #673ab7
  assets.rs          nhúng bộ icon SVG vào file thực thi
  mock.rs            dữ liệu giả lập: 7 tệp HTML, bản dịch VI/EN/CN, thay đổi giữa 2 lần xuất
  app.rs             view gốc: trạng thái và các thao tác
  app/header.rs      chế độ Tạo mới / Cập nhật, vùng nạp tệp, chọn theme
  app/sidebar.rs     danh sách tệp, lọc theo trạng thái
  app/workspace.rs   2 khung đối chiếu (Mã HTML / Xem trang), cuộn đồng bộ
  app/footer.rs      ngôn ngữ xuất, tùy chọn, bảng thống kê, nút hành động chính
  ui/components.rs   nút, công tắc, segmented control, nhãn trạng thái
  ui/icons.rs        bộ icon SVG
```

## Đang giả lập

- **Chọn tệp:** thêm 2 tệp mẫu thay cho hộp thoại hệ thống.
- **Kéo thả tệp .html thật vào cửa sổ:** chỉ lấy tên tệp, nội dung vẫn là dữ liệu mẫu.
- **Xuất / Cập nhật:** đánh dấu tệp là đã xuất và hiện thông báo, chưa ghi tệp ra đĩa.
