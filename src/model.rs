//! Mô hình dữ liệu mà giao diện đọc, dựng từ kết quả của lõi xử lý thật (`crate::engine`).
//! Tệp gốc viết bằng tiếng Anh. Bản dịch VI / ZH / JA của mỗi đoạn ở một trong 4 trạng thái:
//! khớp từ điển, cần dịch online, bỏ qua (tên riêng, thương hiệu) hoặc chưa có bản dịch.
//!
//! Tên kiểu, tên trường và tên hàm mà giao diện đang gọi được giữ nguyên so với bản dựng giao diện
//! ban đầu; chỉ phần dữ liệu phía sau là thật (thay cho dữ liệu giả lập).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use gpui::SharedString;

use crate::engine::export::ExportJob;
use crate::engine::lang::Language;
use crate::engine::naming;
use crate::engine::project::{Loaded, Processed, Source};
use crate::engine::translate::{Resolved, Translator};
use crate::engine::units::{collapse_ws, Analyzed, UnitChange};

/// Ngôn ngữ đích của `Segment::targets`, theo đúng thứ tự mảng (VI, ZH, JA).
const TARGET_LANGS: [Language; 3] = [Language::Vi, Language::Zh, Language::Ja];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    fn index(self) -> usize {
        self as usize
    }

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

    /// Mã dùng cho thuộc tính `lang` và hậu tố tên tệp.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Vi => "vi",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
        }
    }

    /// Ngôn ngữ tương ứng của lõi xử lý.
    pub fn engine(self) -> Language {
        match self {
            Lang::En => Language::En,
            Lang::Vi => Language::Vi,
            Lang::Zh => Language::Zh,
            Lang::Ja => Language::Ja,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStatus {
    Pending,
    Done,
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
            FileStatus::Error => "Lỗi phân tích",
        }
    }
}

/// Thay đổi của một đoạn khi so bản mới với bản đã xuất (chế độ Cập nhật).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    Added,
    Modified,
    Removed,
}

/// Bản dịch của một đoạn sang một ngôn ngữ đích.
// `Dict` và `Online` được tạo từ bước dịch (từ điển / API dịch nền), nối vào ở lượt kế tiếp.
#[allow(dead_code)]
#[derive(Clone)]
pub enum Tr {
    /// Khớp từ điển có sẵn.
    Dict(SharedString),
    /// Lấy từ API dịch online.
    Online(SharedString),
    /// Giữ nguyên văn bản gốc (tên riêng, thương hiệu…).
    Skip,
    /// Chưa có bản dịch.
    Missing,
}

/// Trạng thái thực tế của một đoạn khi xuất sang một ngôn ngữ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrStatus {
    Source,
    Dict,
    Online,
    Skip,
    Missing,
}

/// Một đoạn văn bản nằm trong một thẻ HTML (một "đơn vị dịch" của lõi xử lý).
#[derive(Clone)]
pub struct Segment {
    pub tag: &'static str,
    /// `data-builder-id` của thẻ; riêng giá trị thuộc tính có dạng `id@thuộc_tính`
    /// (vd `page_input_1@placeholder`).
    pub key: SharedString,
    source: SharedString,
    /// Nguyên văn đoạn (giữ cả khoảng trắng): khoá để tra từ điển và gửi API dịch.
    raw: String,
    /// Bản dịch VI, ZH, JA.
    targets: [Tr; 3],
    /// Nội dung ở lần xuất trước (EN, VI, ZH, JA) nếu đoạn đã bị sửa.
    prev: Option<[SharedString; 4]>,
    pub change: Change,
}

impl Segment {
    pub fn source(&self) -> SharedString {
        self.source.clone()
    }

    /// Nội dung và trạng thái khi xuất sang `lang`. Đoạn chưa dịch tạm giữ văn bản gốc.
    /// Khi tắt API dịch online, các đoạn cần dịch online được tính là chưa dịch.
    pub fn output(&self, lang: Lang, online_api: bool) -> (SharedString, TrStatus) {
        let target = match lang {
            Lang::En => return (self.source(), TrStatus::Source),
            other => &self.targets[other.index() - 1],
        };
        match target {
            Tr::Dict(text) => (text.clone(), TrStatus::Dict),
            Tr::Online(text) if online_api => (text.clone(), TrStatus::Online),
            Tr::Skip => (self.source(), TrStatus::Skip),
            Tr::Online(_) | Tr::Missing => (self.source(), TrStatus::Missing),
        }
    }

