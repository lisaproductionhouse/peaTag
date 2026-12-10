//! Xuất tệp hàng loạt — chuyển từ `export.rs` của bản egui cũ.
//!
//! Với mỗi tệp nguồn × mỗi ngôn ngữ xuất: dịch HTML đã gắn thẻ (từ điển + bản dịch online của
//! phiên), gắn hậu tố ngôn ngữ vào `data-builder-id` nếu bật, rồi ghi `{tên}_{ngôn ngữ}.html` cạnh
//! tệp nguồn; trùng tên thì thêm `_v2`, `_v3`... để không bao giờ ghi đè.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::lang::Language;
use super::naming::strip_existing_filename_suffix;
use super::tagger::append_id_suffix;
use super::translate::{Snapshot, TranslationStats};

/// Một tệp nguồn cần xuất: đường dẫn gốc và HTML tiếng Anh đã gắn thẻ.
#[derive(Debug, Clone)]
pub struct ExportJob {
    pub source: PathBuf,
    pub tagged_html: String,
}

#[derive(Debug, Clone)]
pub struct ExportSettings {
    pub langs: Vec<Language>,
    /// Bật "API dịch online": bản dịch online của phiên mới được dùng (xem `Snapshot`).
    pub use_api: bool,
    /// Bật "Hậu tố ngôn ngữ": nối `_vi`... vào mọi `data-builder-id`.
    pub id_suffix: bool,
}

#[derive(Debug, Default)]
pub struct ExportReport {
    pub saved_paths: Vec<PathBuf>,
    pub errors: Vec<String>,
    /// Tệp nguồn đã ghi đủ mọi ngôn ngữ đã chọn.
    pub completed: Vec<PathBuf>,
    /// Số đoạn chưa dịch (giữ nguyên tiếng Anh) trong các tệp đã ghi, cộng mọi ngôn ngữ đích.
    pub untranslated: usize,
}

impl ExportReport {
    /// Tối đa 2 lỗi đầu, nối bằng "; " (thêm "…" nếu còn nữa) — đủ cho một dòng thông báo.
    pub fn error_summary(&self) -> String {
        let shown: Vec<&str> = self.errors.iter().take(2).map(String::as_str).collect();
        let mut text = shown.join("; ");
        if self.errors.len() > 2 {
            text.push('…');
        }
        text
    }
}

/// HTML sẽ được ghi ra cho một ngôn ngữ: dịch rồi (nếu bật) nối hậu tố ngôn ngữ vào ID. Xem trước
/// và xuất tệp dùng chung hàm này nên tệp ra đĩa luôn khớp những gì đã xem.
pub fn render_output(
    tagged_html: &str,
    lang: Language,
    use_api: bool,
    id_suffix: bool,
    snapshot: &Snapshot,
) -> (String, TranslationStats) {
    let (mut html, stats) = snapshot.translate_html_for_lang(tagged_html, lang, use_api);
    if id_suffix {
        html = append_id_suffix(&html, lang.id_suffix());
    }
    (html, stats)
}

