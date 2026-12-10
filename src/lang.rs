//! Ngôn ngữ của peaTag. Nội dung gốc luôn là tiếng Anh (EN); VI, ZH, JA là ngôn ngữ đích.
//!
//! Một kiểu duy nhất cho cả giao diện (nhãn, tên) lẫn lõi xử lý (hậu tố ID, mã API dịch),
//! thay cho `mock::Lang` của giao diện và `state::Language` của bản egui cũ.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Vi,
    Zh,
    Ja,
}

impl Lang {
    /// Thứ tự hiển thị trên giao diện.
    pub const ALL: [Lang; 4] = [Lang::En, Lang::Vi, Lang::Zh, Lang::Ja];
    /// Ngôn ngữ của tệp gốc.
    pub const SOURCE: Lang = Lang::En;

    /// Nhãn ngắn hiển thị trên giao diện: EN, VI, ZH, JA.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Vi => "VI",
            Lang::Zh => "ZH",
            Lang::Ja => "JA",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Vi => "Tiếng Việt",
            Lang::Zh => "中文",
            Lang::Ja => "日本語",
        }
    }

    /// Hậu tố chèn vào `data-builder-id` (khi bật "Hậu tố ngôn ngữ") và vào tên tệp xuất:
    /// `_en`, `_vi`, `_zh`, `_ja` (ví dụ `index_vi.html`).
    pub fn id_suffix(self) -> &'static str {
        match self {
            Lang::En => "_en",
            Lang::Vi => "_vi",
            Lang::Zh => "_zh",
            Lang::Ja => "_ja",
        }
    }
}
