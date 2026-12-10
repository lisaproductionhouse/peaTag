//! Ngôn ngữ xử lý của peaTag — chuyển nguyên từ `state::Language` của bản egui.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    En,
    Vi,
    Zh,
    Ja,
}

impl Language {
    pub const ALL: [Language; 4] = [Language::En, Language::Vi, Language::Zh, Language::Ja];

    pub fn label(self) -> &'static str {
        match self {
            Language::En => "EN",
            Language::Vi => "VI",
            Language::Zh => "ZH",
            Language::Ja => "JA",
        }
    }

    /// Hậu tố chèn vào data-builder-id khi bật "Hậu tố ngôn ngữ" — vd "main_paragraph_1" ->
    /// "main_paragraph_1_en".
    pub fn id_suffix(self) -> &'static str {
        match self {
            Language::En => "_en",
            Language::Vi => "_vi",
            Language::Zh => "_zh",
            Language::Ja => "_ja",
        }
    }
}