/// Ghi mọi tệp nguồn × ngôn ngữ đã chọn ra đĩa, tại thư mục của tệp nguồn.
///
/// Giống bản egui: tên tệp luôn là `{tên gốc}_{ngôn ngữ}.{đuôi}`; nếu tệp nguồn đã mang sẵn hậu tố
/// của một lần xuất trước (vd `index_en.html`) thì bóc hậu tố cũ trước khi nối hậu tố mới, tránh ra
/// `index_en_en.html`.
pub fn export_all(
    jobs: Vec<ExportJob>,
    settings: &ExportSettings,
    snapshot: &Snapshot,
) -> ExportReport {
    let mut report = ExportReport::default();

    if settings.langs.is_empty() {
        report.errors.push("Chưa chọn ngôn ngữ output nào".to_string());
        return report;
    }

    let mut used_paths: HashSet<PathBuf> = HashSet::new();

    for job in jobs {
        let Some(dir) = job.source.parent() else {
            report.errors.push(format!("{}: không xác định được thư mục", job.source.display()));
            continue;
        };
        let Some(raw_stem) = job.source.file_stem().and_then(|s| s.to_str()) else {
            report.errors.push(format!("{}: tên file không hợp lệ", job.source.display()));
            continue;
        };
        let stem = strip_existing_filename_suffix(raw_stem);
        let ext = job.source.extension().and_then(|e| e.to_str()).unwrap_or("html");

        let mut all_written = true;
        for lang in Language::ALL {
            if !settings.langs.contains(&lang) {
                continue;
            }

            let (html, stats) =
                render_output(&job.tagged_html, lang, settings.use_api, settings.id_suffix, snapshot);
            let file_suffix = format!("_{}", lang.label().to_lowercase());
            let out_path = unique_path(dir, stem, &file_suffix, ext, &mut used_paths);

            match fs::write(&out_path, html) {
                Ok(()) => {
                    report.untranslated += stats.untranslated;
                    report.saved_paths.push(out_path);
                }
                Err(e) => {
                    all_written = false;
                    report.errors.push(format!("{}: {e}", out_path.display()));
                }
            }
        }

        if all_written {
            report.completed.push(job.source);
        }
    }

    report
}

