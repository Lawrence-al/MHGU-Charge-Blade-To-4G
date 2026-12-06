// effect.rs
// 主动创建盾牌上的特效，只按每个节点自定义的持续帧数停止。

extern crate alloc;

use core::{cell::UnsafeCell, sync::atomic::{AtomicBool, Ordering}};
use alloc::vec::Vec;
use forge::os::sync::{LazyLock, Mutex, ScopedLock};

use crate::state::STATE;
use cb_game::{
    effect::{EffectCreateParams, EffectNode},
    player::{ChargeBladePlayer, PhialKind},
};

/// 仅屏蔽盾突PSL的SEQUENCE火花；UNIQUE同号条目及其它动作继续原创建流程。
pub unsafe fn should_block_sequence_effect(
    player: ChargeBladePlayer, handle: u32, kind: u32, id: u32,
) -> bool {
    kind == 1
        && id == 0x230
        && crate::config_file::get().effects
        && unsafe { player.is_instance(STATE.game()) }
        && unsafe { player.sequence_pel().address() } == handle
        && unsafe { player.animation_id() } == 0x1400
}

/// 每个节点独立累计剩余持续帧数。
#[derive(Clone, Copy)]
struct EffectLifetime {
    node: EffectNode,
    remaining_frames: f32,
}

struct EffectLifetimes {
    mutex: Mutex,
    entries: UnsafeCell<Vec<EffectLifetime>>,
}

// 所有 entries 访问都在 with_lifetimes 的同一把锁内；游戏函数在解锁后调用。
unsafe impl Send for EffectLifetimes {}
unsafe impl Sync for EffectLifetimes {}

static LIFETIMES: LazyLock<EffectLifetimes> = LazyLock::new(|| EffectLifetimes {
    mutex: Mutex::new(),
    entries: UnsafeCell::new(Vec::new()),
});
static HAS_LIFETIMES: AtomicBool = AtomicBool::new(false);

fn with_lifetimes<T>(f: impl FnOnce(&mut Vec<EffectLifetime>) -> T) -> T {
    let lifetimes = &*LIFETIMES;
    let _lock = ScopedLock::new(&lifetimes.mutex);
    let entries = unsafe { &mut *lifetimes.entries.get() };
    let was_empty = entries.is_empty();
    let result = f(entries);
    if entries.is_empty() != was_empty {
        HAS_LIFETIMES.store(!entries.is_empty(), Ordering::Release);
    }
    result
}

/// 安装特效更新钩子前初始化锁。
pub fn init_lifetimes() {
    LazyLock::force(&LIFETIMES);
}

/// 从节点创建起计时；duration_frames 是特效自身的持续帧数。
pub unsafe fn track_lifetime(node: EffectNode, duration_frames: f32) {
    if node.address() == 0 { return; }
    let lifetime = EffectLifetime {
        node,
        remaining_frames: duration_frames,
    };
    with_lifetimes(|entries| entries.push(lifetime));
}

/// 节点析构或主动停止时移除记录，后续不再通过旧地址访问已回收的节点。
pub fn forget_lifetime(node: EffectNode) {
    if !HAS_LIFETIMES.load(Ordering::Acquire) { return; }
    with_lifetimes(|entries| entries.retain(|entry| entry.node != node));
}

/// 由特效更新钩子调用，使用原生特效的帧增量，与玩家动作帧无关。
pub unsafe fn on_effect_update(node: EffectNode) {
    if !HAS_LIFETIMES.load(Ordering::Acquire) { return; }
    let expired = with_lifetimes(|entries| {
        let index = entries.iter().position(|entry| entry.node == node)?;

        // 原生节点已收尾时撤销记录，不再对该节点发停止请求。
        if unsafe { node.is_finishing() } {
            entries.swap_remove(index);
            return None;
        }

        let delta = unsafe { node.delta_frame() };
        entries[index].remaining_frames -= delta;
        if entries[index].remaining_frames > 0.0 {
            None
        } else {
            Some(entries.swap_remove(index))
        }
    });

    if let Some(lifetime) = expired {
        unsafe { lifetime.node.stop(STATE.game()) };
    }
}

/// 统一按装备瓶型选择盾牌特效，并记录特效自身的持续帧数。
pub unsafe fn create_timed_on_shield(
    player: ChargeBladePlayer,
    impact_effect: u16,
    element_effect: u16,
    duration_frames: f32,
) -> EffectNode {
    let effect_id = if unsafe { player.phial_kind() } == PhialKind::Element {
        element_effect
    } else {
        impact_effect
    };
    let node = unsafe { create_on_shield(player, effect_id) };
    unsafe { track_lifetime(node, duration_frames) };
    node
}

/// 创建 UNIQUE 特效，挂到当前玩家的盾牌骨骼0。
///
/// 调用前提：动作中的盾牌对象、武器特效 shell 与其 PEL 已加载。
/// 创建结果交回调用者；计时登记入口会过滤失败节点。
pub unsafe fn create_on_shield(player: ChargeBladePlayer, effect_id: u16) -> EffectNode {
    let shield = unsafe { player.shield() };
    let reference = unsafe { shield.reference() };
    let shell = unsafe { player.effect_shell() };
    let game = STATE.game();
    let mut params = EffectCreateParams::zeroed();
    unsafe { params.construct(game) };
    params.set_priority(3);
    params.attach_to(reference, 0);
    let node = unsafe { shell.create_unique(game, effect_id, &params) };
    unsafe { params.destruct(game) };
    node
}
