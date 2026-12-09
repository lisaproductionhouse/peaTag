//! Bảng màu sáng/tối của peaTag, lưu dưới dạng `Global` của GPUI.
//! Mọi thành phần giao diện đọc màu qua `cx.theme()` nên đổi theme chỉ cần thay Global.

use gpui::{rgb, rgba, App, Global, Hsla, WindowAppearance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn from_appearance(appearance: WindowAppearance) -> Self {
        match appearance {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => ThemeMode::Dark,
            _ => ThemeMode::Light,
        }
    }
}

/// Lựa chọn của người dùng: theo hệ thống hoặc cố định sáng/tối.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    // Nền & bề mặt
    pub bg: Hsla,
    pub sidebar: Hsla,
    pub surface: Hsla,
    pub page: Hsla,
    pub page_chrome: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    // Chữ
    pub text: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub line_number: Hsla,
    // Tương tác
    pub hover: Hsla,
    pub track: Hsla,
    pub seg_active: Hsla,
    pub switch_off: Hsla,
    pub placeholder: Hsla,
    // Màu nhấn (#673ab7)
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_fg: Hsla,
    pub accent_fg_soft: Hsla,
    pub accent_soft: Hsla,
    pub accent_border: Hsla,
    pub accent_text: Hsla,
    // Ngữ nghĩa
    pub success: Hsla,
    pub success_soft: Hsla,
    pub warning: Hsla,
    pub warning_soft: Hsla,
    pub info: Hsla,
    pub info_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    // Tô màu cú pháp HTML
    pub code_tag: Hsla,
    pub code_attr: Hsla,
    pub code_value: Hsla,
    pub code_punct: Hsla,
}

impl Global for Theme {}

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

fn ca(hex: u32) -> Hsla {
    rgba(hex).into()
}

impl Theme {
    pub fn new(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: c(0xf3f2f7),
            sidebar: c(0xf8f7fb),
            surface: c(0xffffff),
            page: c(0xffffff),
            page_chrome: c(0xf4f3f8),
            border: c(0xe3e1ea),
            border_strong: c(0xcfcbdb),
            text: c(0x1c1a24),
            text_muted: c(0x585465),
            text_subtle: c(0x8c879a),
            line_number: c(0xb7b3c4),
            hover: ca(0x1c1a240b),
            track: c(0xebe9f1),
            seg_active: c(0xffffff),
            switch_off: c(0xcfcbdb),
            placeholder: ca(0x585465_12),
            accent: c(0x673ab7),
            accent_hover: c(0x5b31a5),
            accent_fg: c(0xffffff),
            accent_fg_soft: ca(0xffffff2e),
            accent_soft: ca(0x673ab71a),
            accent_border: ca(0x673ab740),
            accent_text: c(0x5e35b1),
            success: c(0x1e8e4e),
            success_soft: ca(0x1e8e4e1c),
            warning: c(0xc27409),
            warning_soft: ca(0xf59e0b2b),
            info: c(0x2f6bd8),
            info_soft: ca(0x2f6bd81a),
            danger: c(0xd2343f),
            danger_soft: ca(0xd2343f1a),
            code_tag: c(0x6a3fbf),
            code_attr: c(0xa35c00),
            code_value: c(0x18794a),
            code_punct: c(0x9a95a8),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg: c(0x121117),
            sidebar: c(0x16151c),
            surface: c(0x1b1a22),
            page: c(0x201f28),
            page_chrome: c(0x1a1920),
            border: c(0x2a2833),
            border_strong: c(0x3a3746),
            text: c(0xeceaf3),
            text_muted: c(0xa7a3b6),
            text_subtle: c(0x726e82),
            line_number: c(0x4d495b),
            hover: ca(0xffffff0d),
            track: c(0x23212c),
            seg_active: c(0x34313f),
            switch_off: c(0x423e50),
            placeholder: ca(0xffffff0a),
            accent: c(0x7e57c2),
            accent_hover: c(0x8d68cf),
            accent_fg: c(0xffffff),
            accent_fg_soft: ca(0xffffff2e),
            accent_soft: ca(0x9575cd26),
            accent_border: ca(0x9575cd59),
            accent_text: c(0xbba5e8),
            success: c(0x4cc38a),
            success_soft: ca(0x4cc38a1f),
            warning: c(0xf0b44c),
            warning_soft: ca(0xf5b94a26),
            info: c(0x6ea8fe),
            info_soft: ca(0x6ea8fe1f),
            danger: c(0xf2727c),
            danger_soft: ca(0xf2727c1f),
            code_tag: c(0xc3a8ff),
            code_attr: c(0xf0b46b),
            code_value: c(0x86dcae),
            code_punct: c(0x6f6b80),
        }
    }
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

/// Font đơn cách cho khung mã HTML (GPUI tự dùng font dự phòng nếu máy không có).
pub fn mono_font() -> &'static str {
    if cfg!(target_os = "macos") {
        "Menlo"
    } else if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "DejaVu Sans Mono"
    }
}
