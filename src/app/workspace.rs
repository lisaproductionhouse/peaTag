//! Khu làm việc trung tâm: thanh công cụ và 2 khung song song để xem trước, đối chiếu.
//!
//! Dữ liệu 2 khung do `engine::view` dựng sẵn (xem `PeaTagApp::pair_data`); file này chỉ đổi
//! "vai trò màu" (`Tone`) sang màu của theme và vẽ.

use std::ops::Range;

use gpui::{
    div, prelude::*, px, transparent_black, AnyElement, ClickEvent, Context, ElementId, FontWeight,
    HighlightStyle, Hsla, ScrollHandle, SharedString, StyledText, TextStyle, Window,
};

use super::{Mode, PaneView, PeaTagApp};
use crate::engine::doc::{Change, FileStatus, HtmlDoc};
use crate::engine::view::{CodeLine, PageBlock, PaneData, Tone};
use crate::lang::Lang;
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

/// Chiều cao cố định của một dòng mã. Mọi dòng (kể cả dòng đệm và dòng trống) cao đúng bằng
/// nhau nên 2 khung luôn thẳng hàng khi cuộn đồng bộ.
const LINE_HEIGHT: f32 = 21.0;
/// Bề rộng ước lượng của một ô ký tự trong font đơn cách cỡ 12,5 (hơi dư để không bị cắt chữ
/// cuối dòng khi cuộn ngang).
const CELL_WIDTH: f32 = 7.9;
/// Phần cố định của mỗi dòng: cột số dòng (40) + cột dấu (14) + lề phải (16) + dư.
const GUTTER_WIDTH: f32 = 40.0 + 14.0 + 16.0 + 8.0;
/// Tệp ngắn hơn ngưỡng này được dựng đủ mọi dòng; tệp dài hơn chỉ dựng các dòng đang nhìn
/// thấy (cộng vùng đệm) để cuộn vẫn mượt.
const WINDOW_THRESHOLD: usize = 400;
const WINDOW_OVERSCAN: usize = 30;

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
                            button("pick-files-empty", "Chọn tệp", &t)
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
            .when_some(file.error.clone().map(SharedString::from), |el, message| {
                el.child(error_banner(message, &t))
            })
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

    fn render_toolbar(&self, ix: usize, file: &HtmlDoc, t: &Theme, cx: &Context<Self>) -> impl IntoElement {
        let (status_fg, status_bg) = status_colors(file.status, t);
        // Số thay đổi của chính cặp khung đang xem (khớp với các dấu + ~ − bên dưới).
        let counts = self.pair_data(file).map(|pair| pair.counts).unwrap_or_default();
        let show_changes = self.mode == Mode::Update
            && file.status != FileStatus::Error
            && file.old.contains_key(&self.preview_lang);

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
                .child(pill(format!("+{} thêm", counts.added), t.success, t.success_soft))
                .child(pill(format!("~{} sửa", counts.modified), t.info, t.info_soft))
                .child(pill(format!("−{} xoá", counts.removed), t.danger, t.danger_soft))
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
        file: &HtmlDoc,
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
            (Mode::Update, Side::Left) => {
                let previous = file
                    .old
                    .get(&lang)
                    .and_then(|old| old.path.file_name())
                    .map(|name| name.to_string_lossy().into_owned());
                let text = match previous {
                    Some(name) => format!("{}, {name}", lang.name()),
                    None => format!("{}, lần xuất trước", lang.name()),
                };
                ("Bản đã xuất", text.into())
            }
            (Mode::Update, Side::Right) => ("Bản cập nhật", format!("{}, ghi vào {output}", lang.name()).into()),
        };

        let blocked = match side {
            Side::Right if file.error.is_some() => Some((
                Icon::Alert,
                "Chưa xuất được tệp này",
                "Sửa lỗi nêu ở phía trên rồi nạp lại tệp để xem bản xuất.",
            )),
            Side::Left if file.error.is_some() => Some((
                Icon::Alert,
                "Chưa có nội dung để hiển thị",
                "Tệp này chưa đọc được. Sửa lỗi nêu ở phía trên rồi nạp lại tệp.",
            )),
            Side::Right if self.export_langs.is_empty() => Some((
                Icon::Globe,
                "Chưa chọn ngôn ngữ xuất",
                "Chọn EN, VI, ZH hoặc JA ở thanh dưới cùng để xem trước bản xuất.",
            )),
            Side::Left if self.mode == Mode::Update && !file.old.contains_key(&lang) => Some((
                Icon::Folder,
                "Chưa có bản đã xuất",
                "peaTag tìm các tệp {tên}_{ngôn ngữ}.html nằm cạnh tệp gốc. Hãy xuất ở chế độ Tạo mới trước, hoặc kéo thả bản đã xuất vào cửa sổ.",
            )),
            _ => None,
        };

        let pair = if blocked.is_none() || side == Side::Right {
            self.pair_data(file)
        } else {
            None
        };
        // Đoạn chưa dịch của ngôn ngữ đang xem.
        let missing = file
            .outputs
            .get(&self.preview_lang)
            .map_or(0, |output| output.missing);

        // Bên trái: nhãn ngôn ngữ cố định. Bên phải: số đoạn chưa dịch và chuyển ngôn ngữ xem trước.
        let header_right: AnyElement = match side {
            Side::Left => pill(lang.code(), t.text_muted, t.track).into_any_element(),
            Side::Right => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .when(missing > 0 && blocked.is_none(), |el| {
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

        let body: AnyElement = match (blocked, pair) {
            (Some((ic, heading, description)), _) => empty_state(ic, heading, description, t).into_any_element(),
            (None, Some(pair)) => {
                let data = match side {
                    Side::Left => &pair.left,
                    Side::Right => &pair.right,
                };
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
                    PaneView::Code => code_view(id, data, pair.widest, scroll, code_style, t),
                    PaneView::Page => page_view(id, file, data, &url, scroll, t),
                }
            }
            (None, None) => empty_state(
                Icon::Globe,
                "Chưa có bản xuất",
                "Chọn ít nhất một ngôn ngữ xuất để xem trước.",
                t,
            )
            .into_any_element(),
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

/// Vai trò màu → màu của theme hiện tại.
fn tone_color(tone: Tone, t: &Theme) -> Hsla {
    match tone {
        Tone::Punct => t.code_punct,
        Tone::Tag => t.code_tag,
        Tone::AttrName => t.code_attr,
        Tone::AttrValue => t.code_value,
        Tone::Success => t.success,
        Tone::Warning => t.warning,
        Tone::Danger => t.danger,
        Tone::AccentSoft => t.accent_soft,
        Tone::SuccessSoft => t.success_soft,
        Tone::DangerSoft => t.danger_soft,
    }
}

/// Khoảng các dòng cần dựng. Tệp ngắn dựng đủ; tệp dài chỉ dựng phần đang nhìn thấy dựa trên vị
/// trí cuộn (mọi dòng cao đúng `LINE_HEIGHT` nên suy ra được dòng nào đang ở đâu).
fn visible_lines(total: usize, scroll: &ScrollHandle) -> Range<usize> {
    if total <= WINDOW_THRESHOLD {
        return 0..total;
    }
    // Dấu của độ lệch cuộn không quan trọng nên lấy giá trị tuyệt đối.
    let scrolled = f32::from(scroll.offset().y).abs();
    let reported = f32::from(scroll.bounds().size.height);
    // Lần dựng đầu tiên chưa biết chiều cao khung: dùng giá trị rộng rãi.
    let viewport = if reported > 1.0 { reported } else { 1200.0 };
    let first = ((scrolled / LINE_HEIGHT) as usize).saturating_sub(WINDOW_OVERSCAN);
    let last = (((scrolled + viewport) / LINE_HEIGHT) as usize + WINDOW_OVERSCAN).min(total);
    first.min(total)..last
}

fn code_view(
    id: ElementId,
    data: &PaneData,
    widest: usize,
    scroll: &ScrollHandle,
    base: &TextStyle,
    t: &Theme,
) -> AnyElement {
    let total = data.lines.len();
    let range = visible_lines(total, scroll);
    let above = range.start as f32 * LINE_HEIGHT;
    let below = (total - range.end) as f32 * LINE_HEIGHT;
    // Đủ rộng để chứa dòng dài nhất: phần vượt khung được cuộn ngang.
    let content_width = px(GUTTER_WIDTH + widest as f32 * CELL_WIDTH);

    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .py(px(10.))
        .overflow_scroll()
        .track_scroll(scroll)
        .font_family(mono_font())
        .text_size(px(12.5))
        .line_height(px(LINE_HEIGHT))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_none()
                .min_w(content_width)
                .when(above > 0., |el| el.child(div().flex_none().h(px(above))))
                .children(
                    data.lines[range.clone()]
                        .iter()
                        .map(|line| code_line(line, base, t)),
                )
                .when(below > 0., |el| el.child(div().flex_none().h(px(below)))),
        )
        .into_any_element()
}

/// Nội dung một dòng kèm các vùng tô màu. `None` với dòng trống / dòng đệm.
fn styled_line(line: &CodeLine, base: &TextStyle, t: &Theme) -> Option<StyledText> {
    if line.text.is_empty() && !line.untranslated {
        return None;
    }
    let mut text = line.text.clone();
    let mut highlights: Vec<(Range<usize>, HighlightStyle)> = line
        .spans
        .iter()
        .map(|(range, style)| {
            (
                range.clone(),
                HighlightStyle {
                    color: style.fg.map(|tone| tone_color(tone, t)),
                    background_color: style.bg.map(|tone| tone_color(tone, t)),
                    ..Default::default()
                },
            )
        })
        .collect();
    if line.untranslated {
        let start = text.len();
        text.push_str("  <!-- chưa dịch -->");
        highlights.push((
            start..text.len(),
            HighlightStyle { color: Some(t.warning), ..Default::default() },
        ));
    }
    Some(StyledText::new(text).with_default_highlights(base, highlights))
}

fn code_line(line: &CodeLine, base: &TextStyle, t: &Theme) -> impl IntoElement {
    let colors = line.mark.and_then(|change| change_colors(change, t));
    let sign = match line.mark {
        Some(Change::Added) => "+",
        Some(Change::Modified) => "~",
        Some(Change::Removed) => "−",
        _ => "",
    };
    // Nền hổ phách (chưa dịch) được ưu tiên hơn nền của đánh dấu thay đổi.
    let background = if line.untranslated { Some(t.warning_soft) } else { colors.map(|(_, soft)| soft) };
    div()
        .flex()
        .flex_none()
        .h(px(LINE_HEIGHT))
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
                .children(line.number.map(|number| number.to_string())),
        )
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .text_color(colors.map(|(fg, _)| fg).unwrap_or(t.line_number))
                .child(sign),
        )
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .children(styled_line(line, base, t)),
        )
}

/// Mô phỏng trang web đã dựng, đặt trong khung trình duyệt.
fn page_view(id: ElementId, file: &HtmlDoc, data: &PaneData, url: &str, scroll: &ScrollHandle, t: &Theme) -> AnyElement {
    let title: SharedString = data
        .title
        .clone()
        .unwrap_or_else(|| file.name.clone())
        .into();
    let url = url.to_string();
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
                        .children(data.blocks.iter().map(|block| page_block(block, t))),
                ),
        )
        .into_any_element()
}

fn page_block(block: &PageBlock, t: &Theme) -> impl IntoElement {
    let text = block.text.clone();
    let content: AnyElement = match block.tag {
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
    let colors = block.mark.and_then(|change| change_colors(change, t));
    let bar = colors
        .map(|(fg, _)| fg)
        .or(block.untranslated.then_some(t.warning))
        .unwrap_or(transparent_black());
    let background = if block.untranslated { Some(t.warning_soft) } else { colors.map(|(_, soft)| soft) };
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
                            .child("Không đọc được tệp này"),
                    )
                    .child(div().text_color(t.text_muted).child(message)),
            ),
    )
}
