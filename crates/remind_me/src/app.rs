use auto_update::{AutoUpdateEvent, AutoUpdateStatus, AutoUpdater};
use gpui_kit::{
    AnyElement, Div, ElementId, Entity, InteractiveElement, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Subscription, Window,
    assets::IconName,
    base::{StyledExt, h_flex},
    component::{
        Sizable, Theme, TitleBar,
        button::{Button, ButtonGroup, ButtonVariants},
        progress::ProgressCircle,
    },
    div,
    prelude::{Context, IntoElement},
};
use rust_i18n::t;

use crate::{constants::APP_WORDMARK, update};

pub struct RemindMe {
    /// 系统明暗外观变化时同步主题。持有订阅，丢弃即取消。
    _appearance_sub: Subscription,
    /// 监听更新状态变化，驱动重绘。
    _update_sub: Subscription,
    updater: Entity<AutoUpdater>,
}

impl RemindMe {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 订阅系统明暗外观变化，同步主题。
        let _appearance_sub = cx.observe_window_appearance(window, |_, window, cx| {
            Theme::sync_system_appearance(Some(window), cx);
        });

        // 更新器在 main 里通过 `AutoUpdater::init` 注册为全局单例。
        let updater =
            AutoUpdater::global(cx).expect("init_auto_update must be called before open window");
        let _update_sub = cx.subscribe(
            &updater,
            |_, _: Entity<AutoUpdater>, _: &AutoUpdateEvent, cx| cx.notify(),
        );

        Self {
            _appearance_sub,
            _update_sub,
            updater,
        }
    }

    /// 当前状态对应的操作按钮，下载与安装都由用户点击触发
    fn update_actions(&self, cx: &Context<Self>, status: &AutoUpdateStatus) -> Option<AnyElement> {
        match status {
            AutoUpdateStatus::UpdateAvailable { .. } => {
                let updater = self.updater.clone();
                let label = t!("update.title-bar-btn.update-available.text").to_string();

                Some(
                    title_bar_button("download-update")
                        .accessibility_label(label.clone())
                        .child(title_bar_text(label))
                        .on_click(move |_, _, cx| {
                            let result =
                                updater.update(cx, |updater, cx| updater.download_update(cx));
                            if let Err(error) = result {
                                updater.update(cx, |updater, cx| updater.report_failure(error, cx));
                            }
                        })
                        .into_any_element(),
                )
            }
            AutoUpdateStatus::Downloading { version } => {
                let updater = self.updater.clone();
                let fraction = self
                    .updater
                    .read(cx)
                    .download_progress()
                    .and_then(|progress| progress.fraction());
                let percent = fraction.map(|fraction| (fraction * 100.0).round() as u8);

                Some(
                    title_bar_button("update-status")
                        .accessibility_label(
                            t!("update.title-bar-btn.downloading.text", version = version)
                                .to_string(),
                        )
                        .tooltip(t!("update.title-bar-btn.downloading.tooltip.cancel").to_string())
                        .child(match (fraction, percent) {
                            (Some(fraction), Some(percent)) => h_flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    ProgressCircle::new("update-download-progress")
                                        .value(fraction * 100.0)
                                        .small(),
                                )
                                .child(title_bar_text(format!("{percent}%"))),
                            _ => title_bar_text(
                                t!("update.title-bar-btn.downloading.text", version = version)
                                    .to_string(),
                            ),
                        })
                        .on_click(move |_, _, cx| {
                            updater.update(cx, |updater, cx| updater.cancel(cx));
                        })
                        .into_any_element(),
                )
            }
            AutoUpdateStatus::Downloaded { .. } => {
                let updater = self.updater.clone();
                let label = t!("update.title-bar-btn.downloaded.text").to_string();

                Some(
                    title_bar_button("install-update")
                        .accessibility_label(label.clone())
                        .child(title_bar_text(label))
                        .on_click(move |_, _, cx| {
                            match updater.update(cx, |updater, cx| updater.install_update(cx)) {
                                Ok(()) => cx.quit(),
                                Err(error) => {
                                    updater.update(cx, |updater, cx| {
                                        updater.report_failure(error, cx)
                                    });
                                }
                            }
                        })
                        .into_any_element(),
                )
            }
            AutoUpdateStatus::Failed { error } => {
                let updater = self.updater.clone();
                let label = t!("update.title-bar-btn.failed.text").to_string();

                Some(
                    ButtonGroup::new("update-failed-btn-group")
                        .child(
                            title_bar_button("update-failed-msg-btn")
                                .accessibility_label(label.clone())
                                .child(title_bar_text(label))
                                .tooltip(update::error_message(error))
                                .on_click({
                                    let updater = updater.clone();
                                    move |_, _, cx| {
                                        updater.update(cx, |updater, cx| updater.reset(cx));
                                    }
                                }),
                        )
                        .child(
                            title_bar_button("update-failed-close-btn")
                                .icon(IconName::X)
                                .accessibility_label(
                                    t!("update.title-bar-btn.failed.tooltip.dismiss").to_string(),
                                )
                                .tooltip(
                                    t!("update.title-bar-btn.failed.tooltip.dismiss").to_string(),
                                )
                                .on_click(move |_, _, cx| {
                                    updater.update(cx, |updater, cx| updater.reset(cx));
                                }),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }
}

/// 标题栏更新按钮的统一外观
fn title_bar_button(id: impl Into<ElementId>) -> Button {
    Button::new(id).outline().small()
}

/// Button 内置 label 的字号跟随 Size，改用子元素单独设置标题栏文字字号
fn title_bar_text(text: impl Into<SharedString>) -> Div {
    div().text_xs().child(text.into())
}

impl Render for RemindMe {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.updater.read(cx).status().clone();
        let update_btn = self.update_actions(cx, &status);

        div()
            .id("root-view")
            .role(Role::Window)
            .flex()
            .flex_col()
            .size_full()
            .child(
                TitleBar::new().child(
                    div()
                        .w_full()
                        .grid()
                        .grid_cols(3)
                        .items_center()
                        .p_1()
                        .child(
                            h_flex()
                                .items_center()
                                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation();
                                })
                                .child(
                                    Button::new("app-menu-btn")
                                        .ghost()
                                        .icon(IconName::Menu)
                                        .small()
                                        .accessibility_label(
                                            t!("app.menu.accessibility").to_string(),
                                        ),
                                ),
                        )
                        .child(
                            h_flex()
                                .justify_center()
                                .text_xs()
                                .font_light()
                                .child(APP_WORDMARK),
                        )
                        .child(
                            h_flex()
                                .justify_end()
                                .gap_2()
                                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                                    cx.stop_propagation()
                                })
                                .children(update_btn),
                        ),
                ),
            )
    }
}