    /// Nội dung ở lần xuất trước.
    pub fn prev_text(&self, lang: Lang, online_api: bool) -> SharedString {
        match &self.prev {
            Some(prev) => prev[lang.index()].clone(),
            None => self.output(lang, online_api).0,
        }
    }

    /// `data-builder-id` hiển thị khi xuất sang `lang`: thêm hậu tố ngôn ngữ (`_vi`) khi bật công
    /// tắc "Hậu tố ngôn ngữ". Với giá trị thuộc tính (`id@attr`) hậu tố nằm ngay sau phần `id`.
    pub fn key_for(&self, lang: Lang, id_suffix: bool) -> SharedString {
        if !id_suffix {
            return self.key.clone();
        }
        match self.key.split_once('@') {
            Some((id, attr)) => format!("{id}_{}@{attr}", lang.tag()).into(),
            None => format!("{}_{}", self.key, lang.tag()).into(),
        }
    }

    /// Tra từ điển và cache phiên cho các ngôn ngữ đích còn chưa có bản dịch. Đoạn đã khớp từ điển
    /// hoặc đã bỏ qua thì giữ nguyên (kết quả đó không đổi); đoạn chờ API dịch tra lại mỗi lần.
    /// Không gọi mạng.
    fn resolve_missing(&mut self, translator: &Translator) {
        for (slot, language) in TARGET_LANGS.into_iter().enumerate() {
            if !matches!(self.targets[slot], Tr::Missing) {
                continue;
            }
            self.targets[slot] = match translator.resolve(&self.raw, language) {
                Resolved::Dict(text) => Tr::Dict(collapse_ws(&text).into()),
                Resolved::Online(text) => Tr::Online(collapse_ws(&text).into()),
                Resolved::Skip => Tr::Skip,
                Resolved::Missing | Resolved::Empty => Tr::Missing,
            };
        }
    }

    /// Dựng đoạn từ một đơn vị dịch của lõi xử lý. Bản dịch VI / ZH / JA chưa có (`Tr::Missing`)
    /// cho tới khi bước dịch điền vào.
    fn from_analyzed(analyzed: &Analyzed) -> Self {
        let unit = &analyzed.unit;
        let key: SharedString = match unit.attr {
            Some(attr) => format!("{}@{attr}", unit.id).into(),
            None => unit.id.clone().into(),
        };
        let (change, prev) = match &analyzed.change {
            UnitChange::Same => (Change::Same, None),
            UnitChange::Added => (Change::Added, None),
            UnitChange::Removed => (Change::Removed, None),
            UnitChange::Modified { prev } => {
                let text: SharedString = collapse_ws(prev).into();
                (Change::Modified, Some([text.clone(), text.clone(), text.clone(), text]))
            }
        };
        Self {
            tag: intern_tag(&unit.tag),
            key,
            source: collapse_ws(&unit.text).into(),
            raw: unit.text.clone(),
            targets: [Tr::Missing, Tr::Missing, Tr::Missing],
            prev,
            change,
        }
    }
}

/// Tên thẻ HTML (`h1`, `p`, `meta`...) thành `&'static str`. Tập tên thẻ rất nhỏ và hữu hạn nên
/// mỗi tên chỉ được cấp phát một lần cho cả vòng đời chương trình.
fn intern_tag(name: &str) -> &'static str {
    static TAGS: OnceLock<Mutex<HashMap<String, &'static str>>> = OnceLock::new();
    let mut tags = TAGS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(tag) = tags.get(name) {
        return *tag;
    }
    let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
    tags.insert(name.to_string(), leaked);
    leaked
}

/// Một tệp HTML đã nạp.
// `old_path` được bước xem trước từng dòng (Lượt 4B) dùng.
#[allow(dead_code)]
#[derive(Clone)]
pub struct FileEntry {
    pub name: SharedString,
    pub dir: SharedString,
    pub size_kb: f32,
    pub status: FileStatus,
    pub updated: SharedString,
    pub error: Option<SharedString>,
    pub segments: Vec<Segment>,
    /// Đường dẫn thật trên đĩa — khoá để nhận ra tệp được nạp lại.
    pub path: PathBuf,
    /// Nội dung gốc đã đọc, giữ để gắn thẻ lại khi đổi chế độ mà không phải đọc đĩa lần nữa.
    pub source_html: String,
    /// HTML tiếng Anh đã gắn `data-builder-id` / `data-editable` (chưa dịch).
    pub tagged_html: Option<String>,
    /// Bản đã xuất được dùng để kế thừa ID (chế độ Cập nhật).
    pub old_path: Option<PathBuf>,
}

