//! 表现力 INI 的原生菜单。选择任务只改变本页编辑的记录。
use core::{ffi::CStr, sync::atomic::{AtomicU8, Ordering::Relaxed}};
use forge::os::sync::OnceLock;

use crate::{
    config::{Config, TaskSettings}, config_file,
    settings_menu::{self, Choice, Editor, Page, Row, READ, VALUE_HELP, VALUE_TEXT, WRITE},
};

const NAME: &CStr = c"盾斧表现力变4G";
const INTRO: &CStr = c"配置盾斧音效与特效。保存后重启生效。\nSet Charge Blade sound and effects. Save and restart.";
static PAGES: [Page; 4] = [
    Page::new(&[0, 1, 2, 3, 4, 5]),
    Page::new(&[6, 7, 8, 9, 10, 11, 12, 13]),
    Page::new(&[14, 15, 16, 17, 18, 19]),
    Page::new(&[20, 21, 22]),
];
static CONFIG: OnceLock<Editor<Config>> = OnceLock::new();
static EFFECT_TASK: AtomicU8 = AtomicU8::new(0);
static SOUND_TASK: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy)]
enum TaskSlot {
    Action(usize),
    Burst(usize),
}

impl TaskSlot {
    fn settings(self, config: &mut Config) -> &mut TaskSettings {
        match self {
            Self::Action(index) => &mut config.action[index],
            Self::Burst(index) => &mut config.burst[index],
        }
    }
}

use TaskSlot::{Action, Burst};
static EFFECTS: [(Choice, TaskSlot); 4] = [
    (Choice::new(c"动作 0   258 259", c"大姐盾牌上添加闪电特效。\nAdd lightning to the shield during AED."), Action(0)),
    (Choice::new(c"动作 1   262 263", c"超解盾牌上添加闪电特效。\nAdd lightning to the shield during SAED."), Action(1)),
    (Choice::new(c"准备 3   258 259", c"剑大姐前置动作添加闪电特效，默认 26 帧触发。\nAED sword prep lightning defaults to frame 26."), Burst(3)),
    (Choice::new(c"准备 4   258 259", c"斧大姐前置动作添加闪电特效，默认 50 帧触发。\nAED axe prep lightning defaults to frame 50."), Burst(4)),
];
static SOUNDS: [(Choice, TaskSlot); 13] = [
    (Choice::new(c"动作 2 0x4A", c"大姐变体 1 7 的起播声。\nAED startup sound for variants 1 and 7."), Action(2)),
    (Choice::new(c"动作 3 0x56", c"大姐变体 1 7 的停止请求。\nAED stop request for variants 1 and 7."), Action(3)),
    (Choice::new(c"动作 4 0x56", c"超解变体 2 4 9 的停止请求。\nSAED stop request for variants 2, 4 and 9."), Action(4)),
    (Choice::new(c"动作 5 0x4B", c"大姐变体 1 7 的落地音效。\nAED landing sound for variants 1 and 7."), Action(5)),
    (Choice::new(c"动作 6 0x43", c"大姐变体 0 6 的原版匹配音。\nNative AED sound for variants 0 and 6."), Action(6)),
    (Choice::new(c"动作 7 0x45", c"超解变体 2 3 8 9 的 0x45。\nSAED 0x45 for variants 2, 3, 8 and 9."), Action(7)),
    (Choice::new(c"动作 8 0x54", c"超解变体 2 9 的 0x54 请求。\nSAED 0x54 request for variants 2 and 9."), Action(8)),
    (Choice::new(c"动作 9 0x55", c"超解变体 2 9 的冲击音效。\nSAED impact sound for variants 2 and 9."), Action(9)),
    (Choice::new(c"动作 10 0x4B", c"超解变体 2 9 的第二条冲击音。\nSecond SAED impact sound for variants 2 and 9."), Action(10)),
    (Choice::new(c"动作 11 0x43", c"超解变体 3 8 的 0x43。\nSAED 0x43 for variants 3 and 8."), Action(11)),
    (Choice::new(c"准备 0 0x4C", c"前置变体 0 7 的音效，无瓶也可触发。\nPrep sound for variants 0 and 7, including empty phials."), Burst(0)),
    (Choice::new(c"准备 1 0x4A", c"有瓶前置变体 2 4 的 0x4A。\nLoaded prep 0x4A for variants 2 and 4."), Burst(1)),
    (Choice::new(c"准备 2 0x4A", c"有瓶前置其余变体的 0x4A。\n0x4A for other loaded prep variants."), Burst(2)),
];

