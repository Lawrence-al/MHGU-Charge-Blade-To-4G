//! 原生设置菜单修改存档中的配置副本。风格选择只决定编辑哪一组参数。
use core::{ffi::CStr, sync::atomic::{AtomicU8, Ordering::Relaxed}};
use forge::os::sync::OnceLock;

use crate::{
    config::{Config, StyleSet}, config_file,
    settings_menu::{self, Choice, Editor, Page, Row, READ, VALUE_HELP, VALUE_TEXT, WRITE},
};

const NAME: &CStr = c"盾斧派生变4G";
const INTRO: &CStr = c"按风格配置派生，保存后重启游戏生效。\nSet follow-ups by style. Save and restart.";
static PAGES: [Page; 3] = [
    Page::new(&[0, 6, 7, 10, 3, 4, 5, 15]),
    Page::new(&[11, 13, 8, 9, 16]),
    Page::new(&[1, 2, 14, 12]),
];
static CONFIG: OnceLock<Editor<Config>> = OnceLock::new();
static STYLE: AtomicU8 = AtomicU8::new(6);

static STYLES: [Choice; StyleSet::COUNT as usize] = [
    Choice::new(c"公会", c"编辑公会风格的派生配置。\nEdit Guild follow-ups."),
    Choice::new(c"强袭", c"编辑公会风格的派生配置。\nEdit Striker follow-ups."),
    Choice::new(c"空战", c"编辑空战风格的派生配置。\nEdit Aerial follow-ups."),
    Choice::new(c"武士道", c"编辑武士道风格的派生配置。\nEdit Adept follow-ups."),
    Choice::new(c"炼金", c"编辑炼金风格的派生配置。\nEdit Alchemy follow-ups."),
    Choice::new(c"勇气", c"编辑勇气风格的派生配置。\nEdit Valor follow-ups."),
    Choice::new(c"4G", c"编辑 4G 风格的派生配置。\nEdit 4G follow-ups."),
    Choice::new(c"预留风格槽", c"编辑游戏预留的第八个风格配置（风格槽编号为7）。\nEdit reserved style slot 7."),
];
static GEARS: [Choice; 4] = [
    Choice::new(c"档位 1", c"有瓶超解使用特效档位 1。\nLoaded SAED uses VFX tier 1."),
    Choice::new(c"档位 2", c"有瓶超解使用默认特效档位 2（原GU的5瓶特效）。\nLoaded SAED uses default tier 2, GU's five-phial effect."),
    Choice::new(c"档位 3", c"有瓶超解使用特效档位 3。\nLoaded SAED uses VFX tier 3."),
    Choice::new(c"档位 4", c"有瓶超解使用特效档位 4（原GU的10瓶特效）。\nLoaded SAED uses tier 4, GU's ten-phial effect."),
];

