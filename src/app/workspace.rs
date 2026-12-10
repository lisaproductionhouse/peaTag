//! Khu làm việc trung tâm: thanh công cụ và 2 khung song song để xem trước, đối chiếu.

use std::ops::Range;

use gpui::{
    div, prelude::*, px, transparent_black, AnyElement, ClickEvent, Context, ElementId, FontWeight,
    HighlightStyle, Hsla, ScrollHandle, SharedString, StyledText, TextStyle, Window,
};

use super::{Mode, PaneView, PeaTagApp};
use crate::model::{Change, FileEntry, FileStatus, Lang, TrStatus};
use crate::theme::{mono_font, ActiveTheme, Theme};
use crate::ui::components::{
    button, change_colors, empty_state, icon, icon_button, pill, segment, segmented, status_colors,
    toggle,
};
use crate::ui::icons::Icon;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// Một dòng nội dung của khung, đã chọn theo chế độ, phía khung và ngôn ngữ.
struct Row {
    tag: &'static str,
    key: SharedString,
    text: SharedString,
    mark: Option<Change>,
    /// Chưa có bản dịch: đang tạm hiển thị văn bản gốc tiếng Anh.
    untranslated: bool,
}

impl PeaTagApp {
    pub(super) fn render_workspace(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let t = *cx.theme();
        let Some((ix, file)) = self.selected.and_then(|ix| self.files.get(ix).map(|file| (ix, file))) else {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    empty_state(
                        Icon::Upload,
                        "Chưa có tệp để xem trước",
                        "Kéo thả tệp .html vào cửa sổ hoặc bấm Chọn tệp ở phía trên. Bản gốc và bản xuất sẽ hiện song song tại đây.",
                        &t,
                    )
                    .child(
                        div().pt(px(8.)).child(
                            button("empty-pick-files", "Chọn tệp", &t)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
                        ),
                    ),
                )
                .into_any_element();
        };

