//! Thao tác với tệp và quy tắc đặt tên: quét thư mục, đọc tệp, khớp tên bất kể hậu tố
//! ngôn ngữ / phiên bản (`index.html` khớp `index_en.html`, `index_vi_v2.html`...) và tìm các
//! bản đã xuất nằm cạnh tệp gốc.
//!
//! `match_key` và `strip_existing_filename_suffix` chuyển từ `state.rs` / `export.rs` của bản
//! egui; việc quét thư mục dùng `std::fs` thay cho thư viện `walkdir`.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use crate::lang::Lang;

use super::doc::OldFile;

/// Tệp có đuôi `.html` / `.htm` (không phân biệt hoa thường).
pub fn is_html(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Quét đệ quy một thư mục, lấy mọi tệp `.html` / `.htm`, sắp xếp theo đường dẫn để thứ tự
/// nạp ổn định.
pub fn collect_html_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    scan_dir(root, 0, &mut found);
    found.sort();
    found
}

fn scan_dir(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    // Giới hạn độ sâu để không bị kẹt trong cây thư mục lồng quá sâu.
    const MAX_DEPTH: usize = 32;
    if depth > MAX_DEPTH {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            scan_dir(&path, depth + 1, found);
        } else if is_html(&path) {
            found.push(path);
        }
    }
}

/// Nhãn thư mục chứa `file` để hiển thị ở sidebar. Tệp nằm trong thư mục được kéo thả (`root`)
/// có nhãn bắt đầu từ tên thư mục đó (ví dụ `my-site/pages`); tệp lẻ có nhãn là tên thư mục cha.
pub fn dir_label(file: &Path, root: Option<&Path>) -> String {
    let parent = file.parent();
    if let (Some(root), Some(parent)) = (root, parent) {
        if let Some(base) = root.parent() {
            if let Ok(relative) = parent.strip_prefix(base) {
                let label = join_components(relative);
                if !label.is_empty() {
                    return label;
                }
            }
        }
    }
    parent
        .and_then(|dir| dir.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn join_components(path: &Path) -> String {
    path.components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Tách tên tệp (không đuôi) thành (tên gốc chữ thường, ngôn ngữ nếu có hậu tố, số phiên bản).
/// Bóc hậu tố phiên bản `_vN` (`export::unique_path` chèn khi tránh ghi đè) rồi hậu tố ngôn ngữ
/// (`Lang::id_suffix` chèn lúc xuất). Mỗi loại hậu tố chỉ xuất hiện tối đa 1 lần trong 1 tên
/// tệp thật. Phiên bản là 1 nếu không có `_vN`.
pub fn split_stem(stem: &str) -> (String, Option<Lang>, u32) {
    let mut base = stem.to_lowercase();
    let mut version = 1u32;

    if let Some(idx) = base.rfind("_v") {
        let digits = &base[idx + 2..];
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            version = digits.parse::<u32>().unwrap_or(1);
            base.truncate(idx);
        }
    }

    let mut lang = None;
    for candidate in Lang::ALL {
        if let Some(rest) = base.strip_suffix(candidate.id_suffix()) {
            lang = Some(candidate);
            base = rest.to_string();
            break;
        }
    }

    (base, lang, version)
}

/// Khoá để so khớp tệp mới <-> bản đã xuất theo TÊN GỐC của template — bản đã xuất thực tế
/// luôn là 1 tệp ĐÃ EXPORT (vd `index_en.html`), không bao giờ trùng tên nguyên văn với tệp
/// mới (`index.html`).
pub fn match_key(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    split_stem(&stem).0
}

/// Bóc hậu tố phiên bản `_vN` rồi hậu tố ngôn ngữ `_en/_vi/_zh/_ja` — nếu CÓ — khỏi 1 tên tệp
/// GỐC, để tính đúng TÊN GỐC THẬT SỰ trước khi nối hậu tố ngôn ngữ MỚI vào lúc xuất tệp.
///
/// LẶP tới khi hết hậu tố (không chỉ 1 lớp) để tự phục hồi cả tệp đã lỡ bị nhân đôi hậu tố
/// (vd `index_en_en` -> `index`). GIỮ NGUYÊN chữ hoa/thường của phần còn lại — kết quả dùng
/// làm TÊN TỆP THẬT nên không được tự ý đổi.
///
/// Khác bản egui: so khớp hậu tố bằng `str::get` thay vì cắt theo chỉ số byte, vì cắt thẳng
/// sẽ panic với tên tệp có dấu (vd `giới_thiệu`: vị trí cắt rơi vào giữa 1 ký tự nhiều byte).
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

        for lang in Lang::ALL {
            let suffix = lang.id_suffix();
            if result.len() > suffix.len()
                && result
                    .get(result.len() - suffix.len()..)
                    .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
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

/// Bỏ BOM đầu tệp và thống nhất xuống dòng về `\n`. Dùng cho mọi nội dung hiển thị / so sánh:
/// html5ever luôn serialize bằng `\n`, nên nếu tệp gốc là CRLF thì từng dòng sẽ lệch nhau.
pub fn normalize_source(raw: &str) -> String {
    let text = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.to_string()
    }
}

pub fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("Không đọc được tệp: {error}"))
}

fn load_old(path: &Path, key: String, lang: Lang, version: u32, auto: bool) -> Option<OldFile> {
    let raw = std::fs::read_to_string(path).ok()?;
    // Chỉ coi là bản đã xuất nếu thật sự có thẻ do peaTag gắn.
    if !raw.contains("data-builder-id") {
        return None;
    }
    Some(OldFile {
        path: path.to_path_buf(),
        key,
        lang,
        version,
        content: normalize_source(&raw),
        auto,
    })
}

