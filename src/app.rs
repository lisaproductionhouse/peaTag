//! View gốc của peaTag: giữ trạng thái giao diện, nối giao diện với lõi xử lý thật (`engine`)
//! và ghép 4 khu vực chính: header, sidebar, workspace, footer.

mod footer;
mod header;
mod sidebar;
mod workspace;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    div, prelude::*, px, ClickEvent, Context, ExternalPaths, PathPromptOptions, ScrollHandle,
    SharedString, Subscription, Task, Window,
};

use crate::engine::doc::{FileStatus, HtmlDoc, OldFile};
use crate::engine::translate::{TranslationStats, Translator};
use crate::engine::view::{self, PairData, PairInput};
use crate::engine::{export, files, pipeline};
use crate::lang::Lang;
use crate::theme::{ActiveTheme, Theme, ThemeMode, ThemePref};
use crate::ui::components::{fmt_int, icon, icon_button};
use crate::ui::icons::Icon;

/// Chế độ làm việc.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Gắn thẻ và xuất bản mới từ tệp gốc.
    Create,
    /// So tệp mới với bản đã xuất (nằm cạnh tệp gốc), kế thừa ID cũ và chỉ ra phần thay đổi.
    Update,
}

/// Bộ lọc danh sách tệp ở sidebar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Pending,
    Done,
    Error,
}

impl Filter {
    fn matches(self, status: FileStatus) -> bool {
        match self {
            Filter::All => true,
            Filter::Pending => status == FileStatus::Pending,
            Filter::Done => status == FileStatus::Done,
            Filter::Error => status == FileStatus::Error,
        }
    }
}

/// Cách hiển thị nội dung trong 2 khung đối chiếu.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PaneView {
    Code,
    Page,
}

struct ExportOptions {
    /// Dùng API dịch online cho các đoạn không khớp từ điển. Luôn TẮT khi mới khởi động.
    online_api: bool,
    /// Gắn hậu tố ngôn ngữ (`_vi`) vào `data-builder-id`; hậu tố cũ được bóc trước khi thêm để
    /// không bị nhân đôi. Tên tệp xuất luôn theo quy tắc `{tên}_{ngôn ngữ}.html`.
    lang_suffix: bool,
}

enum ToastKind {
    Success,
    Info,
    Error,
}

struct Toast {
    kind: ToastKind,
    message: SharedString,
}

impl Toast {
    fn success(message: impl Into<SharedString>) -> Self {
        Self { kind: ToastKind::Success, message: message.into() }
    }

    fn info(message: impl Into<SharedString>) -> Self {
        Self { kind: ToastKind::Info, message: message.into() }
    }

    fn error(message: impl Into<SharedString>) -> Self {
        Self { kind: ToastKind::Error, message: message.into() }
    }
}

