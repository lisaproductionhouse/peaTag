//! peaTag – giao diện desktop (GPUI)
//! Lượt 2: nạp tệp HTML thật, gắn data-builder-id / data-editable, kế thừa ID ở chế độ Cập nhật.
//! Dịch, xem trước từng dòng và xuất tệp được nối ở các lượt kế tiếp.

mod app;
mod assets;
mod engine;
mod model;
mod theme;
mod ui;

use gpui::{
    px, size, App, AppContext, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};

use crate::app::PeaTagApp;
use crate::theme::{Theme, ThemeMode};

fn main() {
    Application::new()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            // Theme mặc định; cửa sổ sẽ đồng bộ lại theo giao diện hệ thống ngay khi mở.
            cx.set_global(Theme::new(ThemeMode::Light));

            let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1180.0), px(660.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("peaTag".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            cx.open_window(options, |window, cx| {
                cx.set_global(Theme::new(ThemeMode::from_appearance(window.appearance())));
                cx.new(|cx| PeaTagApp::new(window, cx))
            })
            .expect("Không mở được cửa sổ peaTag");

            cx.activate(true);
        });
}
