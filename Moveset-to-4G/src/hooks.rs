// 唯一入口钩子安装点：公共动作/HDP常驻；战斗功能按开关安装。
use crate::{config::Config, config_file, hitdata, overpowered, saed::phial};
use cb_game::{Game, player::ChargeBladePlayer, shell::SaedShell};

crate::cb_hook! { 0x00270C18,
fn hook_hitdata_load(resource: u32, stream: u32) -> u32, |original| {
    let result = unsafe { original(resource, stream) };
    if result != 0 {
        unsafe { hitdata::after_load(resource, config_file::get()) };
    }
    result
}
}

// 002B7300 以 R0=玩家、R1=记录号查武器 HDP。原始表的索引与空指针验证先执行。
crate::cb_hook! { 0x002A8A88,
fn hook_weapon_hitdata(actor: u32, row: u32) -> u32, |original| {
    let record = unsafe { original(actor, row) };
    let player = ChargeBladePlayer::from_address(actor);
    if record != 0 && row < 0x50
        && unsafe {
            player.is_instance(Game::new(crate::game_base()))
                && crate::style::enabled_for(player, crate::style::Feature::Hitdata)
        }
    {
        hitdata::records::record(row).map_or(record, |value| value.as_ptr() as u32)
    } else {
        record
    }
}}

crate::cb_hook! { 0x00488C0C,
fn hook_saed_shell_init(shell: u32, setup: u32) -> u32, |original| {
    let result = unsafe { original(shell, setup) };
    if result == 1 && !crate::rise::owns_area_spawn(unsafe { cb_game::memory::read_u32(setup + 0xC) }) {
        unsafe {
            phial::after_init(
                SaedShell::from_address(shell),
                Game::new(forge::mem::text_addr()),
            )
        };
    }
    result
}
}

crate::cb_hook! { 0x00488DE4,
fn hook_saed_shell_update(shell: u32) -> u32, |original| {
    if let Some(result) = unsafe { phial::on_frame(SaedShell::from_address(shell)) } {
        result
    } else {
        unsafe { original(shell) }
    }
}
}

crate::cb_hook! { 0x00488BDC,
fn hook_saed_shell_destruct(shell: u32) -> u32, |original| {
    phial::forget(SaedShell::from_address(shell));
    unsafe { original(shell) }
}
}

// 原初始化完成后，按风格为大解/小退/中退追加命令；原返回寄存器也保留。
crate::cb_hook! { 0x002E9B7C,
fn hook_move_chain_init(player: u32, chain: u32, start_frame: i32) -> u32, |original| {
    let result = unsafe { original(player, chain, start_frame) };
    unsafe { overpowered::after_chain_init(ChargeBladePlayer::from_address(player), chain) };
    result
}
}

pub fn enable(game_base: u32, config: &Config) {
    crate::style::enable(game_base);
    if config.enabled {
        crate::rise::enable(game_base);
    }
    if config.enabled && !config.styles.aed_recovery.is_empty() {
        crate::recovery::enable(game_base);
    }
    if config.enabled
        && (!config.styles.aed_followups.is_empty()
            || !config.styles.guard_recoil_yellow.is_empty())
    {
        overpowered::init();
        forge::install_hook!(game_base, hook_move_chain_init);
    }
    if config.needs_hitdata() {
        forge::install_hook!(game_base, hook_hitdata_load);
    }
    if config.enabled && !config.styles.hitdata.is_empty() {
        forge::install_hook!(game_base, hook_weapon_hitdata);
    }
    if config.needs_phial() {
        phial::init();
        forge::install_hook!(game_base, hook_saed_shell_init);
        forge::install_hook!(game_base, hook_saed_shell_update);
        forge::install_hook!(game_base, hook_saed_shell_destruct);
    }
    forge::log::prelude::info!("moveset-to-4g: styles={:?}, SAED={:?}", config.styles, config.saed);
}
