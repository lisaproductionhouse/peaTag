//! Nạp tệp và khớp tệp mới với bản đã xuất.
//!
//! Chuyển từ `state.rs` (`match_key`, vai trò tệp, pipeline gắn thẻ) và `ui/drop_zone.rs` (quét
//! thư mục tìm `.html` / `.htm`) của bản egui, bỏ phần phụ thuộc egui. Mọi hàm ở đây chạy được ở
//! luồng nền và không đụng tới giao diện.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use super::naming::LANG_SUFFIXES;
use super::tagger;
use super::units::{self, Analyzed};

/// Hậu tố của bản tiếng Anh — bản gốc, dùng để kế thừa ID (so khớp dựa vào nội dung gốc).
const SOURCE_SUFFIX: &str = "_en";

// ---------------------------------------------------------------------------------------------
// Quét và đọc tệp
// ---------------------------------------------------------------------------------------------

pub fn is_html(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Một tệp HTML tìm thấy khi quét các đường dẫn được thả / chọn.
#[derive(Debug, Clone)]
pub struct SourceRef {
    pub path: PathBuf,
    /// Gốc để tính thư mục tương đối: thư mục được thả, hoặc thư mục cha nếu thả riêng tệp.
    pub root: PathBuf,
    /// Tệp đến từ việc quét một thư mục (khác với tệp được thả / chọn trực tiếp).
    pub from_folder: bool,
}

#[derive(Debug, Default)]
pub struct ScanReport {
    pub sources: Vec<SourceRef>,
    /// Số đường dẫn bị bỏ qua vì không phải `.html` / `.htm`.
    pub skipped: usize,
}

/// Thư mục thì quét đệ quy lấy mọi `.html` / `.htm`; tệp thả riêng thì chỉ nhận `.html` / `.htm`.
pub fn scan(paths: &[PathBuf]) -> ScanReport {
    let mut report = ScanReport::default();

    for path in paths {
        if path.is_dir() {
            let html_files = WalkDir::new(path)
                .sort_by_file_name()
                .into_iter()
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_file() && is_html(entry.path()));
            for entry in html_files {
                report.sources.push(SourceRef {
                    path: entry.into_path(),
                    root: path.clone(),
                    from_folder: true,
                });
            }
        } else if is_html(path) {
            let root = path.parent().map(Path::to_path_buf).unwrap_or_default();
            report.sources.push(SourceRef { path: path.clone(), root, from_folder: false });
        } else {
            report.skipped += 1;
        }
    }

    // Cùng một tệp có thể xuất hiện hai lần (thả cả thư mục lẫn tệp trong thư mục đó): giữ lần đầu.
    let mut seen: HashSet<PathBuf> = HashSet::new();
    report.sources.retain(|source| seen.insert(source.path.clone()));
    report
}

/// Một tệp đã đọc từ đĩa.
#[derive(Debug, Clone)]
pub struct Source {
    pub path: PathBuf,
    pub root: PathBuf,
    pub from_folder: bool,
    pub size_bytes: u64,
    /// Nội dung, hoặc thông báo lỗi nếu không đọc được (lỗi phân tích HTML hầu như không xảy ra:
    /// html5ever luôn cố phục hồi từ HTML lỗi, nên lỗi thật chỉ phát sinh từ I/O).
    pub content: Result<String, String>,
}

pub fn read_source(source_ref: SourceRef) -> Source {
    let size_bytes = fs::metadata(&source_ref.path).map(|meta| meta.len()).unwrap_or(0);
    let content =
        fs::read_to_string(&source_ref.path).map_err(|e| format!("Không đọc được file: {e}"));
    Source {
        path: source_ref.path,
        root: source_ref.root,
        from_folder: source_ref.from_folder,
        size_bytes,
        content,
    }
}

// ---------------------------------------------------------------------------------------------
// Khớp tệp mới <-> bản đã xuất
// ---------------------------------------------------------------------------------------------

/// Các phần của một tên tệp đã xuất: `index_en_v3.html` -> (`index`, `_en`, 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameParts {
    pub base: String,
    pub lang_suffix: Option<&'static str>,
    pub version: u32,
}

