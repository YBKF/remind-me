/// 版本发布地址
pub const UPDATE_MANIFEST_URL: &str =
    "https://gitee.com/YBKF/remind-me/raw/master/version/version.json";

/// 公钥
pub const UPDATE_PUBLIC_KEY: &str = "\
untrusted comment: minisign public key B9EEA66F3A93B117
RWQXsZM6b6buuUKt4VRLIH6izpgcHeNV4/nB5OZzV4JReZFYS+MHIVQ8";

/// 安装助手的存放路径，在安装时已由安装包安装至 `tools` 目录
pub const UPDATE_HELPER: &str = "tools/auto_update_helper.exe";

/// 标题栏使用的产品名，固定英文以配合 light 字体渲染
pub const APP_WORDMARK: &str = "Remind Me";
