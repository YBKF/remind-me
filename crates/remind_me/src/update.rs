use auto_update::{AutoUpdateConfig, AutoUpdater, InstallerConfig, semver::Version};
use gpui_kit::App;

use crate::constants::{UPDATE_HELPER, UPDATE_MANIFEST_URL, UPDATE_PUBLIC_KEY};

/// 安装策略：退出时由助手静默安装，安装成功后删除安装包并重启程序
///
/// 助手参数与安装包参数用 `--` 分隔，`launch` 追加的 `/CURRENTUSER` 或
/// `/ALLUSERS` 落在 `--` 之后，由助手原样转交给安装包
fn installer_config() -> InstallerConfig {
    InstallerConfig::builder()
        .program(UPDATE_HELPER)
        .args(bon::vec![
            "--installer-path",
            "{installer}",
            "--relaunch",
            "{app}",
            "--wait-pid",
            "{pid}",
            "--auto-remove",
            "--",
            "/SILENT",
        ])
        .per_user_args(bon::vec!["/CURRENTUSER"])
        .per_machine_args(bon::vec!["/ALLUSERS"])
        // 助手位于安装目录内，安装会覆盖它，先复制到临时目录再运行
        .relocate_to(std::env::temp_dir().join("RemindMe-update-helper"))
        .build()
}

/// 初始化 auto_update，启动时自动检查更新，下载与安装都由用户点击触发
pub fn init_auto_update(cx: &mut App) {
    let current_version =
        Version::parse(env!("CARGO_PKG_VERSION")).expect("CARGO_PKG_VERSION is not a legal semver");
    let public_key = (!UPDATE_PUBLIC_KEY.is_empty()).then(|| UPDATE_PUBLIC_KEY.to_owned());

    let config = AutoUpdateConfig::builder()
        .current_version(current_version)
        .manifest_url(UPDATE_MANIFEST_URL)
        .maybe_public_key(public_key)
        .installer_config(installer_config())
        .build();

    AutoUpdater::init(cx, config);
}
