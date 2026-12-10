//! Lõi xử lý của peaTag — toàn bộ logic nghiệp vụ chuyển từ bản egui gốc, KHÔNG phụ thuộc giao
//! diện (không `egui`, không `gpui`):
//!
//! - `tagger`: đọc HTML, gắn `data-builder-id` / `data-editable`, kế thừa ID từ bản đã xuất.
//! - `translate`: từ điển `local_dict.json`, dịch online chạy nền, thống kê.
//! - `files`: nạp tệp/thư mục, khớp tên bất kể hậu tố, tìm bản đã xuất.
//! - `pipeline`: nối các bước trên thành quy trình có bộ nhớ đệm.
//! - `view`: gióng hàng đối chiếu, tô cú pháp, đánh dấu đoạn dịch — dữ liệu cho 2 khung.
//! - `export`: xuất file hàng loạt.
//! - `doc`: các kiểu dữ liệu dùng chung.

pub mod doc;
pub mod export;
pub mod files;
pub mod pipeline;
pub mod tagger;
pub mod translate;
pub mod view;