const SCALE: i32 = 100;
const EFFECT_SELECT: usize = 10;
const SOUND_SELECT: usize = 20;

const fn frames(label: &'static CStr, help: &'static CStr, min: i32) -> Row {
    Row::new(label, help, c" 帧", min, 10000 * SCALE, SCALE, 2)
}

static ROWS: &[Row] = &[
    Row::toggle(c"大姐命中和砸地特效追加", c"大姐命中和砸地特效追加\nAdd AED hit and ground VFX.")
        .outcomes(c"大姐命中和砸地无特效\nNo AED hit or ground VFX.", c"大姐命中和砸地追加4G特效(005 后段)。\nUse the 4G 005 tail on AED hits and ground slams."),
    Row::toggle(c"超解砸地特效追加", c"超解砸地特效追加。\nAdd SAED ground slam VFX.")
        .outcomes(c"超解砸地无特效。\nNo SAED ground slam VFX.", c"超解砸地追加4G砸地特效(103后段)。\nAdd the 4G 103 tail to SAED ground slams."),
    Row::toggle(c"瓶附加特效", c"配置瓶附加在怪物身上的特效。\nSet phial attachment VFX on monsters.")
        .outcomes(c"瓶附加特效使用 GU 特效。\nUse GU phial attachment VFX.", c"瓶附加特效 4G 特效(002)。\nUse 4G 002 phial attachment VFX.")
        .names(c"GU", c"4G"),
    Row::toggle(c"一解 二解瓶爆特效", c"配置一解 二解瓶爆特效。\nSet ED I and II phial blast VFX.")
        .outcomes(c"一解 二解瓶爆特效使用 GU 特效。\nUse GU ED I and II phial blasts.", c"一解 二解瓶爆特效使用 4G 的(003 008)。\nUse 4G 003 or 008 for ED I and II phial blasts.")
        .names(c"GU", c"4G"),
    Row::toggle(c"大姐瓶爆特效", c"配置大解瓶爆特效。\nSet AED phial blast VFX.")
        .outcomes(c"大解瓶爆特效使用 GU 特效。\nUse GU AED phial blasts.", c"大解瓶爆特效使用 4G 特效(006 009)。\nUse 4G 006 or 009 for AED phial blasts.")
        .names(c"GU", c"4G"),
    Row::toggle(c"超解瓶爆特效", c"配置超解瓶爆特效。\nSet SAED phial blast VFX.")
        .outcomes(c"超解瓶爆特效使用 GU 特效。\nUse GU SAED phial blasts.", c"超解瓶爆特效使用 4G 特效(107)。\nUse 4G 107 for SAED phial blasts.")
        .names(c"GU", c"4G"),
    Row::toggle(c"全部特效总开关", c"本页所有特效的总开关\nToggle all effects on this page.")
        .outcomes(c"关闭追加的特效。\nDisable added VFX.", c"启用追加的特效。\nEnable added VFX."),
    Row::toggle(c"红蓝盾盾突特效音效", c"红蓝盾盾突触发闪电特效和4G音效。\nLightning and 4G sound on red or blue shield thrusts.")
        .outcomes(c"红蓝盾盾突无额外的特效音效。\nNo extra VFX or sound on red or blue shield thrusts.", c"红蓝盾盾突触发闪电特效和4G音效。\nLightning and 4G sound on red or blue shield thrusts."),
    Row::toggle(c"盾突特效变4G", c"开启红蓝盾盾突特效音效时，特效使用 4G 盾突特效。\nUse 4G VFX when red or blue shield thrust effects are on.")
        .outcomes(c"盾突使用 GU 闪电特效。\nUse GU shield thrust lightning.", c"盾突使用 4G 盾突特效( 105 )。\nUse 4G 105 shield thrust VFX.")
        .names(c"GU", c"4G"),
    frames(c"盾突特效时长", c"设置 GU 或 4G 盾突特效的持续帧。\nSet GU or 4G thrust VFX duration in frames.", 10),
    Row::integer(c"选择要编辑的盾牌闪电特效", c"选择要编辑的特效任务。\nChoose an effect task.", 0, EFFECTS.len() as i32 - 1),
    Row::toggle(c"特效是否启用", c"开关所选特效任务。\nToggle this effect task.")
        .outcomes(c"跳过这一条定时特效。\nSkip this timed effect.", c"符合阶段与动作变体时运行本条。\nPlay when the phase and move variant match."),
    frames(c"特效触发帧", c"所选特效在这一帧触发。\nFrame that triggers this effect.", 0),
    frames(c"特效持续帧", c"设置所选任务的原版特效时长。\nSet this native effect's duration.", 10),
    Row::toggle(c"全部音效总开关", c"本页音效配置总开关\nToggle this page's sound changes.")
        .outcomes(c"音效更改关闭\nDisable sound changes.", c"音效更改开启\nEnable sound changes."),
    Row::toggle(c"公共音效参数修改 SRQ", c"修改一些音效的音量等等，与4G保持一致。\nMatch volume and other sound settings to 4G.")
        .outcomes(c"保留 GU 盾斧表的音量和请求。\nKeep GU Charge Blade volumes and sound requests.", c"启用 0x4A 音量及盾斧声音请求修订。\nUpdate 0x4A volume and Charge Blade sound requests."),
    Row::toggle(c"特效的伴生音效修改 PTS", c"更改解放斩的闪电特效和其它特效的伴生音效\nChange sounds paired with discharge lightning and other VFX.")
        .outcomes(c"保留特效的原版伴生声。\nKeep the native sounds paired with effects.", c"闪电特效和其它特效的伴生音效变为4G。\nUse 4G sounds for lightning and other VFX."),
    Row::toggle(c"瓶爆飙血音效屏蔽", c"瓶爆既有爆炸音效又有飙血音效，可以屏蔽飙血音效，只保留爆炸音效\nMute phial blood-hit sounds and keep the blast sound.")
        .outcomes(c"瓶爆命中时保留公共飙血音效。\nKeep the shared blood-hit sound on phial hits.", c"瓶爆命中时屏蔽公共飙血音效。\nMute the shared blood-hit sound on phial hits."),
    Row::toggle(c"黄红瓶积蓄音效修改", c"瓶蓄到黄或红时播放音效更改为4G。\nUse 4G yellow and red phial charge sounds.")
        .outcomes(c"沿用原版的 0x4D音效。\nUse the native 0x4D sound.", c"黄红充能光用 0 dB 的 0x57音效（即提高了音量）。\nUse louder 0x57 at 0 dB on yellow or red charge flashes."),
    Row::new(c"0x4A 音效音量修改", c"调整音效请求 0x4A 的音量。\nSet the volume of sound request 0x4A.", c" dB", -96 * SCALE, 12 * SCALE, 10, 2),
    Row::integer(c"音效任务", c"选择要编辑的音效任务。\nChoose a sound task.", 0, SOUNDS.len() as i32 - 1),
    Row::toggle(c"启用音效任务", c"开关所选音效任务。\nToggle this sound task.")
        .outcomes(c"跳过这一条定时音效。\nSkip this timed sound.", c"符合阶段与动作变体时提交音效。\nQueue sound when the phase and move variant match."),
    frames(c"音效触发帧", c"所选音效在这一帧触发。\nFrame that triggers this sound.", 0),
];