impl FileEntry {
    /// Dựng từ một tệp đã đọc và gắn thẻ ở luồng nền.
    pub fn from_loaded(loaded: Loaded) -> Self {
        let Loaded { source, processed } = loaded;
        let Source { path, root, from_folder, size_bytes, content } = source;

        let (source_html, status, error) = match content {
            Ok(text) => (text, FileStatus::Pending, None),
            Err(message) => (String::new(), FileStatus::Error, Some(SharedString::from(message))),
        };

        let mut entry = Self {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
            dir: display_dir(&path, &root, from_folder).into(),
            size_kb: size_bytes as f32 / 1024.0,
            status,
            updated: "Vừa nạp".into(),
            error,
            segments: Vec::new(),
            path,
            source_html,
            tagged_html: None,
            old_path: None,
        };
        if let Some(processed) = processed {
            entry.apply(processed);
        }
        entry
    }

    /// Nhận kết quả gắn thẻ mới (khi đổi chế độ Tạo mới <-> Cập nhật, hoặc có thêm bản đã xuất).
    pub fn apply(&mut self, processed: Processed) {
        self.segments = processed.units.iter().map(Segment::from_analyzed).collect();
        self.tagged_html = Some(processed.tagged_html);
        self.old_path = processed.old_path;
    }

    /// Tra từ điển cho các đoạn còn chưa có bản dịch (xem `Segment::resolve_missing`).
    pub fn resolve_translations(&mut self, translator: &Translator) {
        for segment in self.segments.iter_mut().filter(|s| s.change != Change::Removed) {
            segment.resolve_missing(translator);
        }
    }

    /// Ghi nhận các đoạn còn chưa có bản dịch (không tính đoạn bỏ qua) của `langs` để gửi API dịch
    /// nền ở lần `spawn_pending_batch` kế tiếp. Ngôn ngữ nguồn không cần dịch.
    pub fn queue_api_misses(&self, translator: &mut Translator, langs: &[Lang]) {
        for segment in self.segments.iter().filter(|s| s.change != Change::Removed) {
            for &lang in langs.iter().filter(|lang| **lang != Lang::SOURCE) {
                if matches!(segment.targets[lang.index() - 1], Tr::Missing) {
                    translator.queue_miss(&segment.raw, lang.engine());
                }
            }
        }
    }

    /// Dữ liệu để xuất tệp; `None` nếu tệp lỗi hoặc chưa gắn thẻ.
    pub fn export_job(&self) -> Option<ExportJob> {
        if self.status == FileStatus::Error {
            return None;
        }
        self.tagged_html
            .as_ref()
            .map(|html| ExportJob { source: self.path.clone(), tagged_html: html.clone() })
    }

    /// Đánh dấu đã xuất xong.
    pub fn mark_exported(&mut self) {
        self.status = FileStatus::Done;
        self.updated = "Vừa xong".into();
    }

    /// (đường dẫn, nội dung gốc) để gắn thẻ lại; `None` nếu tệp không đọc được.
    pub fn reprocess_input(&self) -> Option<(PathBuf, String)> {
        if self.status == FileStatus::Error {
            None
        } else {
            Some((self.path.clone(), self.source_html.clone()))
        }
    }

    pub fn rel_path(&self) -> String {
        if self.dir.is_empty() {
            self.name.to_string()
        } else {
            format!("{}/{}", self.dir, self.name)
        }
    }

    /// Đường dẫn tệp xuất để hiển thị, vd `pages/about_vi.html`. Theo quy tắc của bản egui: tên
    /// tệp xuất luôn là `{tên gốc}_{ngôn ngữ}.html` nằm cạnh tệp nguồn, bất kể công tắc "Hậu tố
    /// ngôn ngữ" (công tắc đó chỉ quyết định hậu tố trong `data-builder-id`).
    pub fn output_path(&self, lang: Lang) -> String {
        let file = naming::export_file_name(&self.path, lang.tag());
        if self.dir.is_empty() {
            file
        } else {
            format!("{}/{file}", self.dir)
        }
    }

    /// (thêm, sửa, xoá) trong chế độ Cập nhật.
    pub fn change_counts(&self) -> (usize, usize, usize) {
        let mut counts = (0, 0, 0);
        for segment in &self.segments {
            match segment.change {
                Change::Added => counts.0 += 1,
                Change::Modified => counts.1 += 1,
                Change::Removed => counts.2 += 1,
                Change::Same => {}
            }
        }
        counts
    }
}

