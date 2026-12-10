//! Quy trình xử lý: nạp tệp → khớp bản đã xuất → gắn thẻ + kế thừa ID → dịch theo từng ngôn ngữ.
//!
//! Bản egui cũ gộp tất cả trong `AppState::rebuild_pipeline` và chạy lại toàn bộ mỗi lần đổi
//! một tuỳ chọn. Ở đây tách thành 2 giai đoạn và nhớ kết quả của từng giai đoạn:
//! - `retag`: chỉ gắn thẻ lại tệp nào mới nạp / đổi bản đã xuất / đổi chế độ.
//! - `retranslate`: chỉ dựng lại bản dịch nào không còn hợp lệ.
//! Kết quả đầu ra giống hệt bản cũ, chỉ không phải làm lại việc đã làm.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use crate::lang::Lang;

use super::doc::{ChangeCounts, FileStatus, HtmlDoc, LangOutput, OldFile};
use super::files;
use super::tagger;
use super::translate::{TranslationStats, Translator, UnitStatus};
use super::view;

/// Đọc 1 tệp thành `HtmlDoc`. Tệp không đọc được vẫn được thêm vào (trạng thái `Error`) để
/// người dùng thấy và biết lý do, giống bản cũ.
pub fn load_doc(path: &Path, dir: String, id: u64) -> HtmlDoc {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "?".to_string());

    let (source, size_kb, status, error) = match files::read_text(path) {
        Ok(raw) => (
            files::normalize_source(&raw),
            raw.len() as f32 / 1024.0,
            FileStatus::Pending,
            None,
        ),
        Err(message) => {
            let size = std::fs::metadata(path)
                .map(|meta| meta.len() as f32 / 1024.0)
                .unwrap_or(0.0);
            (String::new(), size, FileStatus::Error, Some(message))
        }
    };

    HtmlDoc {
        id,
        path: path.to_path_buf(),
        name,
        dir,
        size_kb,
        status,
        updated: "Vừa nạp".to_string(),
        error,
        source,
        dirty: true,
        tagged: None,
        tagged_in_update: false,
        old: HashMap::new(),
        summary: None,
        outputs: HashMap::new(),
    }
}

/// Làm mới các bản đã xuất TỰ TÌM THẤY cạnh từng tệp gốc (bỏ các bản tự tìm cũ rồi tìm lại từ
/// đĩa — cần gọi khi vào chế độ Cập nhật và sau mỗi lần xuất vì khi đó đĩa đã có thêm tệp).
/// Bản người dùng kéo thả vào (`auto == false`) được giữ nguyên.
pub fn refresh_olds(olds: &mut Vec<Arc<OldFile>>, docs: &[HtmlDoc]) {
    olds.retain(|old| !old.auto);
    for doc in docs {
        if doc.error.is_some() {
            continue;
        }
        for found in files::discover_exports(&doc.path) {
            if !olds.iter().any(|existing| existing.path == found.path) {
                olds.push(Arc::new(found));
            }
        }
    }
}

/// Gán cho từng tệp các bản đã xuất khớp tên (bất kể hậu tố ngôn ngữ / phiên bản) — mỗi ngôn
/// ngữ lấy bản phiên bản cao nhất. Tệp nào có tập bản đã xuất thay đổi sẽ được đánh dấu cần
/// gắn thẻ lại.
pub fn attach_olds(docs: &mut [HtmlDoc], olds: &[Arc<OldFile>]) {
    for doc in docs.iter_mut() {
        let key = files::match_key(&doc.path);
        let parent = doc.path.parent();
        let mut found: HashMap<Lang, Arc<OldFile>> = HashMap::new();

        for old in olds {
            if old.key != key || old.path == doc.path {
                continue;
            }
            // Bản tự tìm thấy chỉ dành cho tệp cùng thư mục; bản người dùng kéo thả vào thì khớp
            // theo tên như bản egui cũ (không phân biệt thư mục).
            if old.auto && old.path.parent() != parent {
                continue;
            }
            let better = found
                .get(&old.lang)
                .map_or(true, |current| old.version > current.version);
            if better {
                found.insert(old.lang, Arc::clone(old));
            }
        }

        // So theo đường dẫn + nội dung (không so con trỏ) để lần làm mới mà đĩa không đổi gì
        // thì không phải gắn thẻ lại.
        let unchanged = found.len() == doc.old.len()
            && found.iter().all(|(lang, old)| {
                doc.old
                    .get(lang)
                    .is_some_and(|current| current.path == old.path && current.content == old.content)
            });
        if !unchanged {
            doc.old = found;
            doc.dirty = true;
        }
    }
}