/// Dữ liệu 2 khung đã dựng sẵn cho một (tệp, chế độ, ngôn ngữ).
struct ViewCache {
    key: ViewKey,
    data: Rc<PairData>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct ViewKey {
    doc: u64,
    revision: u64,
    mode: Mode,
    lang: Lang,
}

pub struct PeaTagApp {
    mode: Mode,
    files: Vec<HtmlDoc>,
    /// Các bản đã xuất dùng làm mốc đối chiếu ở chế độ Cập nhật: tự tìm thấy cạnh tệp gốc hoặc
    /// do người dùng kéo thả vào.
    olds: Vec<Arc<OldFile>>,
    translator: Translator,
    /// Thống kê dịch của mọi tệp hợp lệ × ngôn ngữ đích đang chọn.
    stats: TranslationStats,
    next_doc_id: u64,
    /// Tăng mỗi khi kết quả xử lý thay đổi — để biết dữ liệu 2 khung dựng sẵn đã cũ.
    revision: u64,
    selected: Option<usize>,
    filter: Filter,
    export_langs: Vec<Lang>,
    preview_lang: Lang,
    view: PaneView,
    sync_scroll: bool,
    options: ExportOptions,
    theme_pref: ThemePref,
    toast: Option<Toast>,
    scroll_left: ScrollHandle,
    scroll_right: ScrollHandle,
    /// Đang có tác vụ định kỳ lấy kết quả dịch online từ thread nền về.
    polling: bool,
    _poll_task: Option<Task<()>>,
    view_cache: RefCell<Option<ViewCache>>,
    _appearance: Subscription,
}

impl PeaTagApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Đổi theme theo hệ điều hành khi người dùng chọn "Theo hệ thống".
        let appearance = cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme_pref == ThemePref::System {
                this.apply_theme(window, cx);
            }
        });

        // Cảnh báo (nếu có) khi đọc local_dict.json lúc khởi động.
        let mut translator = Translator::new();
        let toast = translator
            .dict_load_warning
            .take()
            .map(|message| Toast::info(message));

        Self {
            mode: Mode::Create,
            files: Vec::new(),
            olds: Vec::new(),
            translator,
            stats: TranslationStats::default(),
            next_doc_id: 1,
            revision: 0,
            selected: None,
            filter: Filter::All,
            // Mặc định chọn cả 4 ngôn ngữ: bản gốc EN cũng cần xuất ra tệp HTML đã gắn ID.
            export_langs: Lang::ALL.to_vec(),
            preview_lang: Lang::SOURCE,
            view: PaneView::Code,
            sync_scroll: true,
            // API dịch online mặc định TẮT: không gửi nội dung đi đâu khi chưa được bật.
            options: ExportOptions { online_api: false, lang_suffix: true },
            theme_pref: ThemePref::System,
            toast,
            scroll_left: ScrollHandle::new(),
            scroll_right: ScrollHandle::new(),
            polling: false,
            _poll_task: None,
            view_cache: RefCell::new(None),
            _appearance: appearance,
        }
    }

    fn apply_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        let mode = match self.theme_pref {
            ThemePref::System => ThemeMode::from_appearance(window.appearance()),
            ThemePref::Light => ThemeMode::Light,
            ThemePref::Dark => ThemeMode::Dark,
        };
        cx.set_global(Theme::new(mode));
        cx.notify();
    }

    fn set_theme_pref(&mut self, pref: ThemePref, window: &mut Window, cx: &mut Context<Self>) {
        self.theme_pref = pref;
        self.apply_theme(window, cx);
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode != mode {
            self.mode = mode;
            // Chế độ Cập nhật kế thừa ID từ bản đã xuất nên cách gắn thẻ khác chế độ Tạo mới.
            self.rebuild_all(cx);
            self.reset_scroll();
            cx.notify();
        }
    }

    fn set_view(&mut self, view: PaneView, cx: &mut Context<Self>) {
        self.view = view;
        cx.notify();
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.selected != Some(ix) {
            self.selected = Some(ix);
            self.reset_scroll();
            cx.notify();
        }
    }

    /// Đưa cả 2 khung về đầu nội dung (khi đổi tệp hoặc đổi chế độ).
    fn reset_scroll(&mut self) {
        self.scroll_left = ScrollHandle::new();
        self.scroll_right = ScrollHandle::new();
    }

    /// Thêm tệp, hoặc thay tệp cùng đường dẫn; trả về vị trí của tệp.
    fn upsert(&mut self, file: HtmlDoc) -> usize {
        match self.files.iter().position(|f| f.path == file.path) {
            Some(ix) => {
                self.files[ix] = file;
                ix
            }
            None => {
                self.files.push(file);
                self.files.len() - 1
            }
        }
    }

    /// Chọn tệp và bỏ bộ lọc để tệp chắc chắn hiện trong danh sách.
    fn reveal(&mut self, ix: usize) {
        self.selected = Some(ix);
        self.filter = Filter::All;
        self.reset_scroll();
    }

    // ------------------------------------------------------------------ xử lý

    /// Chạy lại toàn bộ quy trình: tìm bản đã xuất (chế độ Cập nhật), gắn thẻ tệp nào cần,
    /// rồi dịch. Việc nào đã làm xong và còn hợp lệ thì được bỏ qua (xem `engine::pipeline`).
    fn rebuild_all(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Update {
            pipeline::refresh_olds(&mut self.olds, &self.files);
        }
        pipeline::attach_olds(&mut self.files, &self.olds);
        pipeline::retag(&mut self.files, self.mode == Mode::Update);
        self.rebuild_translations(cx);
    }

    /// Chỉ dựng lại bản dịch (đổi ngôn ngữ, bật/tắt API, bật/tắt hậu tố ID, gỡ tệp...).
    fn rebuild_translations(&mut self, cx: &mut Context<Self>) {
        self.recompute_translations();
        self.ensure_polling(cx);
    }

    fn recompute_translations(&mut self) {
        self.stats = pipeline::retranslate(
            &mut self.files,
            &mut self.translator,
            &self.export_langs,
            self.options.online_api,
            self.options.lang_suffix,
        );
        self.revision += 1;
    }

    /// Bản egui cũ nhờ thread nền gọi `request_repaint` để giao diện cập nhật khi dịch xong.
    /// GPUI không cho đánh thức từ thread ngoài, nên khi còn đoạn đang dịch dở, một tác vụ định
    /// kỳ (chạy trên luồng giao diện, không chặn) sẽ lấy kết quả từ thread nền về và dựng lại
    /// bản dịch; tự dừng khi đã dịch xong.
    fn ensure_polling(&mut self, cx: &mut Context<Self>) {
        if self.polling || !self.translator.has_pending_translations() {
            return;
        }
        self.polling = true;
        self._poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep_going = this
                    .update(cx, |app, cx| app.poll_translations(cx))
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    /// Trả về `true` nếu còn đoạn đang dịch dở (tác vụ định kỳ cần chạy tiếp).
    fn poll_translations(&mut self, cx: &mut Context<Self>) -> bool {
        let changed = self.translator.poll_background();
        if let Some(error) = self.translator.take_last_api_error() {
            self.toast = Some(Toast::error(format!("Dịch online lỗi: {error}")));
        }
        if changed {
            self.recompute_translations();
        }
        let pending = self.translator.has_pending_translations();
        if !pending {
            self.polling = false;
        }
        cx.notify();
        pending
    }

    /// Dữ liệu 2 khung của `file` ở ngôn ngữ đang xem. Dựng 1 lần rồi nhớ lại cho tới khi dữ
    /// liệu đầu vào đổi (đổi tệp / ngôn ngữ / chế độ hoặc có kết quả xử lý mới); `None` nếu
    /// tệp chưa có bản xuất của ngôn ngữ này.
    fn pair_data(&self, file: &HtmlDoc) -> Option<Rc<PairData>> {
        let lang = self.preview_lang;
        let output = file.outputs.get(&lang)?;
        let key = ViewKey { doc: file.id, revision: self.revision, mode: self.mode, lang };
        if let Some(cached) = self.view_cache.borrow().as_ref() {
            if cached.key == key {
                return Some(Rc::clone(&cached.data));
            }
        }

        // Tạo mới: bên trái là bản gốc. Cập nhật: bên trái là bản đã xuất của cùng ngôn ngữ.
        let left: Option<&str> = match self.mode {
            Mode::Create => Some(file.source.as_str()),
            Mode::Update => file.old.get(&lang).map(|old| old.content.as_str()),
        };
        let data = Rc::new(view::build_pair(&PairInput {
            update_mode: self.mode == Mode::Update,
            left,
            right: &output.html,
            right_units: &output.units,
        }));
        *self.view_cache.borrow_mut() = Some(ViewCache { key, data: Rc::clone(&data) });
        Some(data)
    }

    // ------------------------------------------------------------------ nạp tệp

    /// Hộp thoại chọn tệp của hệ điều hành.
    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                this.update(cx, |app, cx| app.ingest_paths(paths, cx)).ok();
            }
        })
        .detach();
    }

    /// Kéo thả tệp hoặc thư mục vào cửa sổ.
    fn handle_drop(&mut self, paths: &ExternalPaths, _: &mut Window, cx: &mut Context<Self>) {
        self.ingest_paths(paths.paths().to_vec(), cx);
    }

    /// Nạp các đường dẫn người dùng đưa vào: thư mục được quét đệ quy lấy `.html` / `.htm`;
    /// tệp khác bị bỏ qua. Ở chế độ Cập nhật, tệp đã là bản xuất của peaTag (tên có hậu tố
    /// ngôn ngữ và đã có `data-builder-id`) được nhận làm mốc đối chiếu thay vì thêm vào danh sách.
    fn ingest_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut found: Vec<(PathBuf, String)> = Vec::new();
        let mut skipped = 0usize;
        for path in paths {
            if path.is_dir() {
                let list = files::collect_html_files(&path);
                if list.is_empty() {
                    skipped += 1;
                }
                for file in list {
                    let label = files::dir_label(&file, Some(path.as_path()));
                    found.push((file, label));
                }
            } else if files::is_html(&path) {
                let label = files::dir_label(&path, None);
                found.push((path, label));
            } else {
                skipped += 1;
            }
        }

        let mut added = 0usize;
        let mut references = 0usize;
        let mut last = None;
        for (path, label) in found {
            if self.mode == Mode::Update {
                if let Some(old) = files::read_export(&path) {
                    self.olds.retain(|existing| existing.path != old.path);
                    self.olds.push(Arc::new(old));
                    references += 1;
                    continue;
                }
            }
            let id = self.next_doc_id;
            self.next_doc_id += 1;
            let doc = pipeline::load_doc(&path, label, id);
            last = Some(self.upsert(doc));
            added += 1;
        }

        if added + references > 0 {
            self.rebuild_all(cx);
        }
        if let Some(ix) = last {
            self.reveal(ix);
        }

        self.toast = Some(if added + references == 0 {
            Toast::info("peaTag chỉ nhận tệp .html hoặc .htm. Hãy kéo thả lại đúng loại tệp.")
        } else {
            let mut parts: Vec<String> = Vec::new();
            if added > 0 {
                parts.push(format!("Đã nạp {} tệp HTML", fmt_int(added)));
            }
            if references > 0 {
                let lead = if added > 0 { "nhận" } else { "Đã nhận" };
                parts.push(format!("{lead} {} bản đã xuất làm mốc đối chiếu", fmt_int(references)));
            }
            if skipped > 0 {
                parts.push(format!("bỏ qua {} tệp không phải HTML", fmt_int(skipped)));
            }
            Toast::success(parts.join(", "))
        });
        cx.notify();
    }

    fn clear_files(&mut self, cx: &mut Context<Self>) {
        let count = self.files.len();
        self.files.clear();
        self.olds.clear();
        self.selected = None;
        self.reset_scroll();
        self.recompute_translations();
        self.toast = Some(Toast::info(format!("Đã gỡ {} tệp khỏi danh sách", fmt_int(count))));
        cx.notify();
    }

    fn remove_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix >= self.files.len() {
            return;
        }
        let removed = self.files.remove(ix);
        self.selected = match self.selected {
            _ if self.files.is_empty() => None,
            Some(sel) if sel > ix => Some(sel - 1),
            Some(sel) if sel == ix => Some(ix.min(self.files.len() - 1)),
            other => other,
        };
        self.reset_scroll();
        self.recompute_translations();
        self.toast = Some(Toast::info(format!("Đã gỡ {}", removed.name)));
        cx.notify();
    }

    // ------------------------------------------------------------------ tuỳ chọn

    fn toggle_lang(&mut self, lang: Lang, cx: &mut Context<Self>) {
        if let Some(pos) = self.export_langs.iter().position(|l| *l == lang) {
            self.export_langs.remove(pos);
            if self.preview_lang == lang {
                if let Some(&first) = self.export_langs.first() {
                    self.preview_lang = first;
                }
            }
        } else {
            self.export_langs.push(lang);
            // Giữ thứ tự cố định EN, VI, ZH, JA.
            let chosen = self.export_langs.clone();
            self.export_langs = Lang::ALL.into_iter().filter(|l| chosen.contains(l)).collect();
            if !self.export_langs.contains(&self.preview_lang) {
                self.preview_lang = lang;
            }
        }
        self.rebuild_translations(cx);
        cx.notify();
    }

    fn toggle_online_api(&mut self, cx: &mut Context<Self>) {
        self.options.online_api = !self.options.online_api;
        self.rebuild_translations(cx);
        cx.notify();
    }

    fn toggle_lang_suffix(&mut self, cx: &mut Context<Self>) {
        self.options.lang_suffix = !self.options.lang_suffix;
        self.rebuild_translations(cx);
        cx.notify();
    }

    // ------------------------------------------------------------------ xuất

    /// Số tệp sẽ được ghi ra: tệp hợp lệ × số ngôn ngữ xuất.
    fn export_count(&self) -> usize {
        let valid = self.files.iter().filter(|f| f.status != FileStatus::Error).count();
        valid * self.export_langs.len()
    }

    /// API dịch online đang bật và còn đoạn đang dịch dở: chưa nên xuất.
    fn is_translating(&self) -> bool {
        self.options.online_api && self.translator.has_pending_translations()
    }

    /// Ghi các tệp đã xử lý ra đĩa, cạnh tệp gốc (`{tên}_{ngôn ngữ}.html`, tự thêm `_v2`, `_v3`
    /// nếu trùng tên để không ghi đè).
    fn export(&mut self, cx: &mut Context<Self>) {
        if self.export_count() == 0 || self.is_translating() {
            return;
        }
        let report = export::save_all(
            &self.files,
            &self.export_langs,
            self.options.online_api,
            self.translator.has_pending_translations(),
        );
        for id in &report.completed {
            if let Some(file) = self.files.iter_mut().find(|file| file.id == *id) {
                file.status = FileStatus::Done;
                file.updated = "Vừa xong".to_string();
            }
        }

        let saved = report.saved_paths.len();
        let langs = self.export_langs.iter().map(|l| l.code()).collect::<Vec<_>>().join(", ");
        let verb = match self.mode {
            Mode::Create => "Đã xuất",
            Mode::Update => "Đã cập nhật",
        };
        let missing = self.stats.untranslated;
        let note = if missing > 0 {
            format!(", {} đoạn chưa dịch giữ nguyên tiếng Anh", fmt_int(missing))
        } else {
            String::new()
        };
        self.toast = Some(if report.errors.is_empty() {
            Toast::success(format!("{verb} {} tệp ({langs}){note}", fmt_int(saved)))
        } else {
            Toast::error(format!(
                "{verb} {} tệp, {} lỗi: {}",
                fmt_int(saved),
                fmt_int(report.errors.len()),
                report.errors.join(" · ")
            ))
        });

        // Ở chế độ Cập nhật, bản vừa xuất trở thành mốc đối chiếu mới cho lần cập nhật sau.
        if saved > 0 && self.mode == Mode::Update {
            self.rebuild_all(cx);
        }
        cx.notify();
    }

    fn render_toast(&self, toast: &Toast, t: &Theme, cx: &Context<Self>) -> impl IntoElement {
        let (ic, color) = match toast.kind {
            ToastKind::Success => (Icon::CheckCircle, t.success),
            ToastKind::Info => (Icon::Info, t.accent_text),
            ToastKind::Error => (Icon::Alert, t.danger),
        };
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(96.))
            .max_w(px(460.))
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(12.))
            .pr(px(6.))
            .py(px(6.))
            .rounded_lg()
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface)
            .shadow_lg()
            .occlude()
            .child(icon(ic, 16., color))
            .child(div().flex_1().min_w_0().text_size(px(13.)).child(toast.message.clone()))
            .child(
                icon_button("toast-close", Icon::X, t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.toast = None;
                        cx.notify();
                    },
                )),
            )
    }
}

impl Render for PeaTagApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        let toast = self.toast.as_ref().map(|toast| self.render_toast(toast, &t, cx));

        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(t.bg)
            .text_color(t.text)
            .text_size(px(13.))
            // Kéo thả tệp vào bất kỳ đâu trong cửa sổ đều được nhận.
            .on_drop(cx.listener(Self::handle_drop))
            .child(self.render_header(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(self.render_workspace(window, cx)),
            )
            .child(self.render_footer(cx))
            .children(toast)
    }
}
