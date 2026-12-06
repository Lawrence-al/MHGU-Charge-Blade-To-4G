// INI 的缺省值与纯解析；不访问游戏内存，不在战斗中读取文件。
#[path = "../../shared/ini.rs"]
pub mod ini;
#[path = "config/styles.rs"]
pub mod styles;
pub use styles::{StyleSet, StylesConfig};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub saed: SaedConfig,
    pub rise_arts: bool,
    pub aed_camera_shake: bool,
    pub styles: StylesConfig,
    pub aed_recovery_frames: [u16; StyleSet::COUNT as usize],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SaedConfig {
    // 第三 hit、瓶伤、逐瓶计时／贴地及特效选档共用一个开关。
    pub enabled: bool,
    pub effect_gear: u8,
}

#[derive(Debug, PartialEq)]
pub struct ConfigError {
    pub line: usize,
    pub message: &'static str,
}

impl Config {
    pub fn write_ini(&self, out: &mut dyn core::fmt::Write) -> core::fmt::Result {
        use ini::Value::{Bool, IdSet, Integer};
        let mut styles = self.styles;
        ini::rewrite(
            include_str!("../../conf/cb_moveset_to_4g.ini"),
            out,
            |section, key| {
                Some(match (section, key) {
                    ("plugin", "enabled") => Bool(self.enabled),
                    ("saed", "enabled") => Bool(self.saed.enabled),
                    ("saed", "effect_gear") => Integer(self.saed.effect_gear.into()),
                    ("global", "rise_arts") => Bool(self.rise_arts),
                    ("global", "aed_camera_shake") => Bool(self.aed_camera_shake),
                    ("styles", name) => IdSet(styles.feature(name)?.0),
                    ("aed_recovery_frames", id) => {
                        Integer(u32::from(*self.aed_recovery_frames.get(id.parse::<usize>().ok()?)?))
                    }
                    _ => return None,
                })
            },
        )
    }

    pub const DEFAULT: Self = Self {
        enabled: true,
        saed: SaedConfig {
            enabled: true,
            effect_gear: 2,
        },
        rise_arts: true,
        aed_camera_shake: true,
        styles: StylesConfig::DEFAULT,
        aed_recovery_frames: [20; StyleSet::COUNT as usize],
    };