/// Giai đoạn 1: gắn `data-builder-id` / `data-editable`. Ở chế độ Cập nhật, các phần tử khớp
/// với bản đã xuất kế thừa lại ID cũ. Chỉ xử lý tệp cần xử lý.
pub fn retag(docs: &mut [HtmlDoc], update_mode: bool) {
    for doc in docs.iter_mut() {
        if doc.error.is_some() {
            doc.tagged = None;
            doc.outputs.clear();
            doc.summary = None;
            doc.dirty = false;
            continue;
        }
        if doc.tagged.is_some() && !doc.dirty && doc.tagged_in_update == update_mode {
            continue;
        }

        let tagged = {
            let old_content = if update_mode {
                doc.id_source().map(|old| old.content.as_str())
            } else {
                None
            };
            tagger::tag_html(&doc.source, old_content)
        };
        let summary = if update_mode {
            summarize(doc, &tagged)
        } else {
            None
        };

        doc.tagged = Some(tagged);
        doc.summary = summary;
        doc.tagged_in_update = update_mode;
        doc.dirty = false;
        // Bản dịch dựng từ lần gắn thẻ trước không còn đúng nữa.
        doc.outputs.clear();
    }
}

/// Tổng kết thay đổi của một tệp so với bản đã xuất (hiện ở sidebar). Ưu tiên so nội dung với
/// bản đã xuất tiếng Anh; nếu chỉ có bản ở ngôn ngữ khác thì so theo tập ID.
fn summarize(doc: &HtmlDoc, tagged: &str) -> Option<ChangeCounts> {
    if doc.old.is_empty() {
        return None;
    }
    match doc.old.get(&Lang::SOURCE) {
        Some(old) => {
            // Bỏ hậu tố ngôn ngữ trong ID của bản đã xuất để so với bản vừa gắn thẻ (chưa có
            // hậu tố); cả hai cùng qua html5ever nên định dạng so sánh được với nhau.
            let before = tagger::append_id_suffix(&old.content, "");
            Some(view::count_changes(&before, tagged))
        }
        None => {
            let old = doc.id_source()?;
            Some(view::count_id_changes(&old.content, tagged))
        }
    }
}