/// Tách tên tệp: bóc hậu tố phiên bản `_vN` (do bước xuất chèn khi tránh ghi đè) rồi hậu tố ngôn
/// ngữ `_en/_vi/_zh/_ja` (chèn lúc xuất), kết quả viết thường. Mỗi loại hậu tố chỉ xuất hiện tối
/// đa một lần trong một tên tệp thật nên không cần lặp nhiều lớp.
pub fn name_parts(path: &Path) -> NameParts {
    let mut key = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();

    let mut version: u32 = 1;
    if let Some(idx) = key.rfind("_v") {
        let digits = &key[idx + 2..];
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            version = digits.parse().unwrap_or(1);
            key.truncate(idx);
        }
    }

    let mut lang_suffix = None;
    for suffix in LANG_SUFFIXES {
        if let Some(base) = key.strip_suffix(suffix) {
            key = base.to_string();
            lang_suffix = Some(suffix);
            break;
        }
    }

    NameParts { base: key, lang_suffix, version }
}

/// Khoá khớp tệp mới với tệp cũ: tên gốc của template, đã bóc `_vN` và `_en/_vi/_zh/_ja`.
/// Bản đã xuất luôn là một tệp có hậu tố (vd `index_en.html`), không bao giờ trùng nguyên văn tên
/// với tệp mới (`index.html`), nên phải bóc hậu tố mới khớp được.
pub fn match_key(path: &Path) -> String {
    name_parts(path).base
}

/// Tệp đã qua peaTag (mang `data-builder-id`) -> là bản đã xuất, không phải tệp thô cần gắn thẻ.
pub fn looks_exported(html: &str) -> bool {
    html.contains("data-builder-id")
}

/// Một bản đã xuất dùng làm tham chiếu để kế thừa ID.
#[derive(Debug, Clone)]
pub struct OldFile {
    pub path: PathBuf,
    pub content: String,
}

/// Chọn bản đã xuất tốt nhất trong `pool` cho khoá `key`: ưu tiên bản tiếng Anh (kế thừa ID so
/// khớp theo nội dung gốc), rồi phiên bản cao nhất; hoà thì lấy tệp xếp sau (như bản cũ: tệp xử lý
/// sau ghi đè tệp trước).
pub fn pick_old<'a>(key: &str, pool: &'a [OldFile]) -> Option<&'a OldFile> {
    pool.iter()
        .filter(|old| match_key(&old.path) == key)
        .max_by_key(|old| {
            let parts = name_parts(&old.path);
            (parts.lang_suffix == Some(SOURCE_SUFFIX), parts.version)
        })
}

/// Tìm bản đã xuất tiếng Anh (`<tên>_en.html`, `<tên>_en_v2.html`...) nằm cạnh tệp mới trên đĩa;
/// nhiều phiên bản thì lấy bản mới nhất. Chỉ nhận bản `_en`: so khớp ID dựa vào nội dung gốc, bản
/// dịch sang ngôn ngữ khác sẽ làm lệch toàn bộ ID.
pub fn find_old_on_disk(new_path: &Path) -> Option<OldFile> {
    let dir = new_path.parent()?;
    let key = match_key(new_path);

    let best = fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_html(path) && path.as_path() != new_path)
        .filter(|path| {
            let parts = name_parts(path);
            parts.lang_suffix == Some(SOURCE_SUFFIX) && parts.base == key
        })
        .max_by_key(|path| name_parts(path).version)?;

    let content = fs::read_to_string(&best).ok()?;
    Some(OldFile { path: best, content })
}

/// Bản đã xuất cho một tệp mới ở chế độ Cập nhật: ưu tiên tệp cũ người dùng đã thả, nếu không có
/// thì tìm cạnh tệp mới trên đĩa.
pub fn resolve_old(new_path: &Path, pool: &[OldFile]) -> Option<OldFile> {
    let key = match_key(new_path);
    pick_old(&key, pool).cloned().or_else(|| find_old_on_disk(new_path))
}

// ---------------------------------------------------------------------------------------------
// Pipeline gắn thẻ
// ---------------------------------------------------------------------------------------------

/// Kết quả gắn thẻ một tệp mới (chưa dịch).
#[derive(Debug, Clone)]
pub struct Processed {
    /// HTML tiếng Anh đã gắn `data-builder-id` / `data-editable`.
    pub tagged_html: String,
    /// Các đoạn dịch, kèm thay đổi so với bản đã xuất (nếu có).
    pub units: Vec<Analyzed>,
    /// Bản đã xuất được dùng để kế thừa ID.
    pub old_path: Option<PathBuf>,
}

