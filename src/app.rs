//! View gốc của peaTag: giữ trạng thái giao diện, nối các thao tác với lõi xử lý thật
//! (`crate::engine`) và ghép 4 khu vực chính: header, sidebar, workspace, footer.

mod footer;
mod header;
mod sidebar;
mod workspace;

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    div, prelude::*, px, ClickEvent, Context, ExternalPaths, PathPromptOptions, ScrollHandle,
    SharedString, Subscription, Window,
};

use crate::engine::export::{self, ExportReport, ExportSettings};
use crate::engine::project::{self, LoadResult, OldFile, Reprocessed};
use crate::engine::translate::Translator;
use crate::model::{Change, FileEntry, FileStatus, Lang, TrStatus};
use crate::theme::{ActiveTheme, Theme, ThemeMode, ThemePref};
use crate::ui::components::{fmt_int, icon, icon_button};
use crate::ui::icons::Icon;

/// Chế độ làm việc.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Gắn thẻ và xuất bản mới từ tệp gốc.
    Create,
    /// So tệp mới với bản đã xuất, chỉ xử lý phần thay đổi.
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
    /// Dùng API dịch online cho các đoạn không khớp từ điển.
    online_api: bool,
    /// Thêm hậu tố ngôn ngữ (`_vi`) vào `data-builder-id` khi xuất. Tên tệp xuất luôn có hậu tố
    /// (`about_vi.html`) theo quy tắc của bản egui, bất kể công tắc này.
    lang_suffix: bool,
}

/// Số đoạn theo trạng thái bản dịch, tính trên các tệp hợp lệ × ngôn ngữ đích đang chọn.
#[derive(Default)]
struct TranslationStats {
    dict: usize,
    online: usize,
    skipped: usize,
    missing: usize,
}

enum ToastKind {
    Success,
    Info,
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
}

pub struct PeaTagApp {
    mode: Mode,
    files: Vec<FileEntry>,
    selected: Option<usize>,
    filter: Filter,
    export_langs: Vec<Lang>,
    preview_lang: Lang,
    view: PaneView,
    sync_scroll: bool,
    options: ExportOptions,
    theme_pref: ThemePref,
    /// Bản đã xuất nhận ra khi thả tệp ở chế độ Cập nhật: làm tham chiếu kế thừa ID, không hiện trong danh sách.
    old_files: Vec<OldFile>,
    /// Từ điển `local_dict.json`, cache phiên và API dịch online chạy nền.
    translator: Translator,
    /// Đang có vòng hút kết quả dịch nền chạy (xem `start_translation_pump`).
    pump_running: bool,
    /// Số tác vụ nạp / gắn thẻ đang chạy nền.
    busy: usize,
    /// Tăng mỗi lần gắn thẻ lại toàn bộ, để bỏ kết quả của lượt đã lỗi thời.
    epoch: u64,
    toast: Option<Toast>,
    scroll_left: ScrollHandle,
    scroll_right: ScrollHandle,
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

        let mut translator = Translator::new();
        // Từ điển có lỗi cú pháp JSON thì báo ngay lúc khởi động (như bản egui).
        let startup_toast = translator.dict_load_warning.take().map(Toast::info);

