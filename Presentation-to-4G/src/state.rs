//! 本 NRO 的游戏基址及可选诊断计数；任务声源由当前调用者提供。
use cb_game::Game;
use core::sync::atomic::{AtomicU32, Ordering};

pub struct PresentationState {
    game_base: AtomicU32,
    #[cfg(feature = "debug-logs")]
    dispatch_count: AtomicU32,
    #[cfg(feature = "debug-logs")]
    play_count: AtomicU32,
}

pub static STATE: PresentationState = PresentationState {
    game_base: AtomicU32::new(0),
    #[cfg(feature = "debug-logs")]
    dispatch_count: AtomicU32::new(0),
    #[cfg(feature = "debug-logs")]
    play_count: AtomicU32::new(0),
};

impl PresentationState {
    pub fn initialize(&self, game_base: u32) {
        self.game_base.store(game_base, Ordering::Relaxed);
    }
    pub fn game(&self) -> Game {
        Game::new(self.game_base.load(Ordering::Relaxed))
    }
    #[cfg(feature = "debug-logs")]
    pub fn count_dispatch(&self) {
        self.dispatch_count.fetch_add(1, Ordering::Relaxed);
    }

    #[cfg(feature = "debug-logs")]
    pub fn count_play(&self) {
        self.play_count.fetch_add(1, Ordering::Relaxed);
    }
    #[cfg(feature = "debug-logs")]
    pub fn dispatch_count(&self) -> u32 {
        self.dispatch_count.load(Ordering::Relaxed)
    }
    #[cfg(feature = "debug-logs")]
    pub fn play_count(&self) -> u32 {
        self.play_count.load(Ordering::Relaxed)
    }
}