/// Thư mục hiển thị trong danh sách: với tệp quét từ một thư mục được thả là đường dẫn tương đối
/// so với thư mục đó (rỗng nếu nằm ngay ở gốc); với tệp thả riêng là tên thư mục chứa nó.
fn display_dir(path: &Path, root: &Path, from_folder: bool) -> String {
    let parent = path.parent();
    if from_folder {
        parent
            .and_then(|dir| dir.strip_prefix(root).ok())
            .map(|relative| relative.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    } else {
        parent
            .and_then(|dir| dir.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::project;

    fn loaded_from(path: &str, root: &str, from_folder: bool, html: &str) -> Loaded {
        Loaded {
            source: Source {
                path: PathBuf::from(path),
                root: PathBuf::from(root),
                from_folder,
                size_bytes: 2048,
                content: Ok(html.to_string()),
            },
            processed: Some(project::process(html, None)),
        }
    }

    const HTML: &str = "<html><body><h1>Welcome home</h1><p>Plain paragraph text.</p></body></html>";

    #[test]
    fn missing_translations_keep_the_source_text_and_report_missing() {
        let entry = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, HTML));
        assert!(!entry.segments.is_empty());
        let segment = &entry.segments[0];

        let (text, status) = segment.output(Lang::Vi, true);
        assert_eq!(status, TrStatus::Missing);
        assert_eq!(text.to_string(), segment.source().to_string());

        let (_, source_status) = segment.output(Lang::En, false);
        assert_eq!(source_status, TrStatus::Source);
    }

    #[test]
    fn key_for_puts_the_language_suffix_before_the_attribute_marker() {
        let mut segment =
            FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, HTML)).segments[0].clone();
        segment.key = "page_input_1@placeholder".into();
        assert_eq!(segment.key_for(Lang::Vi, true).to_string(), "page_input_1_vi@placeholder");
        assert_eq!(segment.key_for(Lang::Vi, false).to_string(), "page_input_1@placeholder");

        segment.key = "page_text_1".into();
        assert_eq!(segment.key_for(Lang::Zh, true).to_string(), "page_text_1_zh");
    }

    #[test]
    fn folder_files_show_their_relative_dir_and_single_files_show_the_parent_name() {
        let nested = FileEntry::from_loaded(loaded_from("/site/pages/about.html", "/site", true, HTML));
        assert_eq!(nested.dir.to_string(), "pages");
        assert_eq!(nested.rel_path(), "pages/about.html");

        let at_root = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, HTML));
        assert_eq!(at_root.dir.to_string(), "");
        assert_eq!(at_root.rel_path(), "index.html");

        let single = FileEntry::from_loaded(loaded_from("/work/landing/home.html", "/work/landing", false, HTML));
        assert_eq!(single.dir.to_string(), "landing");
    }

    #[test]
    fn output_path_always_uses_the_language_file_suffix() {
        let entry = FileEntry::from_loaded(loaded_from("/site/pages/about.html", "/site", true, HTML));
        assert_eq!(entry.output_path(Lang::Vi), "pages/about_vi.html");
        assert_eq!(entry.output_path(Lang::En), "pages/about_en.html");
    }

    #[test]
    fn unreadable_files_become_error_entries_without_segments() {
        let loaded = Loaded {
            source: Source {
                path: PathBuf::from("/site/broken.html"),
                root: PathBuf::from("/site"),
                from_folder: true,
                size_bytes: 3,
                content: Err("Không đọc được file: invalid UTF-8".to_string()),
            },
            processed: None,
        };
        let entry = FileEntry::from_loaded(loaded);
        assert_eq!(entry.status, FileStatus::Error);
        assert!(entry.error.is_some());
        assert!(entry.segments.is_empty());
        assert!(entry.reprocess_input().is_none());
    }

    #[test]
    fn change_counts_follow_the_segment_changes() {
        let html_old = r#"<html><body>
            <p data-builder-id="page_text_1_en" data-editable="text">Alpha paragraph text.</p>
            <p data-builder-id="page_text_2_en" data-editable="text">Beta paragraph text.</p>
            </body></html>"#;
        let html_new = "<html><body><p>Alpha paragraph text.</p><p>Gamma paragraph text.</p></body></html>";
        let old = project::OldFile { path: PathBuf::from("/site/index_en.html"), content: html_old.to_string() };
        let loaded = Loaded {
            source: Source {
                path: PathBuf::from("/site/index.html"),
                root: PathBuf::from("/site"),
                from_folder: true,
                size_bytes: 100,
                content: Ok(html_new.to_string()),
            },
            processed: Some(project::process(html_new, Some(&old))),
        };
        let entry = FileEntry::from_loaded(loaded);
        // "Gamma" thay thế "Beta" cùng vị trí -> kế thừa ID và được tính là một đoạn đã sửa.
        assert_eq!(entry.change_counts(), (0, 1, 0));
    }

    #[test]
    fn resolve_translations_fills_hits_and_the_api_switch_gates_online_ones() {
        let html = "<html><body><p>model hello</p><p>model world</p><p>model unknown phrase</p></body></html>";
        let mut entry = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, html));
        assert_eq!(entry.segments.len(), 3);

        let mut translator = Translator::new();
        translator.learn_dict_entry("model hello", "vi", "xin chao");
        translator.learn_session_entry("model world", "vi", "the gioi");
        entry.resolve_translations(&translator);

        let hello = &entry.segments[0];
        let (text, status) = hello.output(Lang::Vi, false);
        assert_eq!((text.to_string(), status), ("xin chao".to_string(), TrStatus::Dict));
        // Ngôn ngữ chưa có trong từ điển vẫn là "chưa dịch".
        assert_eq!(hello.output(Lang::Zh, true).1, TrStatus::Missing);

        // Bản dịch online chỉ được dùng khi bật API; tắt thì tính là chưa dịch, giữ văn bản gốc.
        let world = &entry.segments[1];
        let (online_text, online_status) = world.output(Lang::Vi, true);
        assert_eq!((online_text.to_string(), online_status), ("the gioi".to_string(), TrStatus::Online));
        let (off_text, off_status) = world.output(Lang::Vi, false);
        assert_eq!((off_text.to_string(), off_status), ("model world".to_string(), TrStatus::Missing));

        assert_eq!(entry.segments[2].output(Lang::Vi, true).1, TrStatus::Missing);
    }

    #[test]
    fn resolve_translations_picks_up_translations_that_arrive_later() {
        let html = "<html><body><p>model later phrase</p></body></html>";
        let mut entry = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, html));
        let mut translator = Translator::new();

        entry.resolve_translations(&translator);
        assert_eq!(entry.segments[0].output(Lang::Ja, true).1, TrStatus::Missing);

        // API dịch xong: bản dịch vào cache phiên, lần tra kế tiếp áp vào đoạn.
        translator.learn_session_entry("model later phrase", "ja", "あとで");
        entry.resolve_translations(&translator);
        let (text, status) = entry.segments[0].output(Lang::Ja, true);
        assert_eq!((text.to_string(), status), ("あとで".to_string(), TrStatus::Online));
    }

    #[test]
    fn queue_api_misses_only_queues_unresolved_segments_of_the_chosen_target_languages() {
        let html = "<html><body><p>model hello</p><p>model world</p></body></html>";
        let mut entry = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, html));
        let mut translator = Translator::new();
        translator.learn_dict_entry("model hello", "vi", "xin chao");
        entry.resolve_translations(&translator);

        // EN là ngôn ngữ nguồn (bỏ qua); "model hello" đã có bản VI nên chỉ còn "model world" chờ API.
        entry.queue_api_misses(&mut translator, &[Lang::En, Lang::Vi]);
        assert_eq!(translator.queued_misses(), &[("model world".to_string(), "vi".to_string())]);

        // Thêm ZH: cả hai đoạn đều chưa có bản dịch tiếng Trung (khoá nội bộ của tiếng Trung là zh).
        entry.queue_api_misses(&mut translator, &[Lang::Zh]);
        assert_eq!(translator.queued_misses().len(), 3);
        assert!(translator.queued_misses().contains(&("model hello".to_string(), "zh".to_string())));
    }

    #[test]
    fn export_job_carries_the_tagged_html_and_skips_error_files() {
        let mut entry = FileEntry::from_loaded(loaded_from("/site/index.html", "/site", true, HTML));
        let job = entry.export_job().expect("có dữ liệu xuất");
        assert_eq!(job.source, PathBuf::from("/site/index.html"));
        assert!(job.tagged_html.contains("data-builder-id"));

        entry.mark_exported();
        assert_eq!(entry.status, FileStatus::Done);
        assert_eq!(entry.updated.to_string(), "Vừa xong");

        entry.status = FileStatus::Error;
        assert!(entry.export_job().is_none());
    }
}
