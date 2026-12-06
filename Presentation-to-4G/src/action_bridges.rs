//! 原生动作入口的事件处理。
use cb_game::player::ChargeBladePlayer;
use crate::{action, phial};

type PlayerUpdate = unsafe extern "C" fn(u32, u32) -> u32;

/// 任务在原更新前执行，视觉登记在原更新后执行。
pub unsafe fn update_action(actor: u32, variant: u32, original: PlayerUpdate) -> u32 {
    let player = ChargeBladePlayer::from_address(actor);
    let before = unsafe { player.action_state() };
    unsafe { action::on_phial_action_frame(player, variant, before) };
    let result = unsafe { original(actor, variant) };
    unsafe { phial::on_action_frame(player, variant, before) };
    result
}

/// 发瓶前缓存实际瓶数和阶段，原函数可能清空瓶数，返回值不能代表创建成功。
pub unsafe fn create_saed(actor: u32, aerial: u32, original: PlayerUpdate) -> u32 {
    let player = ChargeBladePlayer::from_address(actor);
    let before = unsafe { player.action_state() };
    let had_phial = unsafe { player.phial_count() } != 0;
    let result = unsafe { original(actor, aerial) };
    unsafe { phial::on_saed_created(player, before, had_phial) };
    result
}
