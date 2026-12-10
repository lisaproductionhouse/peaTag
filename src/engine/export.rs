//! Xuất file hàng loạt — chuyển từ `export.rs` của bản egui, giữ nguyên quy tắc:
//! - Tệp xuất nằm CẠNH tệp gốc, tên `{tên gốc}_{ngôn ngữ}.html` (ví dụ `index_vi.html`).
//! - Không bao giờ ghi đè: nếu tên đã tồn tại thì thêm `_v2`, `_v3`... trước đuôi.
//! - Không xuất khi API dịch online còn đang chạy dở (sẽ ghi ra bản chưa dịch xong).
//!
//! Khác bản cũ: hàm không còn phụ thuộc `AppState` mà nhận trực tiếp danh sách tệp, vì giao
//! diện GPUI giữ trạng thái ở nơi khác.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::lang::Lang;

use super::doc::HtmlDoc;
use super::files::strip_existing_filename_suffix;

/// Kết quả một lần xuất.
pub struct SaveReport {
    pub saved_paths: Vec<PathBuf>,
    pub errors: Vec<String>,
    /// `id` các tệp đã ghi đủ mọi ngôn ngữ được chọn.
    pub completed: Vec<u64>,
}

/// Xuất `docs` sang các ngôn ngữ trong `langs`.
///
/// `translating` là `Translator::has_pending_translations()`: khi API dịch online đang bật mà
/// còn đoạn đang dịch dở thì từ chối xuất (giao diện cũng vô hiệu hoá nút, đây là lớp bảo vệ
/// thứ hai).
pub fn save_all(
    docs: &[HtmlDoc],
    langs: &[Lang],
    online_api: bool,
    translating: bool,
) -> SaveReport {
    let mut report = SaveReport {
        saved_paths: Vec::new(),
        errors: Vec::new(),
        completed: Vec::new(),
    };

    if langs.is_empty() {
        report
            .errors
            .push("Chưa chọn ngôn ngữ xuất nào.".to_string());
        return report;
    }
    if online_api && translating {
        report.errors.push(
            "API dịch online vẫn đang dịch dở — đợi dịch xong rồi hãy xuất để không ghi ra bản chưa dịch."
                .to_string(),
        );
        return report;
    }

    // Các đường dẫn đã chọn trong CHÍNH lần xuất này: nếu 2 tệp nguồn khác nhau cùng ra một tên
    // (ví dụ `a.html` và `a_en.html` đều quy về `a_*`) thì tệp sau tự nhận `_v2` thay vì đè lên
    // tệp vừa ghi.
    let mut used_paths: HashSet<PathBuf> = HashSet::new();

    for doc in docs {
        if doc.error.is_some() {
            continue;
        }
        let Some(dir) = doc.path.parent() else {
            report
                .errors
                .push(format!("{}: không xác định được thư mục chứa tệp.", doc.name));
            continue;
        };
        let Some(raw_stem) = doc.path.file_stem().and_then(|stem| stem.to_str()) else {
            report
                .errors
                .push(format!("{}: tên tệp không hợp lệ.", doc.name));
            continue;
        };
        // Bóc hậu tố cũ (`_en`, `_v2`...) trước khi nối hậu tố ngôn ngữ mới để tên không bị
        // nhân đôi dạng `index_en_vi`.
        let stem = strip_existing_filename_suffix(raw_stem);
        let ext = doc
            .path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("html");

        let mut all_saved = true;
        for lang in Lang::ALL {
            if !langs.contains(&lang) {
                continue;
            }
            let Some(output) = doc.outputs.get(&lang) else {
                report.errors.push(format!(
                    "{}: chưa có bản {} sẵn sàng để xuất.",
                    doc.name,
                    lang.code()
                ));
                all_saved = false;
                continue;
            };
            let out_path = unique_path(dir, stem, lang.id_suffix(), ext, &mut used_paths);
            match std::fs::write(&out_path, &output.html) {
                Ok(()) => report.saved_paths.push(out_path),
                Err(error) => {
                    report
                        .errors
                        .push(format!("{}: {error}", out_path.display()));
                    all_saved = false;
                }
            }
        }
        if all_saved {
            report.completed.push(doc.id);
        }
    }

    report
}