enum Field<'a> {
    Toggle(&'a mut bool),
    Fixed(&'a mut f32),
}

use Field::{Fixed, Toggle};

impl Field<'_> {
    fn access(self, value: Option<i32>) -> i32 {
        match self {
            Toggle(field) => {
                if let Some(v) = value { *field = v != 0; }
                i32::from(*field)
            }
            Fixed(field) => {
                if let Some(v) = value { *field = v as f32 / SCALE as f32; }
                let scaled = *field * SCALE as f32;
                (scaled + if scaled < 0.0 { -0.5 } else { 0.5 }) as i32
            }
        }
    }
}

fn field(config: &mut Config, index: usize) -> Field<'_> {
    match index {
        0 => Toggle(&mut config.four_g.aed_explosion),
        1 => Toggle(&mut config.four_g.saed_explosion),
        2 => Toggle(&mut config.four_g.phial_attachment),
        3 => Toggle(&mut config.four_g.ed_blast),
        4 => Toggle(&mut config.four_g.aed_blast),
        5 => Toggle(&mut config.four_g.saed_blast),
        6 => Toggle(&mut config.effects),
        7 => Toggle(&mut config.shield_thrust),
        8 => Toggle(&mut config.shield_thrust_4g),
        9 => Fixed(&mut config.shield_thrust_duration),
        11..=13 => {
            let task = EFFECTS[EFFECT_TASK.load(Relaxed) as usize].1.settings(config);
            match index {
                11 => Toggle(&mut task.enabled),
                12 => Fixed(&mut task.frame),
                _ => Fixed(&mut task.duration_frames),
            }
        }
        14 => Toggle(&mut config.sounds),
        15 => Toggle(&mut config.patch_srq),
        16 => Toggle(&mut config.patch_pts),
        17 => Toggle(&mut config.mute_aed_phial_blood),
        18 => Toggle(&mut config.phial_charge_cues),
        19 => Fixed(&mut config.volume_4a),
        21..=22 => {
            let task = SOUNDS[SOUND_TASK.load(Relaxed) as usize].1.settings(config);
            if index == 21 { Toggle(&mut task.enabled) } else { Fixed(&mut task.frame) }
        }
        _ => unreachable!(),
    }
}