        // Kiểu chữ mặc định của khung mã: font đơn cách, màu chữ chính.
        let mut code_style = window.text_style();
        code_style.font_family = mono_font().into();
        code_style.color = t.text;

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(self.render_toolbar(ix, file, &t, cx))
            .when_some(file.error.clone(), |el, message| el.child(error_banner(message, &t)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(12.))
                    .px(px(16.))
                    .pb(px(16.))
                    .child(self.render_pane(file, Side::Left, &code_style, &t, cx))
                    .child(self.render_pane(file, Side::Right, &code_style, &t, cx)),
            )
            .into_any_element()
    }

    fn render_toolbar(&self, ix: usize, file: &FileEntry, t: &Theme, cx: &Context<Self>) -> impl IntoElement {
        let (status_fg, status_bg) = status_colors(file.status, t);
        let (added, modified, removed) = file.change_counts();
        let show_changes = self.mode == Mode::Update && file.status != FileStatus::Error;

        let title = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(8.))
            .when(!file.dir.is_empty(), |el| {
                el.child(div().flex_none().text_color(t.text_subtle).child(file.dir.clone()))
                    .child(icon(Icon::ChevronRight, 13., t.text_subtle))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(file.name.clone()),
            )
            .child(pill(file.status.long_label(), status_fg, status_bg))
            .child(div().flex_none().text_size(px(12.)).text_color(t.text_subtle).child(file.updated.clone()));

        let changes = show_changes.then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(6.))
                .child(pill(format!("+{added} thêm"), t.success, t.success_soft))
                .child(pill(format!("~{modified} sửa"), t.info, t.info_soft))
                .child(pill(format!("−{removed} xoá"), t.danger, t.danger_soft))
        });

        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .child(
                toggle("sync-scroll", "Cuộn đồng bộ", self.sync_scroll, t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.sync_scroll = !this.sync_scroll;
                        cx.notify();
                    },
                )),
            )
            .child(
                segmented(t)
                    .child(
                        segment("view-code", Some("Mã HTML".into()), Some(Icon::Code), self.view == PaneView::Code, t)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_view(PaneView::Code, cx))),
                    )
                    .child(
                        segment("view-page", Some("Xem trang".into()), Some(Icon::Eye), self.view == PaneView::Page, t)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_view(PaneView::Page, cx))),
                    ),
            )
            .child(
                icon_button("remove-file", Icon::X, t)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_file(ix, cx))),
            );

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(56.))
            .px(px(16.))
            .child(title)
            .children(changes)
            .child(controls)
    }

    fn render_pane(
        &self,
        file: &FileEntry,
        side: Side,
        code_style: &TextStyle,
        t: &Theme,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let lang = match (self.mode, side) {
            (Mode::Create, Side::Left) => Lang::SOURCE,
            _ => self.preview_lang,
        };
        let output = file.output_path(lang);
        let (title, subtitle): (&'static str, SharedString) = match (self.mode, side) {
            (Mode::Create, Side::Left) => ("Bản gốc", format!("{}, chưa gắn thẻ", lang.name()).into()),
            (Mode::Create, Side::Right) => ("Bản xuất", format!("{}, xuất ra {output}", lang.name()).into()),
            (Mode::Update, Side::Left) => ("Bản đã xuất", format!("{}, lần xuất trước", lang.name()).into()),
            (Mode::Update, Side::Right) => ("Bản cập nhật", format!("{}, ghi vào {output}", lang.name()).into()),
        };

        let blocked = match side {
            Side::Right if file.status == FileStatus::Error => Some((
                Icon::Alert,
                "Chưa xuất được tệp này",
                "Sửa lỗi nêu ở phía trên rồi nạp lại tệp để xem bản xuất.",
            )),
            Side::Right if self.export_langs.is_empty() => Some((
                Icon::Globe,
                "Chưa chọn ngôn ngữ xuất",
                "Chọn EN, VI, ZH hoặc JA ở thanh dưới cùng để xem trước bản xuất.",
            )),
            _ => None,
        };

        let rows = blocked
            .is_none()
            .then(|| build_rows(file, self.mode, side, lang, self.options.online_api, self.options.lang_suffix));
        let missing = rows
            .as_ref()
            .map_or(0, |rows| rows.iter().filter(|row| row.untranslated).count());

        // Bên trái: nhãn ngôn ngữ cố định. Bên phải: số đoạn chưa dịch và chuyển ngôn ngữ xem trước.
        let header_right: AnyElement = match side {
            Side::Left => pill(lang.code(), t.text_muted, t.track).into_any_element(),
            Side::Right => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .when(missing > 0, |el| {
                    el.child(pill(format!("{missing} chưa dịch"), t.warning, t.warning_soft))
                })
                .when(!self.export_langs.is_empty(), |el| {
                    el.child(segmented(t).children(self.export_langs.iter().map(|&tab| {
                        segment(("preview-lang", tab as usize), Some(tab.code().into()), None, tab == lang, t)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.preview_lang = tab;
                                cx.notify();
                            }))
                    })))
                })
                .into_any_element(),
        };

        let body: AnyElement = match (blocked, rows) {
            (Some((ic, heading, description)), _) => empty_state(ic, heading, description, t).into_any_element(),
            (None, rows) => {
                let rows = rows.unwrap_or_default();
                let keyed = !(self.mode == Mode::Create && side == Side::Left);
                // Cuộn đồng bộ: cả 2 khung dùng chung một ScrollHandle.
                let scroll = match side {
                    Side::Right if !self.sync_scroll => &self.scroll_right,
                    _ => &self.scroll_left,
                };
                let id = ElementId::from(("pane-body", side as usize));
                // Khung gốc của chế độ Tạo mới mở tệp nguồn; các khung còn lại mở tệp đã xuất.
                let url = if self.mode == Mode::Create && side == Side::Left {
                    file.rel_path()
                } else {
                    output
                };
                match self.view {
                    PaneView::Code => code_view(id, &rows, lang, keyed, scroll, code_style, t),
                    PaneView::Page => page_view(id, file, &rows, &url, scroll, t),
                }
            }
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .rounded_lg()
            .border_1()
            .border_color(t.border)
            .bg(t.surface)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .h(px(52.))
                    .px(px(14.))
                    .border_b_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(1.))
                            .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child(title))
                            .child(div().truncate().text_size(px(11.5)).text_color(t.text_subtle).child(subtitle)),
                    )
                    .child(header_right),
            )
            .child(body)
    }
}

fn marked(change: Change) -> Option<Change> {
    (change != Change::Same).then_some(change)
}

/// Chọn nội dung cho từng khung:
/// - Tạo mới: trái là bản gốc tiếng Anh, phải là bản xuất theo ngôn ngữ xem trước.
/// - Cập nhật: trái là bản đã xuất (đánh dấu đoạn sửa/xoá), phải là bản mới (đánh dấu đoạn thêm/sửa).
///
/// Ở khung phải, đoạn chưa có bản dịch được gắn cờ `untranslated`.
fn build_rows(
    file: &FileEntry,
    mode: Mode,
    side: Side,
    lang: Lang,
    online_api: bool,
    id_suffix: bool,
) -> Vec<Row> {
    file.segments
        .iter()
        .filter_map(|seg| {
            let (text, mark, untranslated) = match (mode, side, seg.change) {
                (Mode::Create, _, Change::Removed) => return None,
                (Mode::Create, Side::Left, _) => (seg.source(), None, false),
                (Mode::Update, Side::Left, Change::Added) => return None,
                (Mode::Update, Side::Left, change) => (seg.prev_text(lang, online_api), marked(change), false),
                (Mode::Update, Side::Right, Change::Removed) => return None,
                (mode, Side::Right, change) => {
                    let (text, status) = seg.output(lang, online_api);
                    let mark = if mode == Mode::Update { marked(change) } else { None };
                    (text, mark, status == TrStatus::Missing)
                }
            };
            Some(Row { tag: seg.tag, key: seg.key_for(lang, id_suffix), text, mark, untranslated })
        })
        .collect()
}