/// Tên tệp ứng với phiên bản `version`: `{stem}{suffix}.{ext}` cho bản đầu, `_v2`, `_v3`... cho
/// các bản sau.
fn candidate_name(stem: &str, suffix: &str, ext: &str, version: u32) -> String {
    if version <= 1 {
        format!("{stem}{suffix}.{ext}")
    } else {
        format!("{stem}{suffix}_v{version}.{ext}")
    }
}

/// Tên tệp (không kèm thư mục) sẽ được ghi nếu xuất ngay bây giờ — tên đầu tiên chưa tồn tại
/// trong `dir`. Giao diện dùng để hiện đúng "ghi vào ..." ở dòng phụ của khung; `unique_path`
/// dùng cùng quy tắc nên hai nơi không bao giờ lệch nhau.
pub fn planned_file_name(dir: &Path, stem: &str, suffix: &str, ext: &str) -> String {
    let mut version = 1u32;
    loop {
        let name = candidate_name(stem, suffix, ext, version);
        if !dir.join(&name).exists() {
            return name;
        }
        version += 1;
    }
}

/// Tìm 1 đường dẫn CHƯA tồn tại (cả trên đĩa lẫn trong `used`): thử `{stem}{suffix}.{ext}`
/// trước, trùng thì `{stem}{suffix}_v2.{ext}`, `_v3`... Ghi nhận đường dẫn tìm được vào
/// `used` ngay để lần gọi sau trong cùng đợt xuất không chọn trùng.
fn unique_path(
    dir: &Path,
    stem: &str,
    suffix: &str,
    ext: &str,
    used: &mut HashSet<PathBuf>,
) -> PathBuf {
    let mut version = 1u32;
    loop {
        let candidate = dir.join(candidate_name(stem, suffix, ext, version));
        if !candidate.exists() && !used.contains(&candidate) {
            used.insert(candidate.clone());
            return candidate;
        }
        version += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("peatag_export_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tạo được thư mục tạm");
        dir
    }

    #[test]
    fn unique_path_uses_the_plain_name_when_free() {
        let dir = temp_dir("free");
        let mut used = HashSet::new();
        let path = unique_path(&dir, "index", "_vi", "html", &mut used);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), "index_vi.html");
    }

    #[test]
    fn unique_path_adds_a_version_when_the_file_already_exists() {
        let dir = temp_dir("exists");
        std::fs::write(dir.join("index_vi.html"), "x").unwrap();
        std::fs::write(dir.join("index_vi_v2.html"), "x").unwrap();
        let mut used = HashSet::new();
        let path = unique_path(&dir, "index", "_vi", "html", &mut used);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), "index_vi_v3.html");
    }

    #[test]
    fn unique_path_does_not_hand_out_the_same_name_twice_in_one_run() {
        let dir = temp_dir("twice");
        let mut used = HashSet::new();
        let first = unique_path(&dir, "index", "_en", "html", &mut used);
        let second = unique_path(&dir, "index", "_en", "html", &mut used);
        let _ = std::fs::remove_dir_all(&dir);
        assert_ne!(first, second);
        assert_eq!(second.file_name().unwrap().to_str().unwrap(), "index_en_v2.html");
    }

    #[test]
    fn planned_file_name_matches_what_unique_path_would_pick() {
        let dir = temp_dir("planned");
        assert_eq!(planned_file_name(&dir, "index", "_vi", "html"), "index_vi.html");
        std::fs::write(dir.join("index_vi.html"), "x").unwrap();
        assert_eq!(planned_file_name(&dir, "index", "_vi", "html"), "index_vi_v2.html");
        let mut used = HashSet::new();
        let picked = unique_path(&dir, "index", "_vi", "html", &mut used);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(picked.file_name().unwrap().to_str().unwrap(), "index_vi_v2.html");
    }

    #[test]
    fn save_all_refuses_without_languages_or_while_the_api_is_still_translating() {
        let none = save_all(&[], &[], false, false);
        assert_eq!(none.errors.len(), 1);
        let busy = save_all(&[], &[Lang::Vi], true, true);
        assert_eq!(busy.errors.len(), 1);
        // API tắt thì việc "đang dịch" không chặn xuất.
        let idle = save_all(&[], &[Lang::Vi], false, true);
        assert!(idle.errors.is_empty());
    }
}
