//! Thanh điều khiển dưới cùng: ngôn ngữ xuất, tùy chọn, bảng thống kê và nút hành động chính.

use gpui::{div, prelude::*, px, ClickEvent, Context, FontWeight, SharedString};

use super::{Mode, PeaTagApp};
use crate::mock::Lang;
use crate::theme::{ActiveTheme, Theme};
use crate::ui::components::{fmt_int, icon, toggle};
use crate::ui::icons::Icon;

impl PeaTagApp {
    pub(super) fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        let hover_bg = t.hover;

        // Ngôn ngữ xuất: chọn được nhiều ngôn ngữ cùng lúc.
        let langs = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .children(Lang::ALL.iter().map(|&lang| {
                let on = self.export_langs.contains(&lang);
                div()
                    .id(("export-lang", lang as usize))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .h(px(28.))
                    .px(px(10.))
                    .rounded_md()
                    .border_1()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .when(on, |el| {
                        el.bg(t.accent_soft)
                            .border_color(t.accent_border)
                            .text_color(t.accent_text)
                            .child(icon(Icon::CheckCircle, 13., t.accent_text))
                    })
                    .when(!on, |el| {
                        el.border_color(t.border_strong)
                            .text_color(t.text_muted)
                            .hover(move |style| style.bg(hover_bg))
                    })
                    .child(lang.code())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_lang(lang, cx)))
            }));

        let options = div()
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                toggle("opt-keep-format", "Giữ định dạng", self.options.keep_format, &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.options.keep_format = !this.options.keep_format;
                        cx.notify();
                    },
                )),
            )
            .child(
                toggle("opt-skip-code", "Bỏ qua script/style", self.options.skip_code, &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.options.skip_code = !this.options.skip_code;
                        cx.notify();
                    },
                )),
            )
            .child(
                toggle("opt-backup", "Sao lưu tệp cũ", self.options.backup, &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.options.backup = !this.options.backup;
                        cx.notify();
                    },
                )),
            );

        // Bảng thống kê 2×2.
        let tags: usize = self.files.iter().map(|f| f.tags).sum();
        let strings: usize = self.files.iter().map(|f| f.strings).sum();
        let output = self.export_count();
        let (last_label, last_value) = match self.mode {
            Mode::Create => ("Tệp sẽ xuất", fmt_int(output)),
            Mode::Update => {
                let changes = self
                    .files
                    .iter()
                    .map(|f| {
                        let (added, modified, removed) = f.change_counts();
                        added + modified + removed
                    })
                    .sum::<usize>();
                ("Thay đổi", fmt_int(changes))
            }
        };
        let stats = div()
            .flex()
            .gap(px(18.))
            .text_size(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(stat("Tệp đã nạp", fmt_int(self.files.len()), &t))
                    .child(stat("Thẻ HTML", fmt_int(tags), &t)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(stat("Chuỗi văn bản", fmt_int(strings), &t))
                    .child(stat(last_label, last_value, &t)),
            );

        // Nút hành động chính, kèm lý do khi chưa bấm được.
        let reason = if self.files.is_empty() {
            Some("Nạp ít nhất một tệp .html")
        } else if self.export_langs.is_empty() {
            Some("Chọn ít nhất một ngôn ngữ xuất")
        } else if output == 0 {
            Some("Sửa các tệp lỗi trước khi xuất")
        } else {
            None
        };
        let enabled = reason.is_none();
        let verb = match self.mode {
            Mode::Create => "Xuất",
            Mode::Update => "Cập nhật",
        };
        let label: SharedString = if enabled {
            format!("{verb} {} tệp", fmt_int(output)).into()
        } else {
            format!("{verb} tệp").into()
        };
        let fg = if enabled { t.accent_fg } else { t.text_subtle };
        let accent_hover = t.accent_hover;

        let action = div()
            .flex()
            .flex_col()
            .flex_none()
            .items_end()
            .gap(px(4.))
            .children(reason.map(|text| div().text_size(px(11.5)).text_color(t.text_subtle).child(text)))
            .child(
                div()
                    .id("run-export")
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(42.))
                    .pl(px(7.))
                    .pr(px(18.))
                    .rounded_lg()
                    .bg(if enabled { t.accent } else { t.track })
                    .text_color(fg)
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(enabled, |el| {
                        el.cursor_pointer()
                            .shadow_md()
                            .hover(move |style| style.bg(accent_hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.export(cx)))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded_md()
                            .bg(if enabled { t.accent_fg_soft } else { t.hover })
                            .child(icon(Icon::Play, 12., fg)),
                    )
                    .child(label),
            );

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(80.))
            .px(px(16.))
            .bg(t.sidebar)
            .border_t_1()
            .border_color(t.border)
            .child(group("Ngôn ngữ xuất", langs, &t))
            .child(divider(&t))
            .child(group("Tùy chọn", options, &t))
            .child(divider(&t))
            .child(group("Thống kê", stats, &t))
            .child(div().flex_1())
            .child(action)
    }
}

fn group(caption: &'static str, content: impl IntoElement, t: &Theme) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(8.))
        .child(div().text_size(px(11.5)).text_color(t.text_subtle).child(caption))
        .child(content)
}

fn divider(t: &Theme) -> impl IntoElement {
    div().flex_none().w(px(1.)).h(px(44.)).bg(t.border)
}

fn stat(label: &'static str, value: String, t: &Theme) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .w(px(124.))
        .child(div().text_color(t.text_muted).child(label))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
}