/// Chuỗi mã kèm các vùng tô màu cú pháp.
struct CodeText {
    text: String,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
}

impl CodeText {
    fn new() -> Self {
        Self { text: String::new(), highlights: Vec::new() }
    }

    fn push(&mut self, s: &str, color: Option<Hsla>, background: Option<Hsla>) -> &mut Self {
        let start = self.text.len();
        self.text.push_str(s);
        if color.is_some() || background.is_some() {
            let style = HighlightStyle { color, background_color: background, ..Default::default() };
            self.highlights.push((start..self.text.len(), style));
        }
        self
    }

    fn build(self, base: &TextStyle) -> StyledText {
        StyledText::new(self.text).with_default_highlights(base, self.highlights)
    }
}

fn html_root(lang: Lang, open: bool, t: &Theme) -> CodeText {
    let mut code = CodeText::new();
    if open {
        code.push("<", Some(t.code_punct), None)
            .push("html", Some(t.code_tag), None)
            .push(" ", None, None)
            .push("lang", Some(t.code_attr), None)
            .push("=\"", Some(t.code_punct), None)
            .push(lang.tag(), Some(t.code_value), None)
            .push("\">", Some(t.code_punct), None);
    } else {
        code.push("</", Some(t.code_punct), None)
            .push("html", Some(t.code_tag), None)
            .push(">", Some(t.code_punct), None);
    }
    code
}

/// Một phần tử HTML; thuộc tính data-builder-id do peaTag gắn được tô nền màu nhấn.
fn html_element(row: &Row, keyed: bool, t: &Theme) -> CodeText {
    let mut code = CodeText::new();
    code.push("<", Some(t.code_punct), None).push(row.tag, Some(t.code_tag), None);
    if keyed {
        let mark = Some(t.accent_soft);
        code.push(" ", None, None)
            .push("data-builder-id", Some(t.code_attr), mark)
            .push("=\"", Some(t.code_punct), mark)
            .push(&row.key, Some(t.code_value), mark)
            .push("\"", Some(t.code_punct), mark);
    }
    code.push(">", Some(t.code_punct), None)
        .push(&row.text, None, None)
        .push("</", Some(t.code_punct), None)
        .push(row.tag, Some(t.code_tag), None)
        .push(">", Some(t.code_punct), None);
    if row.untranslated {
        code.push("  <!-- chưa dịch -->", Some(t.warning), None);
    }
    code
}

