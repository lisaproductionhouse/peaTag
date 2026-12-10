# Ghi chú ghép logic egui → giao diện GPUI

## 1. Tiến độ theo từng lượt

| Lượt | Nội dung | Trạng thái |
|---|---|---|
| 1 | Phân tích kiến trúc hai mã nguồn | Xong |
| 2 | Lõi HTML / ID: `tagger/` chuyển **nguyên văn**, chỉ thêm `builder_ids` | Xong |
| 3 | Dịch nền + từ điển (`translate/`), lớp dữ liệu thật (`doc`, `files`, `pipeline`, `view`) | Xong |
| 4 | Xuất tệp (`export`) + nối toàn bộ vào giao diện GPUI | Xong |
| 5 | Biên dịch & chạy thử | **Chưa làm được** — xem mục 4 |

## 2. Bản đồ ghép

| Bản egui cũ | Bản hợp nhất |
|---|---|
| `tagger/` (detect, matching, mod) | `engine/tagger/` — giữ nguyên, thêm `builder_ids()` |
| `translate/` (dict, backend, apply, mod) | `engine/translate/` — bỏ `egui::Context`; thêm `generation`, `UnitStatus`, `translate_html_detailed`, `apply_translation_ordered` |
| `export.rs` | `engine/export.rs` — không còn phụ thuộc `AppState` |
| `state.rs` (`match_key`, `rebuild_pipeline`) | `engine/files.rs` + `engine/pipeline.rs` (tách 2 giai đoạn, có bộ nhớ đệm) |
| `diff.rs` (diff + `LayoutJob`) | `engine/view.rs` (chỉ dữ liệu) + `app/workspace.rs` (vẽ bằng theme GPUI) |
| `ui/*` (egui) | **Bỏ hoàn toàn** — dùng giao diện GPUI |
| `walkdir`, `eframe`, `serde` | Bỏ khỏi `Cargo.toml` (quét thư mục bằng `std::fs`; `serde` không được dùng trực tiếp) |
| `mock.rs` | Xoá — thay bằng `engine::doc` |

Phiên bản thư viện lõi giữ đúng bản đã biên dịch được ở egui (khoá trong `Cargo.lock` cũ):
scraper 0.27.0, html5ever 0.39.0, ego-tree 0.11.0, similar 3.2.0, ureq 3.4.0.

## 3. Giao diện: giữ gì, đổi gì

Giữ nguyên bố cục, kích thước, bảng màu, luồng thao tác, các thành phần dùng chung. Chỉ đổi:

- **Dữ liệu** hai khung và sidebar lấy từ tệp thật thay cho đoạn giả lập; mọi dòng cao đúng
  21px nên hai khung luôn thẳng hàng; dòng dài cuộn ngang được; tệp hơn 400 dòng chỉ dựng phần
  đang nhìn thấy để cuộn mượt.
- **Chuỗi mô tả mock** cho khớp thực tế: gợi ý ở header (`data-pt` → `data-builder-id`,
  `data-editable`), nhãn lỗi "Lỗi phân tích" → "Lỗi đọc tệp", thanh địa chỉ ở *Xem trang* hiện
  đường dẫn tệp thay cho tên miền `pea.studio` giả.
- **Nút "Nạp tệp mẫu"** ở trạng thái trống → "Chọn tệp" (không còn dữ liệu mẫu).
- **Thêm** (cần thiết, dùng lại các thành phần có sẵn): kiểu thông báo lỗi; trạng thái trống
  "Chưa có bản đã xuất"; nhãn "Mới" ở sidebar cho tệp chưa có bản đã xuất; lý do "Đang chờ API
  dịch online…" khi nút xuất bị khoá.

## 4. Chưa thể kiểm chứng ở đây — cần CI biên dịch

Môi trường làm việc không có Rust và không có mạng, nên **chưa biên dịch được lần nào**. Đã làm
thay thế: chuyển nguyên văn mọi logic đã chạy ở bản cũ; rà soát thủ công từng file; kiểm tra cân
bằng ngoặc, đối chiếu chéo mọi tên hàm/struct/trường; chạy thử bằng Python thuật toán tô cú
pháp/cắt dòng. Nếu CI báo lỗi, nhiều khả năng nằm ở các lời gọi GPUI mới (đều đã tách riêng, sửa
nhanh):