pub fn initialize(config: Config) {
    CONFIG.get_or_init(|| Editor::new(config));
}

#[unsafe(no_mangle)]
pub extern "C" fn cb4g_presentation_options_v1(op: u32, index: u32, value: i32) -> usize {
    let editor = CONFIG.get();
    if let Some(data) = settings_menu::metadata(ROWS, &PAGES, NAME, INTRO, editor.is_some(), op, index, value) {
        return data;
    }
    let Some(editor) = editor else { return 0 };
    let index = index as usize;
    let Some(row) = ROWS.get(index) else { return 0 };
    let write = op == WRITE && row.accepts(value);
    let selector = match index {
        EFFECT_SELECT => Some((&EFFECT_TASK, EFFECTS.as_slice())),
        SOUND_SELECT => Some((&SOUND_TASK, SOUNDS.as_slice())),
        _ => None,
    };
    if let Some((selection, choices)) = selector {
        return match op {
            READ => selection.load(Relaxed) as usize,
            WRITE if write => { selection.store(value as u8, Relaxed); 1 }
            VALUE_TEXT | VALUE_HELP => choices.get(value as usize).map_or(0, |(choice, _)| choice.query(op)),
            _ => 0,
        };
    }

    match op {
        READ => editor.with(|current| field(current, index).access(None) as u32 as usize),
        WRITE if write => editor.with(|current| {
            let mut next = *current;
            field(&mut next, index).access(Some(value));
            usize::from(settings_menu::commit(current, next, config_file::save))
        }),
        _ => 0,
    }
}