/// Gắn thẻ `content`, kế thừa ID từ `old` (nếu có) rồi trích và phân loại các đoạn dịch.
pub fn process(content: &str, old: Option<&OldFile>) -> Processed {
    let old_html = old.map(|file| file.content.as_str());
    let tagged_html = tagger::tag_html(content, old_html);
    let new_units = units::collect_units(&tagged_html);
    let analyzed = match old_html {
        Some(html) => units::classify(new_units, units::collect_units(html)),
        None => units::mark_all_same(new_units),
    };
    Processed { tagged_html, units: analyzed, old_path: old.map(|file| file.path.clone()) }
}

/// Một tệp mới đã đọc, kèm kết quả gắn thẻ (`None` nếu không đọc được tệp).
#[derive(Debug, Clone)]
pub struct Loaded {
    pub source: Source,
    pub processed: Option<Processed>,
}

#[derive(Debug, Default)]
pub struct LoadResult {
    /// Tệp mới, theo thứ tự quét.
    pub loaded: Vec<Loaded>,
    /// Bản đã xuất nhận ra trong lượt nạp này (chỉ ở chế độ Cập nhật) — dùng làm tham chiếu, không
    /// hiện trong danh sách tệp.
    pub old_files: Vec<OldFile>,
    /// Số đường dẫn bị bỏ qua vì không phải HTML.
    pub skipped: usize,
    /// Chế độ Cập nhật: số tệp mới không tìm thấy bản đã xuất (được gắn thẻ như tệp mới).
    pub without_old: usize,
}

/// Quét, đọc và gắn thẻ các đường dẫn được thả / chọn.
///
/// Chế độ Tạo mới: mọi tệp là tệp mới, ID sinh từ đầu. Chế độ Cập nhật: tệp đã mang
/// `data-builder-id` là bản đã xuất (dùng làm tham chiếu); mỗi tệp mới kế thừa ID từ bản đã xuất
/// khớp tên — trong các tệp cũ vừa nhận / đã có (`existing_old`) hoặc nằm cạnh tệp mới trên đĩa.
pub fn load(paths: &[PathBuf], update: bool, existing_old: &[OldFile]) -> LoadResult {
    let report = scan(paths);
    let skipped = report.skipped;
    let sources: Vec<Source> = report.sources.into_iter().map(read_source).collect();

    let mut news: Vec<Source> = Vec::new();
    let mut new_olds: Vec<OldFile> = Vec::new();
    for source in sources {
        let is_old = update && matches!(&source.content, Ok(text) if looks_exported(text));
        if is_old {
            if let Ok(text) = source.content {
                new_olds.push(OldFile { path: source.path, content: text });
            }
        } else {
            news.push(source);
        }
    }

    // Tệp cũ vừa nhận thay thế tệp cũ cùng đường dẫn đã có.
    let mut pool: Vec<OldFile> = existing_old.to_vec();
    for old in &new_olds {
        pool.retain(|existing| existing.path != old.path);
        pool.push(old.clone());
    }

    let mut loaded = Vec::with_capacity(news.len());
    let mut without_old = 0;
    for source in news {
        let processed = match &source.content {
            Ok(text) => {
                let old = if update { resolve_old(&source.path, &pool) } else { None };
                if update && old.is_none() {
                    without_old += 1;
                }
                Some(process(text, old.as_ref()))
            }
            Err(_) => None,
        };
        loaded.push(Loaded { source, processed });
    }

    LoadResult { loaded, old_files: new_olds, skipped, without_old }
}

#[derive(Debug, Default)]
pub struct Reprocessed {
    pub files: Vec<(PathBuf, Processed)>,
    pub without_old: usize,
}

