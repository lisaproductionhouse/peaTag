//! Lõi xử lý nghiệp vụ của peaTag, chuyển từ bản egui cũ.
//! Không phụ thuộc GPUI: có thể chạy `cargo test` riêng, độc lập với giao diện.
//!
//! - `tagger`: gắn `data-builder-id` / `data-editable`, kế thừa ID từ bản đã xuất (nguyên văn bản cũ).
//! - `units`: "đơn vị dịch" của tài liệu đã gắn thẻ và phân loại thêm / sửa / xoá khi cập nhật.
//! - `project`: quét thư mục, đọc tệp, khớp tệp mới với bản đã xuất, chạy pipeline gắn thẻ.
//! - `translate`: từ điển `local_dict.json`, API dịch chạy nền, thống kê dịch.
//! - `naming`: quy tắc đặt tên tệp xuất (`index_vi.html`).
//! - `lang`: ngôn ngữ xử lý (EN / VI / ZH / JA).

// Một phần `lang` (label, id_suffix) và `translate` (dịch cả tài liệu HTML) được dùng từ bước xuất tệp.
#[allow(dead_code)]
pub mod lang;
pub mod naming;
pub mod project;
// `append_id_suffix` được dùng từ bước xuất tệp; tagger giữ nguyên văn bản cũ nên không gắn cờ riêng từng hàm.
#[allow(dead_code)]
pub mod tagger;
#[allow(dead_code)]
pub mod translate;
pub mod units;
