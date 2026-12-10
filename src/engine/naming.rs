//! Quy tắc đặt tên tệp xuất — chuyển nguyên từ `export.rs` của bản egui cũ.
//! Tên tệp xuất luôn là `{tên gốc}_{ngôn ngữ}.{đuôi}` nằm cạnh tệp nguồn (vd `index_vi.html`),
//! bất kể công tắc "Hậu tố ngôn ngữ" (công tắc đó chỉ quyết định có gắn hậu tố vào `data-builder-id` hay không).

use std::path::Path;

/// Các hậu tố ngôn ngữ mà peaTag tự chèn vào tên tệp / ID khi xuất.
pub const LANG_SUFFIXES: [&str; 4] = ["_en", "_vi", "_zh", "_ja"];

/// Bóc hậu tố phiên bản `_vN` (do `unique_path` thêm khi tránh ghi đè) rồi hậu tố ngôn ngữ
/// `_en/_vi/_zh/_ja` — nếu có — khỏi một tên tệp gốc, để tính đúng TÊN GỐC THẬT SỰ trước khi nối
/// hậu tố ngôn ngữ mới vào lúc xuất.
///
/// Lặp tới khi hết hậu tố (không chỉ 1 lớp) để tự phục hồi cả tên đã lỡ bị nhân đôi hậu tố
/// (vd `index_en_en` -> `index`). Giữ nguyên chữ hoa/thường phần còn lại vì kết quả dùng làm tên tệp thật.
pub fn strip_existing_filename_suffix(stem: &str) -> &str {
    let mut result = stem;
    loop {
        let before = result;

        if let Some(idx) = result.rfind("_v") {
            let digits = &result[idx + 2..];
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                result = &result[..idx];
            }
        }

        for suffix in LANG_SUFFIXES {
            if result.len() > suffix.len()
                && result[result.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
            {
                result = &result[..result.len() - suffix.len()];
                break;
            }
        }

        if result == before {
            break;
        }
    }
    result
}

/// Tên tệp xuất (chưa tránh trùng) của `source` cho ngôn ngữ `lang_tag` (`"vi"`...): `{tên gốc}_vi.html`.
/// Giữ nguyên đuôi của tệp nguồn (`.html` / `.htm`).
pub fn export_file_name(source: &Path, lang_tag: &str) -> String {
    let raw_stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("index");
    let stem = strip_existing_filename_suffix(raw_stem);
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or("html");
    format!("{stem}_{lang_tag}.{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_existing_filename_suffix_removes_language_suffix() {
        assert_eq!(strip_existing_filename_suffix("index"), "index");
        assert_eq!(strip_existing_filename_suffix("index_en"), "index");
        assert_eq!(strip_existing_filename_suffix("index_vi"), "index");
    }

    #[test]
    fn strip_existing_filename_suffix_removes_version_then_language_suffix() {
        assert_eq!(strip_existing_filename_suffix("index_en_v2"), "index");
        assert_eq!(strip_existing_filename_suffix("index_en_v10"), "index");
    }

    #[test]
    fn strip_existing_filename_suffix_recovers_from_an_already_doubled_name() {
        assert_eq!(strip_existing_filename_suffix("index_en_en"), "index");
    }

    #[test]
    fn strip_existing_filename_suffix_leaves_unrelated_names_alone() {
        assert_eq!(strip_existing_filename_suffix("garden"), "garden");
        assert_eq!(strip_existing_filename_suffix("hero_video"), "hero_video");
    }

    #[test]
    fn export_file_name_appends_language_suffix_and_keeps_extension() {
        assert_eq!(export_file_name(Path::new("site/index.html"), "vi"), "index_vi.html");
        assert_eq!(export_file_name(Path::new("About.HTM"), "ja"), "About_ja.HTM");
    }

    #[test]
    fn export_file_name_does_not_double_an_existing_language_suffix() {
        assert_eq!(export_file_name(Path::new("index_en.html"), "zh"), "index_zh.html");
    }
}