/// Giai đoạn 2: dịch bản đã gắn thẻ sang từng ngôn ngữ trong `langs`, rồi (nếu bật) gắn hậu
/// tố ngôn ngữ vào ID. Trả về tổng thống kê của mọi tệp × ngôn ngữ.
///
/// Một bản dịch đã dựng còn dùng được khi đổi tuỳ chọn nếu:
/// - cùng tuỳ chọn hậu tố ID (đổi hậu tố thì mọi ID đều đổi nên phải dựng lại), và
/// - không còn đoạn nào chưa dịch (bản dịch online mới về hay việc bật API không thể làm nó
///   đổi), hoặc vẫn cùng "thế hệ" bản dịch và cùng chế độ API (để đoạn chưa dịch vẫn được ghi
///   nhận cho API khi vừa bật).
pub fn retranslate(
    docs: &mut [HtmlDoc],
    translator: &mut Translator,
    langs: &[Lang],
    online_api: bool,
    id_suffix: bool,
) -> TranslationStats {
    let generation = translator.generation();
    let mut total = TranslationStats::default();

    for doc in docs.iter_mut() {
        let Some(tagged) = doc.tagged.take() else {
            doc.outputs.clear();
            continue;
        };
        doc.outputs.retain(|lang, _| langs.contains(lang));

        for &lang in langs {
            let fresh = doc.outputs.get(&lang).is_some_and(|output| {
                output.id_suffix == id_suffix
                    && (output.missing == 0
                        || (output.generation == generation && output.online_api == online_api))
            });
            if !fresh {
                let (html, stats, units) =
                    translator.translate_html_detailed(&tagged, lang, online_api);
                let html = if id_suffix {
                    tagger::append_id_suffix(&html, lang.id_suffix())
                } else {
                    html
                };
                let missing = units
                    .iter()
                    .filter(|unit| **unit == UnitStatus::Missing)
                    .count();
                doc.outputs.insert(
                    lang,
                    LangOutput {
                        html,
                        units,
                        stats,
                        missing,
                        generation,
                        id_suffix,
                        online_api,
                    },
                );
            }
            if let Some(output) = doc.outputs.get(&lang) {
                total.merge(output.stats);
            }
        }
        doc.tagged = Some(tagged);
    }

    // Đẩy các đoạn chưa dịch (nếu bật API) cho thread nền.
    translator.spawn_pending_batch();
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("peatag_pipeline_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("tạo được thư mục tạm");
        dir
    }

    const PAGE: &str = "<html><body><h1>Welcome</h1><p>Hello world</p></body></html>";

    #[test]
    fn load_doc_reads_and_normalizes_a_file() {
        let dir = temp_dir("load");
        let path = dir.join("index.html");
        std::fs::write(&path, "\u{feff}<p>a</p>\r\n").unwrap();
        let doc = load_doc(&path, "site".to_string(), 7);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(doc.id, 7);
        assert_eq!(doc.name, "index.html");
        assert_eq!(doc.dir, "site");
        assert_eq!(doc.status, FileStatus::Pending);
        assert_eq!(doc.source, "<p>a</p>\n");
        assert!(doc.dirty);
    }

    #[test]
    fn load_doc_marks_an_unreadable_file_as_error() {
        let doc = load_doc(Path::new("/không/có/tệp/này.html"), String::new(), 1);
        assert_eq!(doc.status, FileStatus::Error);
        assert!(doc.error.is_some());
        assert!(doc.source.is_empty());
    }

    #[test]
    fn retag_then_retranslate_builds_tagged_output_for_the_source_language() {
        let dir = temp_dir("pipeline");
        let path = dir.join("index.html");
        std::fs::write(&path, PAGE).unwrap();
        let mut docs = vec![load_doc(&path, String::new(), 1)];
        let mut translator = Translator::new();

        retag(&mut docs, false);
        let stats = retranslate(&mut docs, &mut translator, &[Lang::En], false, true);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(!docs[0].dirty);
        let output = docs[0].outputs.get(&Lang::En).expect("có bản EN");
        // Bản gốc EN được gắn ID và (khi bật hậu tố) mọi ID kết thúc bằng _en.
        assert!(output.html.contains("data-builder-id="));
        assert!(output.html.contains("_en\""));
        assert_eq!(stats.untranslated, 0);
    }

    #[test]
    fn retag_skips_files_that_are_already_tagged_for_the_same_mode() {
        let dir = temp_dir("skip");
        let path = dir.join("index.html");
        std::fs::write(&path, PAGE).unwrap();
        let mut docs = vec![load_doc(&path, String::new(), 1)];
        retag(&mut docs, false);
        let first = docs[0].tagged.clone();
        // Dò dấu vết: đổi nguồn mà không đánh dấu dirty -> retag phải bỏ qua.
        docs[0].source = "<p>khác hẳn</p>".to_string();
        retag(&mut docs, false);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(docs[0].tagged, first);
    }

    #[test]
    fn an_unchanged_translation_is_reused_when_options_do_not_affect_it() {
        let dir = temp_dir("cache");
        let path = dir.join("index.html");
        std::fs::write(&path, PAGE).unwrap();
        let mut docs = vec![load_doc(&path, String::new(), 1)];
        let mut translator = Translator::new();
        retag(&mut docs, false);

        retranslate(&mut docs, &mut translator, &[Lang::En], false, true);
        // Đánh dấu bản đã dựng để nhận ra nếu bị dựng lại.
        docs[0].outputs.get_mut(&Lang::En).unwrap().html = "ĐÃ-DỰNG".to_string();
        // Bật API: bản EN không có đoạn chưa dịch nên giữ nguyên.
        retranslate(&mut docs, &mut translator, &[Lang::En], true, true);
        assert_eq!(docs[0].outputs[&Lang::En].html, "ĐÃ-DỰNG");
        // Đổi hậu tố ID: mọi ID đổi nên phải dựng lại.
        retranslate(&mut docs, &mut translator, &[Lang::En], true, false);
        let _ = std::fs::remove_dir_all(&dir);
        assert_ne!(docs[0].outputs[&Lang::En].html, "ĐÃ-DỰNG");
    }

    #[test]
    fn update_mode_inherits_ids_from_the_previous_english_export() {
        let dir = temp_dir("update");
        let source = dir.join("index.html");
        std::fs::write(&source, PAGE).unwrap();

        // Lần xuất đầu (Tạo mới).
        let mut docs = vec![load_doc(&source, String::new(), 1)];
        let mut translator = Translator::new();
        retag(&mut docs, false);
        retranslate(&mut docs, &mut translator, &[Lang::En], false, true);
        let first_export = docs[0].outputs[&Lang::En].html.clone();
        std::fs::write(dir.join("index_en.html"), &first_export).unwrap();

        // Bản mới thêm một đoạn ở cuối rồi chạy ở chế độ Cập nhật.
        std::fs::write(
            &source,
            "<html><body><h1>Welcome</h1><p>Hello world</p><p>Brand new paragraph</p></body></html>",
        )
        .unwrap();
        let mut docs = vec![load_doc(&source, String::new(), 2)];
        let mut olds: Vec<Arc<OldFile>> = Vec::new();
        refresh_olds(&mut olds, &docs);
        assert_eq!(olds.len(), 1);
        attach_olds(&mut docs, &olds);
        retag(&mut docs, true);
        retranslate(&mut docs, &mut translator, &[Lang::En], false, true);
        let second_export = docs[0].outputs[&Lang::En].html.clone();
        let summary = docs[0].summary;
        let _ = std::fs::remove_dir_all(&dir);

        // Phần tử cũ giữ nguyên ID, phần tử mới nhận ID nối tiếp.
        let old_ids = tagger::builder_ids(&first_export);
        let new_ids = tagger::builder_ids(&second_export);
        assert!(old_ids.iter().all(|id| new_ids.contains(id)));
        assert_eq!(new_ids.len(), old_ids.len() + 1);
        assert_eq!(summary.map(|counts| counts.total() > 0), Some(true));
    }
}
