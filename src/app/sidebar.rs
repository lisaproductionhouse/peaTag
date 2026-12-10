//! Thanh bên: danh sách tệp đã nạp, lọc theo trạng thái.

use gpui::{div, prelude::*, px, AnyElement, ClickEvent, Context, ExternalPaths, FontWeight, SharedString};

use super::{Filter, Mode, PeaTagApp};
use crate::engine::doc::FileStatus;
use crate::theme::{ActiveTheme, Theme};
use crate::ui::components::{empty_state, fmt_int, fmt_kb, icon, icon_button, pill, status_colors};
use crate::ui::icons::Icon;

impl PeaTagApp {
    pub(super) fn render_sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = *cx.theme();
        let (hover_bg, drop_bg) = (t.hover, t.accent_soft);
        let count = |status: FileStatus| self.files.iter().filter(|f| f.status == status).count();
        let filters = [
            (Filter::All, "Tất cả", self.files.len()),
            (Filter::Pending, "Chờ", count(FileStatus::Pending)),
            (Filter::Done, "Xong", count(FileStatus::Done)),
            (Filter::Error, "Lỗi", count(FileStatus::Error)),
        ];

        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(px(48.))
            .pl(px(16.))
            .pr(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).child("Tệp đã nạp"))
                    .child(pill(fmt_int(self.files.len()), t.text_muted, t.track)),
            )
            .when(!self.files.is_empty(), |el| {
                el.child(
                    icon_button("clear-files", Icon::Trash, &t)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_files(cx))),
                )
            });

        let tabs = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .px(px(10.))
            .pb(px(8.))
            .children(filters.into_iter().map(|(filter, label, n)| {
                let active = self.filter == filter;
                div()
                    .id(("filter", filter as usize))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .h(px(26.))
                    .px(px(8.))
                    .rounded_md()
                    .text_size(px(12.))
                    .cursor_pointer()
                    .text_color(if active { t.text } else { t.text_muted })
                    .when(active, |el| el.bg(t.track).font_weight(FontWeight::MEDIUM))
                    .when(!active, |el| el.hover(move |style| style.bg(hover_bg)))
                    .child(label)
                    .child(div().text_color(t.text_subtle).child(n.to_string()))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.filter = filter;
                        cx.notify();
                    }))
            }));

        let visible: Vec<usize> = self
            .files
            .iter()
            .enumerate()
            .filter(|(_, file)| self.filter.matches(file.status))
            .map(|(ix, _)| ix)
            .collect();

        let body: AnyElement = if self.files.is_empty() {
            empty_state(
                Icon::Folder,
                "Chưa có tệp nào",
                "Kéo thả tệp .html vào cửa sổ hoặc bấm Chọn tệp ở phía trên.",
                &t,
            )
            .into_any_element()
        } else if visible.is_empty() {
            empty_state(Icon::FileCode, "Không có tệp phù hợp", "Chọn bộ lọc khác để xem các tệp còn lại.", &t)
                .into_any_element()
        } else {
            div()
                .id("file-list")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(2.))
                .px(px(8.))
                .pb(px(12.))
                .overflow_y_scroll()
                .children(visible.into_iter().map(|ix| self.render_file_item(ix, &t, cx)))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(272.))
            .h_full()
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(drop_bg))
            .child(header)
            .child(tabs)
            .child(body)
    }

    fn render_file_item(&self, ix: usize, t: &Theme, cx: &Context<Self>) -> impl IntoElement {
        let file = &self.files[ix];
        let selected = self.selected == Some(ix);
        let hover_bg = t.hover;
        let dir: SharedString = if file.dir.is_empty() {
            "Thư mục gốc".into()
        } else {
            format!("{}/", file.dir).into()
        };

        // Chế độ Cập nhật: hiện số thay đổi; Tạo mới: hiện trạng thái tệp.
        let trailing: AnyElement = if self.mode == Mode::Update && file.status != FileStatus::Error {
            match file.summary {
                // Chưa có bản đã xuất nào để so: tệp mới hoàn toàn.
                None => pill("Mới", t.success, t.success_soft).into_any_element(),
                Some(counts) if counts.total() == 0 => {
                    div().text_size(px(11.5)).text_color(t.text_subtle).child("Không đổi").into_any_element()
                }
                Some(counts) => {
                    let (added, modified, removed) = (counts.added, counts.modified, counts.removed);
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(6.))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .when(added > 0, |el| el.child(div().text_color(t.success).child(format!("+{added}"))))
                        .when(modified > 0, |el| el.child(div().text_color(t.info).child(format!("~{modified}"))))
                        .when(removed > 0, |el| el.child(div().text_color(t.danger).child(format!("−{removed}"))))
                        .into_any_element()
                }
            }
        } else {
            let (fg, bg) = status_colors(file.status, t);
            pill(file.status.short_label(), fg, bg).into_any_element()
        };

        div()
            .id(("file", ix))
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(7.))
            .rounded_md()
            .cursor_pointer()
            .when(selected, |el| el.bg(t.accent_soft))
            .when(!selected, |el| el.hover(move |style| style.bg(hover_bg)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.select(ix, cx)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded_md()
                    .bg(if selected { t.surface } else { t.track })
                    .child(icon(Icon::FileCode, 16., if selected { t.accent_text } else { t.text_muted })),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(file.name.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(11.5))
                            .text_color(t.text_subtle)
                            .child(div().flex_1().min_w_0().truncate().child(dir))
                            .child(div().flex_none().child(fmt_kb(file.size_kb))),
                    ),
            )
            .child(trailing)
    }
}