    /// 兼容 UTF-8 BOM、CRLF、空行、# / ; 注释；缺省项沿用 DEFAULT。
    /// 写错的节、键或数值返回行号，不接受一半有效的配置。
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let mut config = Self::DEFAULT;
        let mut section = "";
        const OLD_SWITCHES: [&str; 5] = [
            "yellow_shield_aed", "gp_recoil", "guard_performance",
            "shield_multiplier", "hitdata",
        ];
        let mut legacy_switches = [None; OLD_SWITCHES.len()];
        let mut explicit_styles = [false; OLD_SWITCHES.len()];
        let mut rise_arts = None;
        let mut aed_camera_shake = None;
        let mut legacy_rise_arts = None;
        let mut legacy_style_shake = None;
        let mut legacy_shake = None;
        let mut legacy_frames = None;
        let mut explicit_frames = [false; StyleSet::COUNT as usize];
        let mut legacy_style = false;
        for (index, line) in text.trim_start_matches('\u{FEFF}').lines().enumerate() {
            let line = line.split([';', '#']).next().unwrap().trim();
            let error = |message| ConfigError {
                line: index + 1,
                message,
            };
            if line.is_empty() {
                continue;
            }
            if line.starts_with('[') {
                section = line
                    .strip_prefix('[')
                    .and_then(|s| s.strip_suffix(']'))
                    .ok_or_else(|| error("expected [section]"))?;
                if ![
                    "plugin",
                    "moveset",
                    "global",
                    "saed",
                    "hitdata",
                    "aed_followups",
                    "overpowered",
                    "style",
                    "styles",
                    "values",
                    "aed_recovery_frames",
                ]
                .contains(&section)
                {
                    return Err(error("unknown section"));
                }
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| error("expected key = value"))?;
            let key = key.trim();
            let value = value.trim();
            let boolean = || {
                value
                    .parse::<bool>()
                    .map_err(|_| error("use true or false"))
            };
            let integer = |min, max| {
                value
                    .parse::<u16>()
                    .ok()
                    .filter(|v| (min..=max).contains(v))
                    .ok_or_else(|| error("integer outside the documented range"))
            };
            let legacy_key = if (section, key) == ("hitdata", "enabled") {
                Some("hitdata")
            } else if matches!(
                (section, key),
                ("moveset", "yellow_shield_aed" | "gp_recoil" | "guard_performance")
                    | ("values" | "moveset", "shield_multiplier")
            ) {
                Some(key)
            } else {
                None
            };
            if let Some(index) = legacy_key.and_then(|name| OLD_SWITCHES.iter().position(|k| *k == name)) {
                legacy_switches[index] = Some(boolean()?);
                continue;
            }
            match (section, key) {
                ("plugin", "enabled") => config.enabled = boolean()?,
                ("global", "rise_arts") => rise_arts = Some(boolean()?),
                ("global", "aed_camera_shake") => aed_camera_shake = Some(boolean()?),
                ("styles", "rise_arts") => legacy_rise_arts = Some(!StyleSet::parse(value).map_err(error)?.is_empty()),
                ("styles", "aed_camera_shake") => legacy_style_shake = Some(!StyleSet::parse(value).map_err(error)?.is_empty()),
                ("values" | "moveset", "aed_camera_shake") => legacy_shake = Some(boolean()?),
                ("moveset", "j_guard_aed" | "bushi_shield_thrust_aed") => {
                    // 旧全局开关曾默认给武士道开启，新版本只采用明确的风格列表。
                    boolean()?;
                }
                ("values", "aed_recovery_frames") => legacy_frames = Some(integer(3, 120)?),
                ("aed_recovery_frames", id) => {
                    let id = id.parse::<usize>().ok().filter(|id| *id < explicit_frames.len())
                        .ok_or_else(|| error("style ID must be 0..7"))?;
                    config.aed_recovery_frames[id] = integer(3, 120)?;
                    explicit_frames[id] = true;
                }
                ("moveset", "aed_shake_strength") => {
                    // 旧配置只迁移读取；新版本固定 20，菜单和保存不再输出该键。
                    integer(0, 255)?;
                }
                ("saed", "enabled") => config.saed.enabled = boolean()?,
                // 原游戏只用 1..4；0 会让冰属性的资源子类型变成不存在的 28。
                ("saed", "effect_gear") => config.saed.effect_gear = integer(1, 4)? as u8,
                ("aed_followups" | "overpowered", "enabled") => {
                    // 旧全局键仅验证格式，改为显式选择[styles] aed_followups。
                    boolean()?;
                }
                ("style", "selected") => {
                    boolean()?;
                    legacy_style = true;
                }
                ("styles", name) => {
                    let setting = config.styles.feature(name)
                        .ok_or_else(|| error("unknown style setting"))?;
                    *setting = StyleSet::parse(value).map_err(error)?;
                    if let Some(index) = OLD_SWITCHES.iter().position(|key| *key == name) {
                        explicit_styles[index] = true;
                    }
                }
                _ => return Err(error("unknown setting; check its section and spelling")),
            }
        }
        config.rise_arts = rise_arts.or(legacy_rise_arts).unwrap_or(config.rise_arts);
        config.aed_camera_shake = aed_camera_shake.or(legacy_style_shake).or(legacy_shake)
            .unwrap_or(config.aed_camera_shake);
        for (index, key) in OLD_SWITCHES.into_iter().enumerate() {
            if !explicit_styles[index] && legacy_switches[index] == Some(false) {
                *config.styles.feature(key).unwrap() = StyleSet::NONE;
            }
        }
        if legacy_style && config.styles.yellow_shield_aed == StyleSet((1 << 3) | (1 << 6)) {
            config.styles.yellow_shield_aed = StyleSet::FOUR_G;
        }
        if let Some(frames) = legacy_frames {
            for (id, explicit) in explicit_frames.into_iter().enumerate() {
                if !explicit {
                    config.aed_recovery_frames[id] = frames;
                }
            }
        }
        Ok(config)
    }

    /// HDP是所有盾斧共用的资源；始终注册0x50，战斗功能可以独立关闭。
    pub const fn needs_hitdata(&self) -> bool {
        true
    }

    pub fn needs_phial(&self) -> bool {
        self.enabled && self.saed.enabled
    }
}
