#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod constants;
mod update;

use gpui_kit::{
    AppContext, TaskExt, WindowBounds, WindowOptions,
    component::{Theme, TitleBar},
    px, size,
};
use rust_i18n::t;
use utils::locale::detect_locale;

use crate::app::RemindMe;

rust_i18n::i18n!("../../locales", fallback = "en");

fn main() {
    // gpui-component 启动时故意解析不存在的字体探测回退，gpui 会把这次预期失败记为 WARN
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,gpui::text_system=error".into()),
        )
        .init();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            use gpui_kit::component as gpui_component;
            rust_i18n::extend!(gpui_component);

            // 系统语言 → rust-i18n 的当前语言。匹配不到时沿用当前默认语言，
            let fallback = rust_i18n::locale().to_string();
            let available: Vec<String> = rust_i18n::available_locales!()
                .iter()
                .map(|locale| locale.to_string())
                .collect();
            rust_i18n::set_locale(&detect_locale(&available, &fallback));

            gpui_kit::init(cx);
            update::init_auto_update(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(960.), px(540.)), cx)),
                window_min_size: Some(size(px(480.), px(270.))),
                titlebar: Some(TitleBar::title_bar_options()),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                let app_name = t!("app.name");
                window.set_window_title(&app_name);
                Theme::sync_system_appearance(Some(window), cx);
                cx.new(|cx| RemindMe::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
