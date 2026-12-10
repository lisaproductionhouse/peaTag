//! Thanh trên cùng: thương hiệu, chọn chế độ làm việc (Tạo mới / Cập nhật),
//! vùng nạp tệp và chọn giao diện sáng/tối.

use gpui::{div, prelude::*, px, ClickEvent, Context, ExternalPaths, FontWeight};

use super::{Mode, PeaTagApp};
use crate::theme::{ActiveTheme, ThemePref};
use crate::ui::components::{button, icon, segment, segmented};
use crate::ui::icons::Icon;

impl PeaTagApp {
    pub(super) fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        let (drop_border, drop_bg) = (t.accent, t.accent_soft);

        let brand = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded_lg()
                    .bg(t.accent)
                    .child(icon(Icon::Tag, 16., t.accent_fg)),
            )
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("peaTag"));

        let modes = segmented(&t)
            .child(
                segment("mode-create", Some("Tạo mới".into()), Some(Icon::Plus), self.mode == Mode::Create, &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_mode(Mode::Create, cx))),
            )
            .child(
                segment("mode-update", Some("Cập nhật".into()), Some(Icon::Refresh), self.mode == Mode::Update, &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.set_mode(Mode::Update, cx))),
            );

        let (title, hint) = match self.mode {
            Mode::Create => (
                "Kéo thả tệp .html cần gắn thẻ vào đây",
                "peaTag gắn data-builder-id và data-editable cho từng phần tử của tệp",
            ),
            Mode::Update => (
                "Kéo thả bản .html mới vào đây",
                "peaTag đối chiếu với bản đã xuất cạnh tệp và kế thừa ID cũ",
            ),
        };

        let drop_zone = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(12.))
            .h(px(46.))
            .px(px(8.))
            .rounded_lg()
            .border_1()
            .border_color(t.border_strong)
            .bg(t.surface)
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(drop_border).bg(drop_bg))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .rounded_md()
                    .bg(t.accent_soft)
                    .child(icon(Icon::Upload, 16., t.accent_text)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(title))
                    .child(div().truncate().text_size(px(11.5)).text_color(t.text_subtle).child(hint)),
            )
            .child(
                button("pick-files", "Chọn tệp", &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pick_files(cx))),
            );

        let theme_switch = segmented(&t)
            .child(
                segment("theme-system", None, Some(Icon::Monitor), self.theme_pref == ThemePref::System, &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.set_theme_pref(ThemePref::System, window, cx)
                    })),
            )
            .child(
                segment("theme-light", None, Some(Icon::Sun), self.theme_pref == ThemePref::Light, &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.set_theme_pref(ThemePref::Light, window, cx)
                    })),
            )
            .child(
                segment("theme-dark", None, Some(Icon::Moon), self.theme_pref == ThemePref::Dark, &t)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.set_theme_pref(ThemePref::Dark, window, cx)
                    })),
            );

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .h(px(64.))
            .px(px(16.))
            .bg(t.sidebar)
            .border_b_1()
            .border_color(t.border)
            .child(brand)
            .child(modes)
            .child(drop_zone)
            .child(theme_switch)
    }
}
