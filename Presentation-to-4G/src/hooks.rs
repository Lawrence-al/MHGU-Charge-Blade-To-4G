// hooks.rs
// SDK 钩子管理 - 与游戏函数的对接（只做转发，逻辑放在各自模块里）

use crate::{action, action_bridges, effect, phial, resource, shield_thrust};
use cb_game::{effect::EffectNode, player::ChargeBladePlayer, sound::SoundSequence};

// ============================================================================
// 当前启用的钩子
// ============================================================================

// 盾斧进任务的shell/武器资源初始化完成后，预载启用的4G视觉及盾突声音。
crate::cb_hook! { 0x011D415C,
fn hook_cb_quest_init(player_actor: u32) -> u32, |original| {
    let result = unsafe { original(player_actor) };
    crate::gaxe::preload();
    shield_thrust::preload();
    result
}
}

// 在原函数建立音库引用前，修改盾斧SRQR并追加两条公共瓶爆专用请求。
crate::cb_hook! { 0x00B67AE4,
fn hook_srq_resource_bind(sound_request: u32) -> u32, |original| {
    let config = crate::config_file::get();
    unsafe { resource::before_srq_bind(sound_request, config.patch_srq, config.volume_4a, config.phial_charge_cues, config.sounds) };
    unsafe { original(sound_request) }
}
}

// PTS 经 XFS 解析后，修改运行时的伴生音效记录；失败时保持原返回值。
crate::cb_hook! { 0x004D923C,
fn hook_pts_resource_load(pel_tied_se: u32, stream: u32) -> u32, |original| {
    let result = unsafe { original(pel_tied_se, stream) };
    if result != 0 {
        let config = crate::config_file::get();
        unsafe { resource::after_pts_load(pel_tied_se, config.patch_pts, config.phial_charge_cues, config.sounds) };
    }
    result
}
}

// SeCommand_Dispatch 钩子（main+0x004D74F8）
//
// 每个MSS事件都会经过这里，命中盾斧拦截规则时跳过该次原事件。
crate::cb_hook! { 0x004D74F8,
fn hook_se_command_dispatch(
    sequence_slot: u32,
    sound_seq_ctrl: u32,
    command_bytes: *const u8,
) -> u32, |original| {
    if unsafe {
        crate::sound::should_block_event(SoundSequence::from_address(sound_seq_ctrl), command_bytes)
    } {
        return 0;
    }

    unsafe { original(sequence_slot, sound_seq_ctrl, command_bytes) }
}
}

// sub_611DABC8 钩子（main+0x011DABC8）
//
// 盾斧"瓶爆类"动作每帧更新函数，签名 `(player_actor, variant)`。
// 判定与执行都在 [`action::on_phial_action_frame`] 里，这里只读 actionState 后转发。
crate::cb_hook! { 0x011DABC8,
fn hook_cb_phial_action(player_actor: u32, variant: u32) -> u32, |original| {
    unsafe { action_bridges::update_action(player_actor, variant, original) }
}
}

// 真正发瓶前捕获瓶数，保留原返回值；无瓶尘土011DEA04不再创建103。
crate::cb_hook! { 0x011DE7E4,
fn hook_saed_create(player_actor: u32, aerial: u32) -> u32, |original| {
    unsafe { action_bridges::create_saed(player_actor, aerial, original) }
}
}

// 盾突原火花在创建前屏蔽；其余原PSL请求完成后，再处理005地爆。
crate::cb_hook! { 0x00282548,
fn hook_player_sequence_effect(player_actor: u32, handle: u32, kind: u32, id: u32,
    params: &mut cb_game::effect::EffectCreateParams, pts: u32) -> u32, |original| {
    let player = ChargeBladePlayer::from_address(player_actor);
    if unsafe { effect::should_block_sequence_effect(player, handle, kind, id) } {
        return 0;
    }
    let result = unsafe { original(player_actor, handle, kind, id, params, pts) };
    unsafe { phial::on_sequence_created(player, handle, kind, id, params, result) };
    result
}
}

crate::cb_hook! { 0x0048874C,
fn hook_phial_damage(shell: u32) -> u32, |original| {
    let shell_view = cb_game::effect::WeaponEffectShell::from_address(shell);
    let attachment = unsafe { phial::first_blast_attachment(shell_view) };
    let result = unsafe { original(shell) };
    if let Some(node) = attachment { unsafe { node.stop_immediately(crate::state::STATE.game()) }; }
    if crate::config_file::get().sounds { unsafe { crate::phial_sound::on_blast(shell_view) }; }
    result
}
}

