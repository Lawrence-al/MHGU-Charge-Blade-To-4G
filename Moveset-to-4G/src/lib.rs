//! 盾斧风格／派生／超解／攻击数据整合；公共资源常驻，战斗功能读取启动INI。
#![no_std]
extern crate alloc;

mod config;
mod config_file;
#[path = "../../shared/config_io.rs"]
mod config_io;
mod guard;
mod hitdata;
mod hooks;
mod instruction_hooks;
mod moveset;
#[path = "../../shared/native_options.rs"]
mod native_options;
mod overpowered;
#[path = "../../shared/patch.rs"]
mod patch;
mod patches;
mod recovery;
mod rise;
#[path = "../../shared/runtime_hook.rs"]
mod runtime_hook;
mod saed;
mod style;
#[path = "../../shared/settings_menu.rs"]
mod settings_menu;
mod ui;

use core::sync::atomic::{AtomicU32, Ordering};
static GAME_BASE: AtomicU32 = AtomicU32::new(0);
pub fn game_base() -> u32 { GAME_BASE.load(Ordering::Relaxed) }

#[forge::entry]
fn main() {
    let config = config_file::initialize();
    ui::initialize(*config);
    let game_base = forge::mem::text_addr();
    native_options::install(game_base, 1, ui::cb4g_moveset_options_v1);
    GAME_BASE.store(game_base, Ordering::Relaxed);
    if unsafe { patches::install(game_base, config) } {
        hooks::enable(game_base, config);
    }
}