| Chỗ | Giả định về `gpui 0.2` | Nếu sai |
|---|---|---|
| `app.rs` `ensure_polling`, `pick_files` | `cx.spawn(async move \|this, cx\| …)` (async closure) | đổi sang `cx.spawn(\|this, mut cx\| async move { … })` |
| `app.rs` `ensure_polling` | `cx.background_executor().timer(Duration)` | đổi sang `smol::Timer` hoặc tương đương |
| `app.rs` `pick_files` | `PathPromptOptions { files, directories, multiple, prompt }` | bỏ/thêm trường `prompt` cho khớp bản gpui |
| `workspace.rs` `code_view` | `.overflow_scroll()` | thay bằng `.overflow_y_scroll()` (mất cuộn ngang) |
| `workspace.rs` `visible_lines` | `ScrollHandle::offset()` / `bounds()`, `f32::from(Pixels)` | xoá hàm, cho `range = 0..total` |
| `workspace.rs` `code_line` | `.whitespace_nowrap()`, `.min_w(Pixels)` | thay bằng `.truncate()` / `.min_w_0()` |

Cách xác minh nhanh: đẩy lên nhánh `main` để chạy workflow, hoặc cục bộ `cargo build --release`
rồi `cargo test`. Gửi lại toàn bộ thông báo lỗi nếu có — sửa theo từng dòng là xong.

## 5. Quyết định khi giao diện mới và logic cũ không khớp hẳn

Theo nguyên tắc "giao diện GPUI là chuẩn, logic nghiệp vụ lấy từ egui":

1. **Công tắc "Hậu tố ngôn ngữ"** chỉ điều khiển hậu tố trong `data-builder-id` (đúng bản egui:
   `append_lang_suffix_to_id`, bóc hậu tố cũ trước khi thêm). **Tên tệp xuất luôn là
   `{tên}_{ngôn ngữ}.html`** — mock từng mô tả `about.vi.html` / `vi/about.html` nhưng đó chỉ là
   dữ liệu giả. Nếu muốn khi tắt công tắc thì đổi sang thư mục ngôn ngữ, chỉ cần sửa
   `export::save_all` và `HtmlDoc::output_path`.
2. **Chế độ Cập nhật chỉ có một vùng thả** (bản egui có thêm ô "File Cũ"): xem README mục "Chế độ
   Cập nhật hoạt động thế nào".
3. **Không có trong GPUI, nên không thêm**: tab "Đã tag" riêng (tương đương tab **EN** — bản gốc
   đã gắn ID; tắt "Hậu tố ngôn ngữ" để EN không có hậu tố), thanh chia giữa kéo được (hai khung
   cố định như thiết kế), công tắc "Hiện diff" (diff đỏ/xanh theo từng từ hiện ở chế độ Cập
   nhật, nơi việc đối chiếu có ý nghĩa; chế độ Tạo mới hiển thị hai bên gióng hàng), nút xoá
   hiện khi rê chuột trên từng tệp (giao diện GPUI đặt việc xoá ở nút ✕ trên thanh công cụ của
   tệp đang chọn và nút xoá tất cả ở đầu sidebar).
4. **Thuộc tính `data-*` do peaTag gắn** được tô nền màu nhấn (đúng cách mock tô `data-pt`) thay
   cho màu xám mờ của egui. Văn bản đã dịch tô xanh lá; đoạn chưa dịch tô hổ phách kèm chú thích
   `<!-- chưa dịch -->`; đoạn chủ động bỏ qua (số điện thoại, email…) **không** bị coi là chưa
   dịch, khớp đúng con số "Chưa dịch" ở thanh thống kê.
5. **Ngôn ngữ xem trước mặc định là EN** (tương đương "Đã tag" của bản cũ) thay vì VI.

## 6. Phát hiện khi đọc mã cũ

- `local_dict.json` mẫu dùng khoá `"zh"` nhưng mã tra từ điển dùng `"zh-CN"` → mục tiếng Trung
  trong mẫu không bao giờ khớp. Giữ nguyên hành vi; chỉ cần đổi khoá trong tệp (hoặc cho `LocalDict::get`
  thử thêm khoá `zh`).
- `strip_existing_filename_suffix` cắt chuỗi theo byte nên **panic** với tên tệp có dấu (ví dụ
  `giới_thiệu.html`). Đã sửa bằng `str::get`; có test.
- Tệp CRLF khiến mọi dòng bị coi là khác nhau khi so với bản serialize của html5ever (luôn `\n`).
  Mọi nội dung hiển thị/so sánh giờ được chuẩn hoá xuống dòng và bỏ BOM trước.
- Hạn chế kế thừa từ bản cũ (chưa đổi): html5ever parse theo chuẩn HTML nên tệp thiếu
  `<html>/<head>/<body>` sẽ được bổ sung khi serialize. Tagger chỉ thêm thuộc tính, không đụng
  tới cấu trúc thẻ nào do tệp gốc có.
- Gắn thẻ và dịch vẫn chạy đồng bộ trên luồng giao diện như bản cũ (nay có bộ nhớ đệm nên bật/tắt
  tuỳ chọn không phải làm lại việc đã xong). Nạp rất nhiều tệp lớn một lúc có thể khựng vài giây.
