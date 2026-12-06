//! 表现力变 4G：按动作帧提交 SE、创建盾牌特效，并修改加载后的 SRQ／PTS。
//! 游戏对象和原生调用由 cb-game 提供；本 NRO 的缓存、任务及计时独立管理。
#![no_std]
extern crate alloc;

mod action;
mod action_bridges;
mod charge;
mod config;
mod config_file;
#[path = "../../shared/config_io.rs"]
mod config_io;
#[cfg(feature = "debug-logs")]
mod debug;
mod effect;
mod hooks;
mod gaxe;
#[path = "../../shared/native_options.rs"]
mod native_options;
mod phial;
mod phial_sound;
#[path = "../../shared/patch.rs"]
mod patch;
mod patches;
mod resource;
#[path = "../../shared/runtime_hook.rs"]
mod runtime_hook;
#[path = "../../shared/settings_menu.rs"]
mod settings_menu;
mod shield_thrust;
mod sound;
mod sound_bridge;
mod state;
mod tasks;
mod ui;

#[forge::entry]
fn main() {
    let config = config_file::initialize();
    ui::initialize(*config);
    let game_base = forge::mem::text_addr();
    native_options::install(game_base, 0, ui::cb4g_presentation_options_v1);
    state::STATE.initialize(game_base);
    forge::log::prelude::error!("presentation-to-4g: loaded, game base = 0x{game_base:08X}");
    if !config.enabled {
        return;
    }
    if !hooks::enable(game_base) {
        forge::log::prelude::error!("presentation-to-4g: hook plan failed; check the signature or installation error above");
        return;
    }
    #[cfg(feature = "debug-logs")]
    debug::enable(game_base);
    forge::log::prelude::error!("presentation-to-4g: hooks installed");
}
