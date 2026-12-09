//! View gốc của peaTag: giữ trạng thái giao diện, các thao tác (giả lập)
//! và ghép 4 khu vực chính: header, sidebar, workspace, footer.

mod footer;
mod header;
mod sidebar;
mod workspace;

use gpui::{
    div, prelude::*, px, ClickEvent, Context, ExternalPaths, ScrollHandle, SharedString,
    Subscription, Window,
};

use crate::mock::{self, Change, FileStatus, Lang, MockFile, TrStatus};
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
    /// Đặt tên tệp xuất theo hậu tố (`about.vi.html`) thay vì thư mục ngôn ngữ (`vi/about.html`).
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
    files: Vec<MockFile>,
    selected: Option<usize>,
    filter: Filter,
    export_langs: Vec<Lang>,
    preview_lang: Lang,
    view: PaneView,
    sync_scroll: bool,
    options: ExportOptions,
    theme_pref: ThemePref,
    samples_added: usize,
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

        Self {
            mode: Mode::Create,
            files: mock::sample_files(),
            selected: Some(0),
            filter: Filter::All,
            export_langs: vec![Lang::Vi, Lang::Zh, Lang::Ja],
            preview_lang: Lang::Vi,
            view: PaneView::Code,
            sync_scroll: true,
            options: ExportOptions { online_api: true, lang_suffix: true },
            theme_pref: ThemePref::System,
            samples_added: 0,
            toast: None,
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
    fn upsert(&mut self, file: MockFile) -> usize {
        let path = file.rel_path();
        match self.files.iter().position(|f| f.rel_path() == path) {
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

    /// Giả lập hộp thoại chọn tệp: thêm 2 tệp mẫu.
    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let mut last = 0;
        for _ in 0..2 {
            last = self.upsert(mock::extra_sample(self.samples_added));
            self.samples_added += 1;
        }
        self.reveal(last);
        self.toast = Some(Toast::success("Đã nạp 2 tệp mẫu"));
        cx.notify();
    }

    /// Kéo thả tệp thật: chỉ lấy tên tệp, nội dung vẫn là dữ liệu giả lập.
    fn handle_drop(&mut self, paths: &ExternalPaths, _: &mut Window, cx: &mut Context<Self>) {
        let mut added: usize = 0;
        let mut skipped: usize = 0;
        let mut last = None;
        for path in paths.paths() {
            let is_html = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"));
            let name = path.file_name().map(|name| name.to_string_lossy().into_owned());
            match (is_html, name) {
                (true, Some(name)) => {
                    let dir = path
                        .parent()
                        .and_then(|parent| parent.file_name())
                        .map(|dir| dir.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    last = Some(self.upsert(mock::from_dropped(name, dir)));
                    added += 1;
                }
                _ => skipped += 1,
            }
        }
        if let Some(ix) = last {
            self.reveal(ix);
        }
        self.toast = Some(match (added, skipped) {
            (0, _) => Toast::info("peaTag chỉ nhận tệp .html hoặc .htm. Hãy kéo thả lại đúng loại tệp."),
            (_, 0) => Toast::success(format!("Đã nạp {} tệp HTML", fmt_int(added))),
            _ => Toast::success(format!(
                "Đã nạp {} tệp HTML, bỏ qua {} tệp không phải HTML",
                fmt_int(added),
                fmt_int(skipped)
            )),
        });
        cx.notify();
    }

    fn load_samples(&mut self, cx: &mut Context<Self>) {
        self.files = mock::sample_files();
        self.reveal(0);
        self.toast = Some(Toast::success(format!("Đã nạp {} tệp mẫu", self.files.len())));
        cx.notify();
    }

    fn clear_files(&mut self, cx: &mut Context<Self>) {
        let count = self.files.len();
        self.files.clear();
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
            // Giữ thứ tự cố định VI, EN, CN.
            let chosen = self.export_langs.clone();
            self.export_langs = Lang::ALL.into_iter().filter(|l| chosen.contains(l)).collect();
            if !self.export_langs.contains(&self.preview_lang) {
                self.preview_lang = lang;
            }
        }
        cx.notify();
    }

    /// Số tệp sẽ được ghi ra: tệp hợp lệ × số ngôn ngữ xuất.
    fn export_count(&self) -> usize {
        let valid = self.files.iter().filter(|f| f.status != FileStatus::Error).count();
        valid * self.export_langs.len()
    }

    /// Giả lập thao tác xuất: đánh dấu các tệp hợp lệ là đã xuất.
    fn export(&mut self, cx: &mut Context<Self>) {
        let count = self.export_count();
        if count == 0 {
            return;
        }
        for file in self.files.iter_mut().filter(|f| f.status != FileStatus::Error) {
            file.status = FileStatus::Done;
            file.updated = "Vừa xong".into();
        }
        let langs = self.export_langs.iter().map(|l| l.code()).collect::<Vec<_>>().join(", ");
        let verb = match self.mode {
            Mode::Create => "Đã xuất",
            Mode::Update => "Đã cập nhật",
        };
        let missing = self.translation_stats().missing;
        let note = if missing > 0 {
            format!(", {} đoạn chưa dịch giữ nguyên tiếng Anh", fmt_int(missing))
        } else {
            String::new()
        };
        self.toast = Some(Toast::success(format!(
            "{verb} {} tệp ({langs}){note}",
            fmt_int(count)
        )));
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