        Self {
            mode: Mode::Create,
            files: Vec::new(),
            selected: None,
            filter: Filter::All,
            // Cả 4 ngôn ngữ: bản gốc EN cũng cần xuất ra tệp HTML đã gắn ID.
            export_langs: Lang::ALL.to_vec(),
            preview_lang: Lang::En,
            view: PaneView::Code,
            sync_scroll: true,
            // API dịch online mặc định TẮT khi mới khởi động.
            options: ExportOptions { online_api: false, lang_suffix: true },
            theme_pref: ThemePref::System,
            old_files: Vec::new(),
            translator,
            pump_running: false,
            busy: 0,
            epoch: 0,
            toast: startup_toast,
            scroll_left: ScrollHandle::new(),
            scroll_right: ScrollHandle::new(),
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
            self.reset_scroll();
            // Đổi chế độ thì ID và các thay đổi phải tính lại (Cập nhật kế thừa ID từ bản đã xuất).
            self.reprocess_all(cx);
            cx.notify();
        }
    }

    /// Bật / tắt API dịch online. Bật thì gửi các đoạn chưa dịch đi dịch nền; tắt thì các bản dịch
    /// online (nếu có) được tính là "Chưa dịch" ngay (xem `Segment::output`).
    fn set_online_api(&mut self, on: bool, cx: &mut Context<Self>) {
        self.options.online_api = on;
        if on {
            self.refresh_translations(cx);
        }
        cx.notify();
    }

    /// Tra từ điển / cache phiên cho các đoạn còn chưa có bản dịch. Nếu đang bật API thì gửi phần
    /// còn thiếu (của các ngôn ngữ xuất đã chọn) đi dịch nền và bật vòng hút kết quả.
    fn refresh_translations(&mut self, cx: &mut Context<Self>) {
        for file in &mut self.files {
            file.resolve_translations(&self.translator);
        }
        if self.options.online_api {
            for file in &self.files {
                file.queue_api_misses(&mut self.translator, &self.export_langs);
            }
            self.translator.spawn_pending_batch();
            self.start_translation_pump(cx);
        }
        cx.notify();
    }

    /// Thay cho việc hút kết quả mỗi frame của bản egui: định kỳ nhận bản dịch từ luồng nền cho tới
    /// khi không còn đoạn nào đang chờ API, rồi tự dừng.
    fn start_translation_pump(&mut self, cx: &mut Context<Self>) {
        if self.pump_running || !self.translator.has_pending_translations() {
            return;
        }
        self.pump_running = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(300)).await;
                let keep_going = this
                    .update(cx, |this, cx| this.poll_translations(cx))
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    /// Nhận bản dịch nền vừa về, áp vào các đoạn và báo lỗi API (nếu có). Trả về `true` nếu còn
    /// đoạn đang chờ API (vòng hút phải chạy tiếp).
    fn poll_translations(&mut self, cx: &mut Context<Self>) -> bool {
        let changed = self.translator.poll_background();
        if let Some(error) = self.translator.take_last_api_error() {
            self.toast = Some(Toast::info(format!("⚠ Dịch online lỗi: {error}")));
        }
        if changed {
            for file in &mut self.files {
                file.resolve_translations(&self.translator);
            }
        }
        let pending = self.translator.has_pending_translations();
        self.pump_running = pending;
        cx.notify();
        pending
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
    fn upsert(&mut self, file: FileEntry) -> usize {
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

    /// Hộp thoại chọn tệp của hệ điều hành. Thư mục thì kéo thả vào cửa sổ.
    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                this.update(cx, |this, cx| this.load_paths(paths, cx)).ok();
            }
        })
        .detach();
    }

    /// Kéo thả tệp hoặc thư mục vào cửa sổ.
    fn handle_drop(&mut self, paths: &ExternalPaths, _: &mut Window, cx: &mut Context<Self>) {
        self.load_paths(paths.paths().to_vec(), cx);
    }

    /// Nạp các đường dẫn được thả / chọn: quét thư mục, đọc và gắn thẻ ở luồng nền để giao diện không khựng.
    fn load_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let update = self.mode == Mode::Update;
        let existing_old = self.old_files.clone();
        self.busy += 1;
        self.toast = Some(Toast::info("Đang nạp tệp…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { project::load(&paths, update, &existing_old) })
                .await;
            this.update(cx, |this, cx| this.finish_load(result, update, cx)).ok();
        })
        .detach();
    }

    /// Nhận kết quả nạp từ luồng nền: đưa tệp vào danh sách và báo kết quả.
    fn finish_load(&mut self, result: LoadResult, update: bool, cx: &mut Context<Self>) {
        self.busy = self.busy.saturating_sub(1);

        let LoadResult { loaded, old_files, skipped, without_old } = result;
        let errors = loaded.iter().filter(|item| item.source.content.is_err()).count();
        let added = loaded.len();
        let references = old_files.len();

        for old in old_files {
            self.old_files.retain(|existing| existing.path != old.path);
            self.old_files.push(old);
        }

        let mut last = None;
        for item in loaded {
            last = Some(self.upsert(FileEntry::from_loaded(item)));
        }
        if let Some(ix) = last {
            self.reveal(ix);
        }

        self.toast = Some(load_toast(added, errors, skipped, references, without_old));
        self.refresh_translations(cx);

        // Có thêm bản đã xuất làm tham chiếu, hoặc chế độ đã đổi trong lúc nạp: gắn thẻ lại cho khớp.
        if references > 0 || update != (self.mode == Mode::Update) {
            self.reprocess_all(cx);
        }
        cx.notify();
    }

    /// Gắn thẻ lại mọi tệp đã nạp ở luồng nền (khi đổi chế độ, hoặc có thêm bản đã xuất).
    fn reprocess_all(&mut self, cx: &mut Context<Self>) {
        let items: Vec<(PathBuf, String)> =
            self.files.iter().filter_map(FileEntry::reprocess_input).collect();
        if items.is_empty() {
            return;
        }
        let update = self.mode == Mode::Update;
        let pool = self.old_files.clone();
        self.epoch += 1;
        let epoch = self.epoch;
        self.busy += 1;

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { project::reprocess_all(items, update, &pool) })
                .await;
            this.update(cx, |this, cx| this.finish_reprocess(result, epoch, update, cx)).ok();
        })
        .detach();
    }

    fn finish_reprocess(
        &mut self,
        result: Reprocessed,
        epoch: u64,
        update: bool,
        cx: &mut Context<Self>,
    ) {
        self.busy = self.busy.saturating_sub(1);
        if epoch != self.epoch {
            return; // đã có lượt gắn thẻ mới hơn, bỏ kết quả này
        }

        let Reprocessed { files, without_old } = result;
        for (path, processed) in files {
            if let Some(file) = self.files.iter_mut().find(|f| f.path == path) {
                file.apply(processed);
            }
        }
        if update && without_old > 0 {
            self.toast = Some(Toast::info(format!(
                "{} tệp chưa có bản đã xuất (_en) để kế thừa ID, được gắn thẻ như tệp mới",
                fmt_int(without_old)
            )));
        }
        self.refresh_translations(cx);
        cx.notify();
    }

    fn clear_files(&mut self, cx: &mut Context<Self>) {
        let count = self.files.len();
        self.files.clear();
        self.old_files.clear();
        self.epoch += 1; // bỏ kết quả gắn thẻ lại đang chạy dở (nếu có)
        self.selected = None;
        self.reset_scroll();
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
        self.toast = Some(Toast::info(format!("Đã gỡ {}", removed.name)));
        cx.notify();
    }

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
        // Ngôn ngữ vừa thêm có thể còn đoạn chưa dịch: bật API thì gửi đi dịch nền.
        self.refresh_translations(cx);
        cx.notify();
    }

    /// Số tệp sẽ được ghi ra: tệp hợp lệ × số ngôn ngữ xuất.
    fn export_count(&self) -> usize {
        let valid = self.files.iter().filter(|f| f.status != FileStatus::Error).count();
        valid * self.export_langs.len()
    }

    /// Xuất hàng loạt: với mỗi tệp hợp lệ × ngôn ngữ đã chọn, ghi `{tên}_{ngôn ngữ}.html` cạnh tệp
    /// nguồn (xem `engine::export`), không bao giờ ghi đè. Dịch HTML và ghi đĩa chạy ở luồng nền để
    /// giao diện không đơ.
    fn export(&mut self, cx: &mut Context<Self>) {
        if self.export_count() == 0 {
            return;
        }
        if self.busy > 0 {
            self.toast = Some(Toast::info("Đang xử lý tệp, hãy thử lại sau giây lát."));
            cx.notify();
            return;
        }
        // Như bản egui: chặn xuất khi API còn đang dịch dở, tránh ra tệp lẫn tiếng Anh một cách âm thầm.
        if self.options.online_api && self.translator.has_pending_translations() {
            self.toast = Some(Toast::info(
                "Còn bản dịch đang chờ API trả kết quả — đợi vài giây rồi bấm xuất lại.",
            ));
            cx.notify();
            return;
        }

        let jobs: Vec<_> = self.files.iter().filter_map(FileEntry::export_job).collect();
        let settings = ExportSettings {
            langs: self.export_langs.iter().map(|lang| lang.engine()).collect(),
            use_api: self.options.online_api,
            id_suffix: self.options.lang_suffix,
        };
        let snapshot = self.translator.snapshot();
        let update = self.mode == Mode::Update;

        self.busy += 1;
        self.toast = Some(Toast::info("Đang xuất tệp…"));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let report = cx
                .background_executor()
                .spawn(async move { export::export_all(jobs, &settings, &snapshot) })
                .await;
            this.update(cx, |this, cx| this.finish_export(report, update, cx)).ok();
        })
        .detach();
    }

    /// Nhận kết quả xuất từ luồng nền: đánh dấu các tệp đã xuất xong và báo kết quả.
    fn finish_export(&mut self, report: ExportReport, update: bool, cx: &mut Context<Self>) {
        self.busy = self.busy.saturating_sub(1);

        for file in &mut self.files {
            if report.completed.contains(&file.path) {
                file.mark_exported();
            }
        }

        let saved = report.saved_paths.len();
        self.toast = Some(if saved == 0 {
            Toast::info(format!("Không ghi được tệp nào. {}", report.error_summary()))
        } else if report.errors.is_empty() {
            let verb = if update { "Đã cập nhật" } else { "Đã xuất" };
            let langs = self.export_langs.iter().map(|l| l.code()).collect::<Vec<_>>().join(", ");
            let note = if report.untranslated > 0 {
                format!(", {} đoạn chưa dịch giữ nguyên tiếng Anh", fmt_int(report.untranslated))
            } else {
                String::new()
            };
            Toast::success(format!("{verb} {} tệp ({langs}){note}", fmt_int(saved)))
        } else {
            Toast::info(format!(
                "Đã ghi {} tệp, {} lỗi: {}",
                fmt_int(saved),
                fmt_int(report.errors.len()),
                report.error_summary()
            ))
        });
        cx.notify();
    }

    /// Đếm đoạn theo trạng thái bản dịch (bỏ qua tệp lỗi, đoạn đã xoá và ngôn ngữ gốc).
    fn translation_stats(&self) -> TranslationStats {
        let mut stats = TranslationStats::default();
        let targets: Vec<Lang> = self
            .export_langs
            .iter()
            .copied()
            .filter(|lang| *lang != Lang::SOURCE)
            .collect();
        for file in self.files.iter().filter(|f| f.status != FileStatus::Error) {
            for segment in file.segments.iter().filter(|s| s.change != Change::Removed) {
                for &lang in &targets {
                    match segment.output(lang, self.options.online_api).1 {
                        TrStatus::Dict => stats.dict += 1,
                        TrStatus::Online => stats.online += 1,
                        TrStatus::Skip => stats.skipped += 1,
                        TrStatus::Missing => stats.missing += 1,
                        TrStatus::Source => {}
                    }
                }
            }
        }
        stats
    }

    fn render_toast(&self, toast: &Toast, t: &Theme, cx: &Context<Self>) -> impl IntoElement {
        let (ic, color) = match toast.kind {
            ToastKind::Success => (Icon::CheckCircle, t.success),
            ToastKind::Info => (Icon::Info, t.accent_text),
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

/// Thông báo sau khi nạp tệp.
fn load_toast(
    added: usize,
    errors: usize,
    skipped: usize,
    references: usize,
    without_old: usize,
) -> Toast {
    if added == 0 && references == 0 {
        return Toast::info("peaTag chỉ nhận tệp .html hoặc .htm. Hãy kéo thả lại đúng loại tệp.");
    }

    let mut message = if added > 0 {
        format!("Đã nạp {} tệp HTML", fmt_int(added))
    } else {
        format!(
            "Đã nhận {} bản đã xuất làm tham chiếu. Hãy thả bản mới của tệp để cập nhật",
            fmt_int(references)
        )
    };
    if added > 0 && references > 0 {
        message.push_str(&format!(", nhận {} bản đã xuất làm tham chiếu", fmt_int(references)));
    }
    if errors > 0 {
        message.push_str(&format!(", {} tệp không đọc được", fmt_int(errors)));
    }
    if skipped > 0 {
        message.push_str(&format!(", bỏ qua {} tệp không phải HTML", fmt_int(skipped)));
    }
    if without_old > 0 {
        message.push_str(&format!(
            ". {} tệp chưa có bản đã xuất (_en) nên được gắn thẻ như tệp mới",
            fmt_int(without_old)
        ));
    }
    Toast::success(message)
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