fn code_view(
    id: ElementId,
    rows: &[Row],
    lang: Lang,
    keyed: bool,
    scroll: &ScrollHandle,
    base: &TextStyle,
    t: &Theme,
) -> AnyElement {
    let last = rows.len() + 2;
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .py(px(10.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .font_family(mono_font())
        .text_size(px(12.5))
        .line_height(px(21.))
        .child(code_line(1, None, false, 0., html_root(lang, true, t).build(base), t))
        .children(rows.iter().enumerate().map(|(i, row)| {
            code_line(i + 2, row.mark, row.untranslated, 18., html_element(row, keyed, t).build(base), t)
        }))
        .child(code_line(last, None, false, 0., html_root(lang, false, t).build(base), t))
        .into_any_element()
}

fn code_line(
    number: usize,
    mark: Option<Change>,
    untranslated: bool,
    indent: f32,
    content: StyledText,
    t: &Theme,
) -> impl IntoElement {
    let colors = mark.and_then(|change| change_colors(change, t));
    let sign = match mark {
        Some(Change::Added) => "+",
        Some(Change::Modified) => "~",
        Some(Change::Removed) => "−",
        _ => "",
    };
    // Nền hổ phách (chưa dịch) được ưu tiên hơn nền của đánh dấu thay đổi.
    let background = if untranslated { Some(t.warning_soft) } else { colors.map(|(_, soft)| soft) };
    div()
        .flex()
        .flex_none()
        .pr(px(16.))
        .when_some(background, |el, color| el.bg(color))
        .child(
            div()
                .flex()
                .flex_none()
                .justify_end()
                .w(px(40.))
                .pr(px(10.))
                .text_color(t.line_number)
                .child(number.to_string()),
        )
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .text_color(colors.map(|(fg, _)| fg).unwrap_or(t.line_number))
                .child(sign),
        )
        .child(div().flex_1().min_w_0().pl(px(indent)).child(content))
}

/// Mô phỏng trang web đã dựng, đặt trong khung trình duyệt.
fn page_view(id: ElementId, file: &FileEntry, rows: &[Row], url: &str, scroll: &ScrollHandle, t: &Theme) -> AnyElement {
    let title = rows
        .iter()
        .find(|row| row.tag == "title")
        .map(|row| row.text.clone())
        .unwrap_or_else(|| file.name.clone());
    let url = format!("pea.studio/{url}");
    let dot = || div().size(px(8.)).rounded_full().bg(t.border_strong);

    let chrome = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .px(px(12.))
        .py(px(9.))
        .bg(t.page_chrome)
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(div().flex().flex_none().gap(px(6.)).child(dot()).child(dot()).child(dot()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_muted)
                        .child(title),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .h(px(26.))
                .px(px(10.))
                .rounded_md()
                .bg(t.placeholder)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.5))
                        .text_color(t.text_subtle)
                        .child(url),
                ),
        );

    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .p(px(12.))
        .overflow_y_scroll()
        .track_scroll(scroll)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .overflow_hidden()
                .rounded_md()
                .border_1()
                .border_color(t.border)
                .bg(t.page)
                .child(chrome)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .px(px(12.))
                        .py(px(16.))
                        .children(rows.iter().filter(|row| row.tag != "title").map(|row| page_block(row, t))),
                ),
        )
        .into_any_element()
}

fn page_block(row: &Row, t: &Theme) -> impl IntoElement {
    let text = row.text.clone();
    let content: AnyElement = match row.tag {
        "h1" => div()
            .text_size(px(22.))
            .line_height(px(29.))
            .font_weight(FontWeight::BOLD)
            .child(text)
            .into_any_element(),
        "h2" => div()
            .pt(px(6.))
            .text_size(px(17.))
            .line_height(px(24.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
            .into_any_element(),
        "h3" => div()
            .pt(px(4.))
            .text_size(px(14.5))
            .line_height(px(21.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
            .into_any_element(),
        "li" => div()
            .flex()
            .gap(px(10.))
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(t.text_muted)
            .child(div().flex_none().mt(px(8.)).size(px(5.)).rounded_full().bg(t.accent))
            .child(div().flex_1().min_w_0().child(text))
            .into_any_element(),
        "button" => div()
            .flex()
            .pt(px(4.))
            .child(
                div()
                    .px(px(14.))
                    .py(px(7.))
                    .rounded_md()
                    .bg(t.accent)
                    .text_color(t.accent_fg)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(text),
            )
            .into_any_element(),
        "a" => div()
            .text_size(px(13.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.accent_text)
            .child(text)
            .into_any_element(),
        "small" => div().text_size(px(12.)).text_color(t.text_subtle).child(text).into_any_element(),
        "label" => div()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_muted)
            .child(text)
            .into_any_element(),
        _ => div()
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(t.text_muted)
            .child(text)
            .into_any_element(),
    };

    // Vạch màu bên trái: đoạn thêm / sửa / xoá, hoặc hổ phách nếu chưa dịch. Nền hổ phách được ưu tiên.
    let colors = row.mark.and_then(|change| change_colors(change, t));
    let bar = colors
        .map(|(fg, _)| fg)
        .or(row.untranslated.then_some(t.warning))
        .unwrap_or(transparent_black());
    let background = if row.untranslated { Some(t.warning_soft) } else { colors.map(|(_, soft)| soft) };
    div()
        .flex()
        .flex_none()
        .gap(px(10.))
        .px(px(8.))
        .py(px(5.))
        .rounded_md()
        .when_some(background, |el, color| el.bg(color))
        .child(div().flex_none().w(px(3.)).rounded_full().bg(bar))
        .child(div().flex_1().min_w_0().child(content))
}

fn error_banner(message: SharedString, t: &Theme) -> impl IntoElement {
    div().flex_none().px(px(16.)).pb(px(12.)).child(
        div()
            .flex()
            .items_start()
            .gap(px(10.))
            .px(px(12.))
            .py(px(10.))
            .rounded_lg()
            .bg(t.danger_soft)
            .child(icon(Icon::Alert, 16., t.danger))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.danger)
                            .child("Không phân tích được tệp này"),
                    )
                    .child(div().text_color(t.text_muted).child(message)),
            ),
    )
}
