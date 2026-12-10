//! Mô hình dữ liệu của lõi xử lý: một tệp HTML đã nạp, các bản đã xuất trước đó
//! và kết quả gắn thẻ / dịch theo từng ngôn ngữ.
//!
//! Thay cho `MockFile`/`Segment` của giai đoạn dựng giao diện. Không phụ thuộc GPUI.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::lang::Lang;

use super::export;
use super::files;
use super::translate::{TranslationStats, UnitStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    /// Đã nạp, chưa xuất.
    Pending,
    /// Đã xuất ra đĩa.
    Done,
    /// Không đọc được tệp.
    Error,
}

impl FileStatus {
    pub fn short_label(self) -> &'static str {
        match self {
            FileStatus::Pending => "Chờ",
            FileStatus::Done => "Xong",
            FileStatus::Error => "Lỗi",
        }
    }

    pub fn long_label(self) -> &'static str {
        match self {
            FileStatus::Pending => "Chờ xử lý",
            FileStatus::Done => "Đã xuất",
            FileStatus::Error => "Lỗi đọc tệp",
        }
    }
}

/// Thay đổi của một dòng khi so bản mới với bản đã xuất (chế độ Cập nhật).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    Added,
    Modified,
    Removed,
}

/// Số dòng thêm / sửa / xoá.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChangeCounts {
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
}

impl ChangeCounts {
    pub fn total(&self) -> usize {
        self.added + self.modified + self.removed
    }
}

/// Một bản đã xuất trước đó (ví dụ `index_en.html`, `index_vi_v2.html`) dùng làm mốc để kế thừa
/// ID và đối chiếu ở chế độ Cập nhật.
#[derive(Debug)]
pub struct OldFile {
    pub path: PathBuf,
    /// Tên gốc đã bóc hậu tố phiên bản và ngôn ngữ, chữ thường (xem `files::match_key`).
    pub key: String,
    pub lang: Lang,
    /// 1 nếu không có hậu tố `_vN`.
    pub version: u32,
    /// Nội dung đã chuẩn hoá xuống dòng (`files::normalize_source`).
    pub content: String,
    /// true: tự tìm thấy cạnh tệp gốc; false: người dùng kéo thả vào ở chế độ Cập nhật.
    pub auto: bool,
}

/// Kết quả gắn thẻ + dịch của một tệp cho một ngôn ngữ.
pub struct LangOutput {
    /// HTML cuối cùng — chính là nội dung được ghi ra đĩa, nên bản xem trước và tệp xuất khớp
    /// tuyệt đối.
    pub html: String,
    /// Trạng thái từng đoạn có thể dịch theo thứ tự xuất hiện trong `html`; rỗng với ngôn ngữ gốc.
    pub units: Vec<UnitStatus>,
    pub stats: TranslationStats,
    /// Số đoạn `UnitStatus::Missing`.
    pub missing: usize,
    // Điều kiện dựng ra bản này — khác đi thì phải dựng lại (xem `pipeline::retranslate`).
    pub generation: u64,
    pub id_suffix: bool,
    pub online_api: bool,
}

pub struct HtmlDoc {
    /// Định danh duy nhất trong phiên làm việc (tệp nạp lại sẽ nhận id mới).
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    /// Nhãn thư mục hiển thị ở sidebar; rỗng = "Thư mục gốc".
    pub dir: String,
    pub size_kb: f32,
    pub status: FileStatus,
    pub updated: String,
    pub error: Option<String>,
    /// Nội dung gốc đã chuẩn hoá xuống dòng; rỗng nếu tệp lỗi.
    pub source: String,
    /// Cần gắn thẻ lại (mới nạp, hoặc bản đã xuất khớp thay đổi).
    pub dirty: bool,
    /// HTML đã gắn `data-builder-id` / `data-editable`, chưa dịch.
    pub tagged: Option<String>,
    /// Lần gắn thẻ gần nhất có dùng bản đã xuất để kế thừa ID hay không (chế độ Cập nhật).
    pub tagged_in_update: bool,
    /// Các bản đã xuất trước đó khớp với tệp này, theo ngôn ngữ (bản phiên bản cao nhất).
    pub old: HashMap<Lang, Arc<OldFile>>,
    /// Tổng kết thay đổi ở chế độ Cập nhật; `None` nếu chưa có bản đã xuất nào.
    pub summary: Option<ChangeCounts>,
    pub outputs: HashMap<Lang, LangOutput>,
}

impl HtmlDoc {
    /// Đường dẫn hiển thị: `thư mục/tên`.
    pub fn rel_path(&self) -> String {
        if self.dir.is_empty() {
            self.name.clone()
        } else {
            format!("{}/{}", self.dir, self.name)
        }
    }

    /// Đường dẫn tệp sẽ được ghi nếu xuất ngay bây giờ, theo quy tắc của bản egui gốc:
    /// `{tên}_{ngôn ngữ}.html` cạnh tệp gốc (hậu tố cũ `_en`/`_vN` của tên tệp được bóc trước);
    /// nếu tên đã có trên đĩa thì tự thêm `_v2`, `_v3`... (xem `export::planned_file_name`).
    pub fn output_path(&self, lang: Lang) -> String {
        let stem = self
            .path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(files::strip_existing_filename_suffix)
            .unwrap_or("");
        let ext = self
            .path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("html");
        let file = match self.path.parent() {
            Some(dir) => export::planned_file_name(dir, stem, lang.id_suffix(), ext),
            None => format!("{stem}{}.{ext}", lang.id_suffix()),
        };
        if self.dir.is_empty() {
            file
        } else {
            format!("{}/{file}", self.dir)
        }
    }

    /// Bản đã xuất dùng để kế thừa ID: ưu tiên bản tiếng Anh (cùng ngôn ngữ nguồn nên chữ ký
    /// khớp nội dung tốt nhất), rồi tới các ngôn ngữ còn lại.
    pub fn id_source(&self) -> Option<&OldFile> {
        Lang::ALL
            .iter()
            .find_map(|lang| self.old.get(lang))
            .map(|old| old.as_ref())
    }
}
