# peaTag – giao diện desktop (GPUI)

Đang ghép dần lõi xử lý thật của bản egui cũ vào giao diện GPUI (giữ nguyên thiết kế giao diện).

**Lượt 2/5 – lõi HTML/ID:** nạp tệp thật, gắn `data-builder-id` / `data-editable`, kế thừa ID ở chế độ Cập nhật.
Dịch (từ điển + API nền) ở Lượt 3; xem trước từng dòng, diff từng từ và xuất tệp ở Lượt 4.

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
  model.rs           dữ liệu giao diện đọc (Lang, Segment, FileEntry...) dựng từ kết quả của engine
  app.rs             view gốc: trạng thái, nạp tệp nền, đổi chế độ
  app/header.rs      chế độ Tạo mới / Cập nhật, vùng nạp tệp, chọn theme
  app/sidebar.rs     danh sách tệp, lọc theo trạng thái
  app/workspace.rs   2 khung đối chiếu (Mã HTML / Xem trang), cuộn đồng bộ
  app/footer.rs      ngôn ngữ xuất, tùy chọn, bảng thống kê, nút hành động chính
  ui/components.rs   nút, công tắc, segmented control, nhãn trạng thái
  ui/icons.rs        bộ icon SVG
  engine/            lõi xử lý nghiệp vụ, KHÔNG phụ thuộc GPUI (cargo test chạy riêng được)
    tagger/          gắn thẻ + kế thừa ID — chuyển nguyên văn từ bản egui (thêm duy nhất base_builder_id)
    units.rs         "đơn vị dịch" của tài liệu đã gắn thẻ; phân loại thêm / sửa / xoá
    project.rs       quét thư mục, đọc tệp, khớp tệp mới với bản đã xuất, pipeline gắn thẻ
    naming.rs        quy tắc tên tệp xuất `{tên}_{ngôn ngữ}.html`
```

## Chế độ Cập nhật

Giao diện chỉ có một vùng nạp, nên bản đã xuất được nhận theo hai cách:

1. **Thả cùng lúc:** tệp nào đã mang `data-builder-id` được coi là bản đã xuất (tham chiếu, không hiện trong danh sách).
2. **Tự tìm trên đĩa:** nếu không thả, peaTag tìm `<tên>_en.html` (hoặc `_en_v2`, bản mới nhất) cạnh tệp mới.

Chỉ dùng bản **tiếng Anh** để kế thừa ID vì so khớp dựa vào nội dung gốc.

## Còn lại

- **Dịch** (từ điển `local_dict.json`, API dịch nền, 4 chỉ số thống kê): Lượt 3. Hiện các đoạn VI / ZH / JA đều là "Chưa dịch".
- **Xem trước từng dòng, diff từng từ, xuất tệp hàng loạt:** Lượt 4. Nút xuất hiện chưa ghi tệp nào.
