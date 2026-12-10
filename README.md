# peaTag – giao diện desktop (GPUI)

Đang ghép dần lõi xử lý thật của bản egui cũ vào giao diện GPUI (giữ nguyên thiết kế giao diện).

**Lượt 2/5 – lõi HTML/ID:** nạp tệp thật, gắn `data-builder-id` / `data-editable`, kế thừa ID ở chế độ Cập nhật.
**Lượt 3/5 – dịch:** từ điển `local_dict.json`, API dịch chạy nền, 4 chỉ số thống kê.
**Lượt 4A – xuất tệp:** ghi `{tên}_{ngôn ngữ}.html` hàng loạt, không ghi đè.
Xem trước từng dòng HTML thật và diff từng từ ở Lượt 4B.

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
    lang.rs          ngôn ngữ xử lý (EN / VI / ZH / JA)
    translate/       từ điển local_dict.json, API dịch nền (MyMemory), thống kê — chuyển từ bản egui
    export.rs        dịch HTML đã gắn thẻ rồi ghi tệp xuất hàng loạt
```

## Chế độ Cập nhật

Giao diện chỉ có một vùng nạp, nên bản đã xuất được nhận theo hai cách:

1. **Thả cùng lúc:** tệp nào đã mang `data-builder-id` được coi là bản đã xuất (tham chiếu, không hiện trong danh sách).
2. **Tự tìm trên đĩa:** nếu không thả, peaTag tìm `<tên>_en.html` (hoặc `_en_v2`, bản mới nhất) cạnh tệp mới.

Chỉ dùng bản **tiếng Anh** để kế thừa ID vì so khớp dựa vào nội dung gốc.

## Dịch

- **Tra từ điển trước:** `local_dict.json` (khoá là văn bản gốc tiếng Anh viết thường, giá trị theo mã `vi` / `zh` / `ja`; tiếng Trung chỉ dùng khoá `zh`). Khi chạy `cargo run` bản debug, file được đọc ở thư mục dự án; bản release đọc cạnh file `.exe`.
- **API dịch online mặc định TẮT** khi mới khởi động. Bật công tắc ở chân trang thì các đoạn chưa dịch (của ngôn ngữ xuất đã chọn) được gửi đi dịch ở luồng nền, giao diện không đơ; bản dịch về tới đâu hiện tới đó. Đoạn ngắn (1–12 từ) được lưu tiếp vào `local_dict.json`.
- **Không gửi đi dịch:** số điện thoại, email, Lorem Ipsum (tính vào "Bỏ qua"). Thông báo lỗi do API trả về không bị lưu nhầm thành bản dịch.
- **Tắt công tắc API** thì các bản dịch online đã lấy được tính lại là "Chưa dịch" (giữ văn bản gốc), đúng quy ước của bảng thống kê.
- Dịch cả thuộc tính `placeholder`, `alt`, `title`, `content`, `value`.
- Gửi MyMemory thì tiếng Trung vẫn dùng mã `zh-CN` (chỉ đổi ở lúc gọi API, khoá trong từ điển vẫn là `zh`).
- Nút xuất bị chặn khi API còn đang dịch dở, để không ra tệp lẫn tiếng Anh.

## Xuất tệp

- Mỗi tệp hợp lệ × mỗi ngôn ngữ đã chọn thành một tệp `{tên}_{ngôn ngữ}.html` nằm **cạnh tệp nguồn** (vd `index_vi.html`).
- Trùng tên thì tự thêm `_v2`, `_v3`... — **không bao giờ ghi đè**. Tệp nguồn đã mang hậu tố (vd `index_en.html`) được bóc hậu tố cũ trước, không ra `index_en_en.html`.
- Công tắc "Hậu tố ngôn ngữ" quyết định có nối `_vi`... vào `data-builder-id` hay không.
- Chạy ở luồng nền. Xuất xong, tệp chuyển sang "Xong"; lỗi ghi tệp được báo trong thông báo và tệp đó vẫn ở trạng thái "Chờ".
- Khi API tắt, bản dịch online lấy trong phiên **không** được ghi vào tệp xuất (khớp bảng thống kê: tắt = "Chưa dịch").

## Còn lại

- **Lượt 4B – xem trước từng dòng HTML thật, diff từng từ:** khung "Mã HTML" hiện vẫn là danh sách đoạn (có `data-builder-id`) như thiết kế ban đầu.