/// Tìm các bản đã xuất của `source` nằm CẠNH nó: tệp cùng thư mục có cùng tên gốc, mang hậu
/// tố ngôn ngữ và đã có `data-builder-id`. Mỗi ngôn ngữ lấy bản có phiên bản cao nhất
/// (`index_en.html` < `index_en_v2.html` < `index_en_v3.html`).
pub fn discover_exports(source: &Path) -> Vec<OldFile> {
    let Some(dir) = source.parent() else {
        return Vec::new();
    };
    let key = match_key(source);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut best: HashMap<Lang, (u32, PathBuf)> = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.as_path() == source || !is_html(&path) {
            continue;
        }
        let Some(stem) = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            continue;
        };
        let (base, lang, version) = split_stem(&stem);
        let Some(lang) = lang else {
            continue;
        };
        if base != key {
            continue;
        }
        let better = best
            .get(&lang)
            .map_or(true, |(current, _)| version > *current);
        if better {
            best.insert(lang, (version, path));
        }
    }

    let mut found: Vec<OldFile> = best
        .into_iter()
        .filter_map(|(lang, (version, path))| load_old(&path, key.clone(), lang, version, true))
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Nếu `path` trông như 1 bản đã xuất (tên có hậu tố ngôn ngữ VÀ nội dung đã có
/// `data-builder-id`) thì đọc thành `OldFile`. Dùng ở chế độ Cập nhật: bản egui cũ có ô "File
/// Cũ" riêng; giao diện GPUI chỉ có 1 vùng thả nên peaTag tự nhận ra bản đã xuất theo tên + nội
/// dung thay vì bắt người dùng chọn vùng thả.
pub fn read_export(path: &Path) -> Option<OldFile> {
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let (key, lang, version) = split_stem(&stem);
    let lang = lang?;
    load_old(path, key, lang, version, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("peatag_test_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tạo được thư mục tạm");
        dir
    }

    #[test]
    fn match_key_strips_version_then_language_suffix() {
        assert_eq!(match_key(Path::new("index.html")), "index");
        assert_eq!(match_key(Path::new("index_en.html")), "index");
        assert_eq!(match_key(Path::new("index_en_v2.html")), "index");
        assert_eq!(match_key(Path::new("index_en_v10.html")), "index");
    }

    #[test]
    fn match_key_does_not_mistake_a_real_name_for_a_version_suffix() {
        // "_v" theo sau không phải toàn chữ số -> không bị coi là _vN.
        assert_eq!(match_key(Path::new("hero_video.html")), "hero_video");
    }

    #[test]
    fn split_stem_reads_language_and_version() {
        assert_eq!(split_stem("index"), ("index".to_string(), None, 1));
        assert_eq!(split_stem("Index_VI"), ("index".to_string(), Some(Lang::Vi), 1));
        assert_eq!(split_stem("about_zh_v3"), ("about".to_string(), Some(Lang::Zh), 3));
    }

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
    fn strip_existing_filename_suffix_does_not_panic_on_accented_names() {
        // Phần đuôi dài 3 byte rơi vào giữa ký tự nhiều byte -> bản cũ cắt theo byte sẽ panic.
        assert_eq!(strip_existing_filename_suffix("giới_thiệu"), "giới_thiệu");
        assert_eq!(strip_existing_filename_suffix("giới_thiệu_vi"), "giới_thiệu");
        assert_eq!(strip_existing_filename_suffix("中ab"), "中ab");
    }

    #[test]
    fn normalize_source_drops_bom_and_unifies_line_endings() {
        assert_eq!(normalize_source("\u{feff}a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!(normalize_source("a\nb"), "a\nb");
    }

    #[test]
    fn dir_label_starts_from_the_dropped_folder_name() {
        let root = Path::new("/work/my-site");
        let file = Path::new("/work/my-site/pages/about.html");
        assert_eq!(dir_label(file, Some(root)), "my-site/pages");
        let top = Path::new("/work/my-site/index.html");
        assert_eq!(dir_label(top, Some(root)), "my-site");
        // Tệp lẻ: tên thư mục cha trực tiếp.
        assert_eq!(dir_label(file, None), "pages");
    }

    #[test]
    fn discover_exports_takes_highest_version_per_language_and_only_tagged_files() {
        let dir = temp_dir("discover");
        let tagged = |text: &str| format!("<p data-builder-id=\"page_text_1\" data-editable=\"text\">{text}</p>");
        std::fs::write(dir.join("index.html"), "<p>new</p>").unwrap();
        std::fs::write(dir.join("index_en.html"), tagged("v1")).unwrap();
        std::fs::write(dir.join("index_en_v2.html"), tagged("v2")).unwrap();
        // Có hậu tố ngôn ngữ nhưng chưa có thẻ nào -> không phải bản đã xuất.
        std::fs::write(dir.join("index_vi.html"), "<p>chưa gắn thẻ</p>").unwrap();
        // Tên gốc khác -> không khớp.
        std::fs::write(dir.join("about_en.html"), tagged("about")).unwrap();

        let found = discover_exports(&dir.join("index.html"));
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].lang, Lang::En);
        assert_eq!(found[0].version, 2);
        assert!(found[0].content.contains("v2"));
        assert!(found[0].auto);
    }

    #[test]
    fn collect_html_files_scans_nested_folders_and_ignores_other_files() {
        let dir = temp_dir("collect");
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("index.html"), "x").unwrap();
        std::fs::write(dir.join("pages").join("about.HTM"), "x").unwrap();
        std::fs::write(dir.join("style.css"), "x").unwrap();

        let found = collect_html_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|path| is_html(path)));
    }
}
