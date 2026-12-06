// 配置在启动时从用户存档读取，原生菜单保存后重启生效。
use crate::{config::Config, config_io};
use forge::os::sync::OnceLock;

static CONFIG: OnceLock<Config> = OnceLock::new();

/// 必须在安装任何补丁／钩子之前调用，之后仅读取不可变配置。
pub fn initialize() -> &'static Config {
    CONFIG.get_or_init(|| config_io::MOVESET.load(Config::DEFAULT, Config::parse))
}

pub fn get() -> &'static Config {
    CONFIG.get().unwrap()
}

#[inline(never)]
pub fn save(config: &Config) -> Result<(), &'static str> {
    let mut text = crate::config::ini::Text::<{ config_io::MAX_BYTES + 1 }>::new();
    config
        .write_ini(&mut text)
        .map_err(|_| "Configuration is too long.")?;
    Config::parse(text.as_str()).map_err(|e| e.message)?;
    config_io::MOVESET.save_text(text.as_str())
}
