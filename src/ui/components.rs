//! Thành phần giao diện dùng chung: icon, nút, công tắc, segmented control,
//! nhãn trạng thái, trạng thái trống và định dạng số liệu.

use gpui::{
    div, prelude::*, px, svg, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Svg,
};

use crate::engine::doc::{Change, FileStatus};
use crate::theme::Theme;
use crate::ui::icons::Icon;

/// Icon SVG, tô bằng màu truyền vào.
pub fn icon(icon: Icon, size: f32, color: Hsla) -> Svg {
    svg()
        .path(icon.asset_path())
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// Nút phụ: nền bề mặt, viền nhẹ.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, t: &Theme) -> Stateful<Div> {
    let label: SharedString = label.into();
    let hover_bg = t.track;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(30.))
        .px(px(12.))
        .rounded_md()
        .border_1()
        .border_color(t.border_strong)
        .bg(t.surface)
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.text)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .child(label)
}

/// Nút chỉ có icon.
pub fn icon_button(id: impl Into<ElementId>, ic: Icon, t: &Theme) -> Stateful<Div> {
    let hover_bg = t.hover;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded_md()
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .child(icon(ic, 15., t.text_muted))
}

/// Rãnh chứa các `segment`.
pub fn segmented(t: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded_lg()
        .bg(t.track)
}

/// Một lựa chọn trong segmented control.
pub fn segment(
    id: impl Into<ElementId>,
    label: Option<SharedString>,
    leading: Option<Icon>,
    active: bool,
    t: &Theme,
) -> Stateful<Div> {
    let fg = if active { t.text } else { t.text_muted };
    let (active_bg, hover_bg) = (t.seg_active, t.hover);
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .h(px(28.))
        .px(px(10.))
        .rounded_md()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .cursor_pointer()
        .when(active, |el| el.bg(active_bg).shadow_sm())
        .when(!active, |el| el.hover(move |style| style.bg(hover_bg)))
        .when_some(leading, |el, ic| el.child(icon(ic, 14., fg)))
        .when_some(label, |el, label| el.child(label))
}

/// Công tắc bật/tắt kèm nhãn; cả hàng là vùng bấm.
pub fn toggle(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on: bool,
    t: &Theme,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .text_size(px(12.5))
        .text_color(if on { t.text } else { t.text_muted })
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .w(px(30.))
                .h(px(18.))
                .p(px(2.))
                .rounded_full()
                .bg(if on { t.accent } else { t.switch_off })
                .when(on, |el| el.justify_end())
                .child(div().size(px(14.)).rounded_full().bg(t.accent_fg).shadow_sm()),
        )
        .child(label)
}

/// Nhãn bo tròn nhỏ.
pub fn pill(label: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    let label: SharedString = label.into();
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(20.))
        .px(px(8.))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

/// Trạng thái trống: icon, tiêu đề và một câu hướng dẫn.
pub fn empty_state(
    ic: Icon,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    t: &Theme,
) -> Div {
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .p(px(24.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.))
                .rounded_full()
                .bg(t.track)
                .child(icon(ic, 20., t.text_subtle)),
        )
        .child(
            div()
                .pt(px(6.))
                .text_size(px(13.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_center()
                .text_size(px(12.5))
                .line_height(px(19.))
                .text_color(t.text_muted)
                .child(description),
        )
}

/// (màu chữ, màu nền) theo trạng thái tệp.
pub fn status_colors(status: FileStatus, t: &Theme) -> (Hsla, Hsla) {
    match status {
        FileStatus::Pending => (t.text_muted, t.track),
        FileStatus::Done => (t.success, t.success_soft),
        FileStatus::Error => (t.danger, t.danger_soft),
    }
}

/// (màu nhấn, màu nền) của một thay đổi; `None` nếu đoạn không đổi.
pub fn change_colors(change: Change, t: &Theme) -> Option<(Hsla, Hsla)> {
    match change {
        Change::Same => None,
        Change::Added => Some((t.success, t.success_soft)),
        Change::Modified => Some((t.info, t.info_soft)),
        Change::Removed => Some((t.danger, t.danger_soft)),
    }
}

/// 1528 → "1.528".
pub fn fmt_int(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// 18.6 → "18,6 KB".
pub fn fmt_kb(kb: f32) -> String {
    format!("{kb:.1} KB").replace('.', ",")
}