const FEATURE_ROWS: &[(&str, Row)] = &[
    ("yellow_shield_aed", Row::toggle(c"黄盾动作变4G大解动作", c"配置原盾突或防御后的剑插盾前置接黄盾动作变为可接大解、超解和上红盾\nAfter shield thrust or guard, the yellow-shield setup leads to AED, SAED, or red shield.")
        .outcomes(c"保持原剑插盾前置派生黄盾。\nKeep yellow shield after the sword-in-shield setup.", c"剑插盾前置接黄盾改为可接大解、超解或上红盾。\nThe sword-in-shield setup leads to AED, SAED, or red shield.")),
    ("gp_recoil", Row::toggle(c"GP 防御时后退", c"配置GP防御成功时，继续变形还是进入后退防御后退动作。\nChoose morphing or recoil after a successful GP.")
        .outcomes(c"GP防御成功时可继续变形。\nKeep morphing after a successful GP.", c"GP防御成功时进入防御后退动作（狩技突破限制不受影响）。\nRecoil on a successful GP. Limit Breaker is unaffected.")),
    ("guard_performance", Row::toggle(c"4G 防御性能", c"配置基础防性区间和GP防性增加\nSet guard thresholds and the GP bonus.")
        .outcomes(c"防性按GU判定。白盾普通防御：15中退 40大退，红盾普通防御：25中退 50大退，GP时防性不变。\nGU guard. White 15 medium, 40 heavy. Red 25 medium, 50 heavy. GP adds 0.", c"防性按4G判定。白盾普通防御：15中退 40大退，红盾普通防御：40中退 50大退，GP时防性阈值再增加10\n4G guard. White 15 medium, 40 heavy. Red 40 medium, 50 heavy. GP adds 10.")),
    ("shield_thrust_yellow", Row::toggle(c"盾突派生黄盾动作", c"配置盾突后按 X+A 派生原版黄盾动作。\nX+A after shield thrust opens the GU yellow-shield route.")
        .outcomes(c"盾突后沿用原派生。\nKeep native shield thrust follow-ups.", c"开启盾突后按 X+A 派生原版黄盾动作。\nX+A after shield thrust opens the GU yellow-shield route.")),
    ("guard_recoil_yellow", Row::toggle(c"防御后退派生黄盾动作", c"配置防御小 中后退时按 X+A 派生原版黄盾动作。\nX+A after light or medium recoil opens the GU yellow-shield route.")
        .outcomes(c"防御后退沿用原派生。\nKeep native guard recoil follow-ups.", c"开启防御小 中退时按X+A 派生原版黄盾动作。\nX+A after light or medium recoil opens the GU yellow-shield route.")),
    ("aed_followups", Row::toggle(c"追加大解可派生动作", c"配置此风格的追加大姐可派生动作，与该风格的斧竖劈派生一致。\nMatch this style's AED follow-ups to Axe Overhead Slash.")
        .outcomes(c"大姐沿用原派生，原本部分风格进入大姐后只能派生红盾。\nKeep GU AED follow-ups. Some styles only get red shield.", c"追加大姐可派生动作，与该风格的斧竖劈派生一致。\nAdd Axe Overhead Slash follow-ups to AED.")),
    ("aed_recovery", Row::toggle(c"大姐拆盾变斧收招", c"配置大姐结束后衔接斧形态收招，类似于荒野。\nUse Wilds-style axe recovery after AED.")
        .outcomes(c"大姐继续拆盾挨打。\nSplit back into sword and shield after AED and get hit.", c"大姐拆盾变为斧形态收招，类似于荒野。斧形态收招动作的派生取决于大姐追加派生是否开启。\nUse Wilds-style axe recovery. Routes depend on the extra AED follow-up setting.")),
    ("j_guard_aed", Row::toggle(c"J 防派生黄盾动作", c"配置J 防后按 X+A 派生原版黄盾动作。\nX+A after an Adept guard opens the GU yellow-shield route.")
        .outcomes(c"J 防成功后沿用原派生。\nKeep native Adept guard follow-ups.", c"开启J 防后按 X+A 派生原版黄盾动作。\nX+A after an Adept guard opens the GU yellow-shield route.")),
    ("shield_multiplier", Row::toggle(c"红蓝盾伤害补正", c"配置红蓝盾状态下斧模式动作值补正。\nSet axe motion value bonuses for red and blue shields.")
        .outcomes(c"红蓝盾1.15倍补正，黄盾1.0倍补正，强袭风格红盾1.2倍补正。\nRed and blue 1.15x, yellow 1.0x. Striker red 1.2x.", c"所有风格红蓝盾1.2 倍补正，黄盾保持1.0倍补正不变。\nRed and blue 1.2x and yellow 1.0x for all styles.")),
    ("aed_camera_shake", Row::toggle(c"大姐瓶爆震屏（全风格）", c"配置所有风格大姐瓶爆时启用镜头震动参数。\nSet AED phial camera shake in all styles.")
        .outcomes(c"大姐瓶爆震动参数为GU的15。\nGU AED shake strength 15.", c"大姐瓶爆震动参数为4G的20。\n4G AED shake strength 20.")),
    ("hitdata", Row::toggle(c"斧模式动作值增加", c"配置斧模式动作值。\nSet axe motion values.")
        .outcomes(c"使用GU斧模式动作值。\nUse GU axe motion values.", c"使用4G斧模式动作值（其中二解动作值由20 45改为20 60，而4G原版为15 80）。\nUse 4G axe values. ED II changes from 20 and 45 to 20 and 60. Original 4G is 15 and 80.")),
    ("rise_arts", Row::toggle(c"追加崛起狩技（全风格）", c"所有风格追加崛起盾斧虫技到GU盾斧狩技菜单。\nAdd Rise Charge Blade arts to the GU list in all styles.")
        .outcomes(c"不追加崛起虫技\nSkip Rise arts.", c"追加崛起虫技到GU狩技菜单，所需能量与绝对回避一致，为250。\nAdd Rise arts to the GU list. Cost 250, same as Absolute Evasion.")),
    ("counter_morph_sword", Row::toggle(c"反击特化变形斩", c"配置反击特化变形斩\nSet Counter Morph Slash.")
        .outcomes(c"关闭反击特化变形斩。\nDisable Counter Morph Slash.", c"变形斩（斧变剑）使用反击特化变形斩（斧变剑），GP成功时不会增加后续伤害。\nUse Counter Morph Slash from axe to sword. A successful GP grants no damage bonus.")),
];