/// Gắn thẻ lại các tệp đã nạp (đổi chế độ Tạo mới <-> Cập nhật, hoặc vừa có thêm bản đã xuất).
/// `items` là (đường dẫn, nội dung gốc) của từng tệp.
pub fn reprocess_all(items: Vec<(PathBuf, String)>, update: bool, pool: &[OldFile]) -> Reprocessed {
    let mut result = Reprocessed::default();
    for (path, content) in items {
        let old = if update { resolve_old(&path, pool) } else { None };
        if update && old.is_none() {
            result.without_old += 1;
        }
        let processed = process(&content, old.as_ref());
        result.files.push((path, processed));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::units::UnitChange;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("peatag_test_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("tạo được thư mục tạm");
        dir
    }

    fn write(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("tạo được thư mục con");
        }
        fs::write(&path, content).expect("ghi được tệp tạm");
        path
    }

    // --- tên tệp -------------------------------------------------------------------------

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
    fn name_parts_reads_language_and_version() {
        let parts = name_parts(Path::new("About_EN_v3.html"));
        assert_eq!(parts.base, "about");
        assert_eq!(parts.lang_suffix, Some("_en"));
        assert_eq!(parts.version, 3);

        let plain = name_parts(Path::new("about.html"));
        assert_eq!(plain.lang_suffix, None);
        assert_eq!(plain.version, 1);
    }

    #[test]
    fn pick_old_prefers_english_then_highest_version() {
        let old = |name: &str| OldFile { path: PathBuf::from(name), content: String::new() };
        let pool = vec![
            old("index_vi_v9.html"),
            old("index_en.html"),
            old("index_en_v2.html"),
            old("other_en.html"),
        ];
        let picked = pick_old("index", &pool).expect("có bản đã xuất");
        assert_eq!(picked.path, PathBuf::from("index_en_v2.html"));
        assert!(pick_old("missing", &pool).is_none());
    }

    // --- quét và tìm bản đã xuất ------------------------------------------------------------

    #[test]
    fn scan_walks_folders_and_filters_single_files_by_extension() {
        let dir = temp_dir("scan");
        write(&dir, "a.html", "<p>a</p>");
        write(&dir, "b.txt", "x");
        write(&dir, "sub/c.HTM", "<p>c</p>");
        write(&dir, "sub/d.css", "x");

        let folder = scan(&[dir.clone()]);
        let names: Vec<String> = folder
            .sources
            .iter()
            .map(|s| s.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.html".to_string(), "c.HTM".to_string()]);
        assert!(folder.sources.iter().all(|s| s.from_folder && s.root == dir));
        assert_eq!(folder.skipped, 0);

        let single = scan(&[dir.join("a.html"), dir.join("b.txt")]);
        assert_eq!(single.sources.len(), 1);
        assert!(!single.sources[0].from_folder);
        assert_eq!(single.sources[0].root, dir);
        assert_eq!(single.skipped, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_keeps_a_file_only_once_when_dropped_with_its_folder() {
        let dir = temp_dir("dedupe");
        write(&dir, "a.html", "<p>a</p>");
        let report = scan(&[dir.join("a.html"), dir.clone()]);
        assert_eq!(report.sources.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_old_on_disk_takes_latest_english_export_next_to_the_new_file() {
        let dir = temp_dir("disk");
        let new = write(&dir, "index.html", "<p>new</p>");
        write(&dir, "index_en.html", "<p>v1</p>");
        write(&dir, "index_en_v2.html", "<p>v2</p>");
        write(&dir, "index_vi.html", "<p>vi</p>");
        write(&dir, "other_en.html", "<p>other</p>");

        let found = find_old_on_disk(&new).expect("tìm thấy bản đã xuất");
        assert_eq!(found.path.file_name().unwrap().to_string_lossy(), "index_en_v2.html");
        assert_eq!(found.content, "<p>v2</p>");

        let lonely = write(&dir, "lonely.html", "<p>x</p>");
        assert!(find_old_on_disk(&lonely).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    // --- pipeline -------------------------------------------------------------------------

    const OLD_EXPORT: &str = r#"<html><body>
        <p data-builder-id="page_text_1_en" data-editable="text">Alpha paragraph text.</p>
        <p data-builder-id="page_text_2_en" data-editable="text">Beta paragraph text.</p>
        <p data-builder-id="page_text_3_en" data-editable="text">Gamma paragraph text.</p>
        </body></html>"#;

    #[test]
    fn process_without_old_gives_fresh_ids_and_no_changes() {
        let processed = process(
            "<html><body><p>Alpha paragraph text.</p><p>Beta paragraph text.</p></body></html>",
            None,
        );
        assert!(processed.tagged_html.contains("data-builder-id=\"page_text_1\""));
        assert!(processed.tagged_html.contains("data-builder-id=\"page_text_2\""));
        assert_eq!(processed.units.len(), 2);
        assert!(processed.units.iter().all(|a| a.change == UnitChange::Same));
        assert!(processed.old_path.is_none());
    }

    #[test]
    fn process_in_update_mode_inherits_ids_and_classifies_units() {
        let old = OldFile { path: PathBuf::from("index_en.html"), content: OLD_EXPORT.to_string() };
        // Bỏ đoạn Beta, giữ Alpha và Gamma, thêm đoạn Delta mới.
        let new = r#"<html><body>
            <p>Alpha paragraph text.</p>
            <p>Gamma paragraph text.</p>
            <p>Delta paragraph text.</p>
            </body></html>"#;

        let processed = process(new, Some(&old));

        assert!(processed.tagged_html.contains("data-builder-id=\"page_text_1\""));
        assert!(processed.tagged_html.contains("data-builder-id=\"page_text_3\""));
        // ID đã bỏ không bao giờ được dùng lại: đoạn mới nhận số tiếp theo.
        assert!(processed.tagged_html.contains("data-builder-id=\"page_text_4\""));
        assert!(!processed.tagged_html.contains("data-builder-id=\"page_text_2\""));

        let summary: Vec<(String, UnitChange)> = processed
            .units
            .iter()
            .map(|a| (a.unit.id.clone(), a.change.clone()))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("page_text_1".to_string(), UnitChange::Same),
                ("page_text_2".to_string(), UnitChange::Removed),
                ("page_text_3".to_string(), UnitChange::Same),
                ("page_text_4".to_string(), UnitChange::Added),
            ]
        );
        assert_eq!(processed.old_path, Some(PathBuf::from("index_en.html")));
    }

    #[test]
    fn load_in_update_mode_treats_exported_files_as_references_not_list_items() {
        let dir = temp_dir("load_update");
        write(&dir, "page.html", "<html><body><p>Alpha paragraph text.</p></body></html>");
        write(&dir, "page_en.html", OLD_EXPORT);

        let result = load(&[dir.clone()], true, &[]);

        assert_eq!(result.loaded.len(), 1);
        assert_eq!(
            result.loaded[0].source.path.file_name().unwrap().to_string_lossy(),
            "page.html"
        );
        assert_eq!(result.old_files.len(), 1);
        assert_eq!(result.without_old, 0);
        let processed = result.loaded[0].processed.as_ref().expect("đã gắn thẻ");
        assert!(processed.old_path.is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_in_create_mode_lists_every_file_and_ignores_old_exports() {
        let dir = temp_dir("load_create");
        write(&dir, "page.html", "<html><body><p>Alpha paragraph text.</p></body></html>");
        write(&dir, "page_en.html", OLD_EXPORT);

        let result = load(&[dir.clone()], false, &[]);

        assert_eq!(result.loaded.len(), 2);
        assert!(result.old_files.is_empty());
        assert!(result.loaded.iter().all(|l| l.processed.as_ref().is_some_and(|p| p.old_path.is_none())));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_in_update_mode_finds_the_export_on_disk_and_counts_files_without_one() {
        let dir = temp_dir("load_disk");
        let with_export = write(&dir, "page.html", "<html><body><p>Alpha paragraph text.</p></body></html>");
        write(&dir, "page_en.html", OLD_EXPORT);
        let without_export = write(&dir, "solo.html", "<html><body><p>Alone paragraph text.</p></body></html>");

        // Chỉ thả hai tệp mới (không thả bản đã xuất): bản đã xuất của `page` được tìm cạnh nó.
        let result = load(&[with_export, without_export], true, &[]);

        assert_eq!(result.loaded.len(), 2);
        assert!(result.old_files.is_empty());
        assert_eq!(result.without_old, 1);
        assert!(result.loaded[0].processed.as_ref().unwrap().old_path.is_some());
        assert!(result.loaded[1].processed.as_ref().unwrap().old_path.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_reports_unreadable_files_without_processing_them() {
        let dir = temp_dir("load_error");
        let path = dir.join("broken.html");
        // Byte không phải UTF-8 hợp lệ -> read_to_string báo lỗi.
        fs::write(&path, vec![0xffu8, 0xfe, 0xfd]).expect("ghi được tệp tạm");

        let result = load(&[path], false, &[]);

        assert_eq!(result.loaded.len(), 1);
        assert!(result.loaded[0].source.content.is_err());
        assert!(result.loaded[0].processed.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reprocess_all_switches_between_create_and_update() {
        let dir = temp_dir("reprocess");
        let path = write(&dir, "page.html", "<p>x</p>");
        write(&dir, "page_en.html", OLD_EXPORT);
        let content = "<html><body><p>Alpha paragraph text.</p></body></html>".to_string();

        let update = reprocess_all(vec![(path.clone(), content.clone())], true, &[]);
        assert_eq!(update.without_old, 0);
        assert!(update.files[0].1.old_path.is_some());

        let create = reprocess_all(vec![(path, content)], false, &[]);
        assert_eq!(create.without_old, 0);
        assert!(create.files[0].1.old_path.is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
