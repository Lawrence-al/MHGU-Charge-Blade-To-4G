//! 盾斧插件共同使用当前用户的存档 INI。
#[path = "config_storage.rs"]
mod storage;
#[allow(unused_imports)]
pub use storage::{Location, MAX_BYTES, MOVESET, PRESENTATION, STYLE};
