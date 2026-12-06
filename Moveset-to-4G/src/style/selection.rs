//! 导航菜单和战斗从同一个原生装备箱选择标记读取 4G。
use cb_game::{Game, memory};
use core::ptr;

const BOX: u32 = 0x01856FE8;
const PLAYER_MANAGER: u32 = 0x01885B58;
const GET_LOCAL_RECORD: u32 = 0x00275A30;
const SETS: u32 = 0x3E04C;
const SET_SIZE: u32 = 0x88;
const SET_COUNT: u32 = 40;
const SET_ITEMS: u32 = 0x2A;
const CURRENT_TAG_OFFSET: u32 = SETS + 0x62;
const SET_STYLE: u32 = 0x82;
const SET_TAG_OFFSET: u32 = 0x87;
const CURRENT_TAG: u16 = u16::from_le_bytes(*b"4G");
const SET_TAG: u8 = b'G';

fn current_box() -> u32 {
    unsafe { memory::load_u32(crate::game_base() + BOX) }
}

pub fn local_record() -> u32 {
    let base = crate::game_base();
    let manager = unsafe { memory::load_u32(base + PLAYER_MANAGER) };
    if manager == 0 {
        return 0;
    }
    let get: unsafe extern "C" fn(u32) -> u32 =
        unsafe { core::mem::transmute(base + GET_LOCAL_RECORD) };
    unsafe { get(manager) }
}

pub fn is_charge_blade(record: u32) -> bool {
    record != 0 && unsafe { memory::load_u8(record + 0x4D4) == 14 }
}

pub fn is_guild(record: u32) -> bool {
    record != 0 && unsafe { memory::load_u8(record + 0x4D9) == 0 }
}

pub fn selected() -> bool {
    let equipment_box = current_box();
    equipment_box != 0 && unsafe { memory::read_u16(equipment_box + CURRENT_TAG_OFFSET) == CURRENT_TAG }
}

pub fn shows_four_g(record: u32) -> bool {
    is_charge_blade(record) && is_guild(record) && record == local_record() && selected()
}

pub fn set_selected(value: bool) {
    let equipment_box = current_box();
    if equipment_box != 0 && (value || selected()) {
        let tag = if value { CURRENT_TAG } else { 0 };
        unsafe { ptr::write_volatile((equipment_box + CURRENT_TAG_OFFSET) as *mut u16, tag) };
    }
}

fn set_row(equipment_box: u32, slot: u32) -> Option<u32> {
    (equipment_box != 0 && equipment_box == current_box() && slot < SET_COUNT)
        .then(|| equipment_box + SETS + SET_SIZE * slot)
}

fn is_marked(row: u32) -> bool {
    unsafe { memory::load_u8(row + SET_STYLE) == 0 && memory::load_u8(row + SET_TAG_OFFSET) == SET_TAG }
}

fn mark(row: u32, value: bool) {
    let address = row + SET_TAG_OFFSET;
    if value || unsafe { memory::load_u8(address) == SET_TAG } {
        unsafe { memory::write_u8(address, if value { SET_TAG } else { 0 }) };
    }
}

pub fn set_is_four_g(slot: u32) -> bool {
    set_row(current_box(), slot).is_some_and(is_marked)
}

crate::cb_hook! { 0x00141B70,
fn hook_reset(equipment_box: u32) -> u32, |original| {
    let result = unsafe { original(equipment_box) };
    if equipment_box != 0 && equipment_box == current_box() {
        set_selected(false);
        for slot in 0..SET_COUNT {
            mark(equipment_box + SETS + SET_SIZE * slot, false);
        }
    }
    result
}}

crate::cb_hook! { 0x00146CB8,
fn hook_register(equipment_box: u32, slot: u32) -> u32, |original| {
    let result = unsafe { original(equipment_box, slot) };
    if result == 1 {
        if let Some(row) = set_row(equipment_box, slot) {
            mark(row, shows_four_g(local_record()) && unsafe { memory::load_u8(row + SET_STYLE) == 0 });
        }
    }
    result
}}

crate::cb_hook! { 0x00146560,
fn hook_apply(equipment_box: u32, slot: u32) -> u32, |original| {
    let marked = set_row(equipment_box, slot).filter(|&row| {
        (0..7).any(|i| unsafe { memory::read_u16(row + SET_ITEMS + i * 2) != u16::MAX })
            && unsafe { Game::new(crate::game_base()).local_player().address() != 0 }
    }).map(is_marked);
    let result = unsafe { original(equipment_box, slot) };
    if let Some(marked) = marked {
        let record = local_record();
        set_selected(marked && is_charge_blade(record) && is_guild(record));
    }
    result
}}

crate::cb_hook! { 0x00147250,
fn hook_clear(equipment_box: u32, slot: u32) -> u32, |original| {
    let result = unsafe { original(equipment_box, slot) };
    if let Some(row) = set_row(equipment_box, slot) {
        mark(row, false);
    }
    result
}}

crate::cb_hook! { 0x001480B4,
fn hook_swap(equipment_box: u32, category: u32, left: u32, right: u32) -> u32, |original| {
    let rows = if category == 0 {
        set_row(equipment_box, left).zip(set_row(equipment_box, right))
    } else {
        None
    };
    let tags = rows.map(|(l, r)| (is_marked(l), is_marked(r)));
    let result = unsafe { original(equipment_box, category, left, right) };
    if let (Some((l, r)), Some((left, right))) = (rows, tags) {
        mark(l, right);
        mark(r, left);
    }
    result
}}

pub fn enable(base: u32) {
    forge::install_hook!(base, hook_reset);
    forge::install_hook!(base, hook_register);
    forge::install_hook!(base, hook_apply);
    forge::install_hook!(base, hook_clear);
    forge::install_hook!(base, hook_swap);
}