/// `{stem}{suffix}.{ext}`; nếu đã tồn tại (trên đĩa HOẶC đã được chọn trong chính lượt xuất này —
/// vd hai tệp nguồn khác thư mục không trùng, nhưng cùng stem trong cùng thư mục thì có) thì tăng dần
/// `_v2`, `_v3`... tới khi tìm được tên chưa dùng.
fn unique_path(
    dir: &Path,
    stem: &str,
    suffix: &str,
    ext: &str,
    used: &mut HashSet<PathBuf>,
) -> PathBuf {
    let base = format!("{stem}{suffix}");
    let mut candidate = dir.join(format!("{base}.{ext}"));
    let mut version = 2;
    while candidate.exists() || used.contains(&candidate) {
        candidate = dir.join(format!("{base}_v{version}.{ext}"));
        version += 1;
    }
    used.insert(candidate.clone());
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::tagger::tag_html;
    use crate::engine::translate::Translator;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("peatag_export_{name}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("tạo được thư mục tạm");
        dir
    }

    fn snapshot_with_vi_hello() -> Snapshot {
        let mut translator = Translator::new();
        translator.learn_dict_entry("export hello", "vi", "xin chao");
        translator.snapshot()
    }

    fn job(source: PathBuf, html: &str) -> ExportJob {
        ExportJob { source, tagged_html: tag_html(html, None) }
    }

    const ONE_PARAGRAPH: &str = "<html><body><p>export hello</p></body></html>";

    fn settings(langs: &[Language], id_suffix: bool) -> ExportSettings {
        ExportSettings { langs: langs.to_vec(), use_api: false, id_suffix }
    }

    #[test]
    fn unique_path_adds_a_version_suffix_instead_of_overwriting() {
        let dir = temp_dir("unique");
        let mut used = HashSet::new();

        let first = unique_path(&dir, "index", "_en", "html", &mut used);
        assert_eq!(first, dir.join("index_en.html"));
        fs::write(&first, "x").expect("ghi được tệp tạm");

        let second = unique_path(&dir, "index", "_en", "html", &mut used);
        assert_eq!(second, dir.join("index_en_v2.html"));

        // Chưa ghi ra đĩa nhưng đã được chọn trong lượt này: vẫn không được trùng.
        let third = unique_path(&dir, "index", "_en", "html", &mut used);
        assert_eq!(third, dir.join("index_en_v3.html"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_writes_one_file_per_language_next_to_the_source_with_id_suffix() {
        let dir = temp_dir("write");
        let source = dir.join("index.html");

        let report = export_all(
            vec![job(source.clone(), ONE_PARAGRAPH)],
            &settings(&[Language::En, Language::Vi], true),
            &snapshot_with_vi_hello(),
        );

        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(report.saved_paths, vec![dir.join("index_en.html"), dir.join("index_vi.html")]);
        assert_eq!(report.completed, vec![source]);
        assert_eq!(report.untranslated, 0);

        let en = fs::read_to_string(dir.join("index_en.html")).expect("có tệp EN");
        let vi = fs::read_to_string(dir.join("index_vi.html")).expect("có tệp VI");
        assert!(en.contains("data-builder-id=\"page_text_1_en\""));
        assert!(en.contains("export hello"));
        assert!(vi.contains("data-builder-id=\"page_text_1_vi\""));
        assert!(vi.contains("xin chao"));
        assert!(!vi.contains("export hello"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_without_language_suffix_keeps_plain_ids() {
        let dir = temp_dir("plain_ids");
        let report = export_all(
            vec![job(dir.join("index.html"), ONE_PARAGRAPH)],
            &settings(&[Language::Vi], false),
            &snapshot_with_vi_hello(),
        );
        assert!(report.errors.is_empty(), "{:?}", report.errors);

        let vi = fs::read_to_string(dir.join("index_vi.html")).expect("có tệp VI");
        assert!(vi.contains("data-builder-id=\"page_text_1\""));
        assert!(!vi.contains("page_text_1_vi"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_export_never_overwrites_the_first() {
        let dir = temp_dir("twice");
        let item = job(dir.join("index.html"), ONE_PARAGRAPH);
        let settings = settings(&[Language::En, Language::Vi], true);
        let snapshot = snapshot_with_vi_hello();

        let first = export_all(vec![item.clone()], &settings, &snapshot);
        let second = export_all(vec![item], &settings, &snapshot);

        assert_eq!(first.saved_paths, vec![dir.join("index_en.html"), dir.join("index_vi.html")]);
        assert_eq!(
            second.saved_paths,
            vec![dir.join("index_en_v2.html"), dir.join("index_vi_v2.html")]
        );
        assert!(dir.join("index_en.html").exists() && dir.join("index_en_v2.html").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_counts_paragraphs_left_untranslated() {
        let dir = temp_dir("untranslated");
        let html = "<html><body><p>export hello</p><p>export unknown phrase</p></body></html>";

        let report = export_all(
            vec![job(dir.join("index.html"), html)],
            &settings(&[Language::Vi, Language::Zh], true),
            &snapshot_with_vi_hello(),
        );

        // VI: chỉ "export unknown phrase" chưa dịch (1). ZH: cả hai đoạn chưa dịch (2).
        assert_eq!(report.untranslated, 3);
        let zh = fs::read_to_string(dir.join("index_zh.html")).expect("có tệp ZH");
        assert!(zh.contains("export hello") && zh.contains("export unknown phrase"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_exported_source_name_does_not_get_its_language_suffix_doubled() {
        let dir = temp_dir("doubled");
        let report = export_all(
            vec![job(dir.join("index_en.html"), ONE_PARAGRAPH)],
            &settings(&[Language::Zh], true),
            &snapshot_with_vi_hello(),
        );
        assert_eq!(report.saved_paths, vec![dir.join("index_zh.html")]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_write_failure_is_reported_and_the_file_is_not_marked_completed() {
        let dir = temp_dir("failure");
        let missing_dir_source = dir.join("no_such_dir").join("index.html");

        let report = export_all(
            vec![job(missing_dir_source, ONE_PARAGRAPH)],
            &settings(&[Language::En], true),
            &snapshot_with_vi_hello(),
        );

        assert!(report.saved_paths.is_empty());
        assert!(report.completed.is_empty());
        assert_eq!(report.errors.len(), 1);
        assert!(report.error_summary().contains("index_en.html"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn exporting_without_any_language_is_an_error() {
        let dir = temp_dir("no_langs");
        let report = export_all(
            vec![job(dir.join("index.html"), ONE_PARAGRAPH)],
            &settings(&[], true),
            &snapshot_with_vi_hello(),
        );
        assert!(report.saved_paths.is_empty());
        assert_eq!(report.errors, vec!["Chưa chọn ngôn ngữ output nào".to_string()]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn error_summary_shows_two_errors_and_an_ellipsis_when_there_are_more() {
        let report = ExportReport {
            errors: vec!["a".to_string(), "b".to_string(), "c".to_string()],
            ..ExportReport::default()
        };
        assert_eq!(report.error_summary(), "a; b…");
    }
}