// 仅uShellPlw14_003可被107替换；其它武器/进程只多一次虚表比较，直接调用原函数。
crate::cb_hook! { 0x004A1E50,
fn hook_defined_effect(shell: u32, definition: *const u32, params: &mut cb_game::effect::EffectCreateParams) -> u32, |original| {
    if let Some(node) = unsafe { phial::replace_saed(shell, definition, params) } {
        return node;
    }
    unsafe { original(shell, definition, params) }
}
}

// sub_611DA204 钩子（main+0x011DA204）
//
// 盾斧"瓶爆子动作"的每帧更新函数，签名 `(player_actor, variant)`；
// 判定与执行都在 [`action::on_burst_action_frame`] 里（对应表 [`crate::tasks::BURST_ACTION_TASKS`]）。
crate::cb_hook! { 0x011DA204,
fn hook_cb_burst_action(player_actor: u32, variant: u32) -> u32, |original| {
    let player = ChargeBladePlayer::from_address(player_actor);
    let action_state = unsafe { player.action_state() };
    // 变形前进与完充的大解前置沿用 AA、AB 的盾牌特效和音效任务。
    let task_variant = match (unsafe { player.action_id() }, variant) {
        (0xB6, 0x10) => 2,
        (0xB8, 0x11) => 4,
        _ => variant,
    };
    unsafe { action::on_burst_action_frame(player, task_variant, action_state) };

    unsafe { original(player_actor, variant) }
}
}

// 盾突起手初始化后提交所选特效和4G声音，不等待命中。
crate::cb_hook! { 0x011DB280,
fn hook_cb_shield_thrust_action(player_actor: u32, variant: u32) -> u32, |original| {
    let player = ChargeBladePlayer::from_address(player_actor);
    let starting = unsafe { player.action_state() } == 0;
    let result = unsafe { original(player_actor, variant) };
    if starting {
        unsafe { shield_thrust::on_start(player) };
    }
    result
}
}

// 在特效自己的更新链上累计持续帧数，离开动作后仍继续计时。
crate::cb_hook! { 0x00043224,
fn hook_effect_core_update(node: u32) -> u32, |original| {
    unsafe { effect::on_effect_update(EffectNode::from_address(node)) };
    unsafe { original(node) }
}
}

// 游戏回收节点前撤销记录，避免节点地址复用后匹配到旧动作。
crate::cb_hook! { 0x0004201C,
fn hook_effect_core_destruct(node: u32) -> u32, |original| {
    effect::forget_lifetime(EffectNode::from_address(node));
    phial::forget_node(node);
    unsafe { original(node) }
}
}

// ============================================================================
// 启用钩子
// ============================================================================

// 安装当前启用的钩子
//
// 参数：`game_base` 游戏模块基址
//
// 注意：#\[forge::hook\] 的 offset 必须是字面量，因此入口偏移直接写在钩子属性中；
// 游戏对象字段和原生调用分别由 cb-game 的对应对象管理。
pub fn enable(game_base: u32) -> bool {
    let config = crate::config_file::get();
    action::initialize(config);
    effect::init_lifetimes();
    phial::initialize();
    if !unsafe { crate::patches::install(game_base, config) } {
        return false;
    }
    if config.patch_srq || config.phial_charge_cues || config.sounds { forge::install_hook!(game_base, hook_srq_resource_bind); }
    if config.patch_pts || config.phial_charge_cues || config.sounds { forge::install_hook!(game_base, hook_pts_resource_load); }
    if config.sounds { forge::install_hook!(game_base, hook_se_command_dispatch); }
    if config.needs_action_update() { forge::install_hook!(game_base, hook_cb_phial_action); }
    if config.four_g.saed_explosion { forge::install_hook!(game_base, hook_saed_create); }
    if config.needs_burst_tasks() {
        forge::install_hook!(game_base, hook_cb_burst_action);
    }
    if config.needs_quest_preload() {
        forge::install_hook!(game_base, hook_cb_quest_init);
    }
    if config.shield_thrust && (config.effects || config.sounds) {
        forge::install_hook!(game_base, hook_cb_shield_thrust_action);
    }
    if config.effects || config.four_g.aed_explosion { forge::install_hook!(game_base, hook_player_sequence_effect); }
    if config.four_g.phial_attachment || config.sounds { forge::install_hook!(game_base, hook_phial_damage); }
    if config.four_g.saed_blast { forge::install_hook!(game_base, hook_defined_effect); }
    forge::install_hook!(game_base, hook_effect_core_update);
    forge::install_hook!(game_base, hook_effect_core_destruct);
    true
}