const FIRST_FEATURE_ROW: usize = 3;
const AED_CAMERA_SHAKE_ROW: usize = 12;
const RISE_ARTS_ROW: usize = 14;
const RECOVERY_ROW: usize = FIRST_FEATURE_ROW + FEATURE_ROWS.len();

const fn rows() -> [Row; RECOVERY_ROW + 1] {
    let mut rows = [const { Row::toggle(c"", c"") }; RECOVERY_ROW + 1];
    rows[0] = Row::integer(c"选择要编辑的风格", c"切换下方参数配置的适用风格。\nChoose the style to configure.", 0, StyleSet::COUNT as i32 - 1);
    rows[1] = Row::toggle(c"超解变4G （全风格）", c"所有风格超解追加第三下下砸伤害、瓶伤变4G和逐瓶爆炸。\nAll styles get a third SAED slam hit, 4G phial damage, and separate phial blasts.")
        .outcomes(c"各风格继续使用超高出力属性解放按错斩。\nKeep GU's accidental SAED in all styles.", c"所有风格超解追加第三下下砸伤害（动作值100）、瓶伤变4G和逐瓶爆炸。\nAll styles get a third SAED slam hit at 100 MV, 4G phial damage, and separate phial blasts.");
    rows[2] = Row::integer(c"超解瓶爆特效档位（全风格）", c"设置所有风格的超解逐瓶爆炸特效的档位。\nSet SAED per-phial VFX tier for all styles.", 1, 4);
    let mut index = 0;
    while index < FEATURE_ROWS.len() {
        rows[FIRST_FEATURE_ROW + index] = FEATURE_ROWS[index].1;
        index += 1;
    }
    rows[RECOVERY_ROW] = Row::integer(c"大姐后斧收招动作速度", c"设定大姐后斧形态收招整体动作帧数的长短，需要开启大姐拆盾变斧收招。\nSet recovery length in frames. Requires axe recovery after AED.", 3, 120);
    rows
}

static ROWS: [Row; RECOVERY_ROW + 1] = rows();

pub fn initialize(config: Config) {
    CONFIG.get_or_init(|| Editor::new(config));
}

#[unsafe(no_mangle)]
pub extern "C" fn cb4g_moveset_options_v1(op: u32, index: u32, value: i32) -> usize {
    let editor = CONFIG.get();
    if let Some(data) = settings_menu::metadata(&ROWS, &PAGES, NAME, INTRO, editor.is_some(), op, index, value) {
        return data;
    }
    let Some(editor) = editor else { return 0 };
    let index = index as usize;
    let Some(row) = ROWS.get(index) else { return 0 };
    let style = STYLE.load(Relaxed);
    if matches!(op, VALUE_TEXT | VALUE_HELP) {
        return match index {
            0 => STYLES.get(value as usize),
            // Signed saturating subtraction emits QADD on ARM32, which traps
            // in Ryujinx Canary 1.3.110 when this row is first painted.
            2 if value > 0 => GEARS.get(value as usize - 1),
            _ => None,
        }.map_or(0, |choice| choice.query(op));
    }
    let write = op == WRITE && row.accepts(value);
    if index == 0 {
        return match op {
            READ => style as usize,
            WRITE if write => { STYLE.store(value as u8, Relaxed); 1 }
            _ => 0,
        };
    }
    if op != READ && !write { return 0; }
    editor.with(|current| {
        let mut next = *current;
        let value = write.then_some(value);
        let read = match index {
            1 => {
                if let Some(v) = value { next.saed.enabled = v != 0; }
                usize::from(next.saed.enabled)
            }
            2 => {
                if let Some(v) = value { next.saed.effect_gear = v as u8; }
                next.saed.effect_gear as usize
            }
            AED_CAMERA_SHAKE_ROW | RISE_ARTS_ROW => {
                let enabled = if index == AED_CAMERA_SHAKE_ROW {
                    &mut next.aed_camera_shake
                } else {
                    &mut next.rise_arts
                };
                if let Some(v) = value { *enabled = v != 0; }
                usize::from(*enabled)
            }
            RECOVERY_ROW => {
                let frames = &mut next.aed_recovery_frames[style as usize];
                if let Some(v) = value { *frames = v as u16; }
                *frames as usize
            }
            index => {
                let set = next.styles.feature(FEATURE_ROWS[index - FIRST_FEATURE_ROW].0).unwrap();
                if let Some(v) = value { set.set(style, v != 0); }
                usize::from(set.contains(style as u16))
            }
        };
        match op {
            READ => read,
            WRITE if write => usize::from(settings_menu::commit(current, next, config_file::save)),
            _ => 0,
        }
    })
}
