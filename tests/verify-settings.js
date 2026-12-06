// 直接调用游戏使用的原生设置 ABI，验证即时保存和独立的启动快照。
const {fs,path,modulePath,run} = require('./host');
for (const [project, location] of [['Presentation-to-4G','PRESENTATION'], ['Moveset-to-4G','MOVESET']]) {
  const presentation = location === 'PRESENTATION';
  run('verify-settings-' + location.toLowerCase(), `
#![allow(dead_code, non_snake_case, non_upper_case_globals)]
extern crate self as forge;
${modulePath(project + '/src/config.rs','config')}
${modulePath(project + '/src/config_file.rs','config_file')}
${modulePath('shared/config_io.rs','config_io')}
${modulePath('shared/settings_menu.rs','settings_menu')}
${presentation ? modulePath('Presentation-to-4G/src/tasks.rs','tasks') : ''}
${modulePath(project + '/src/ui.rs','ui')}
use ui::${presentation ? 'cb4g_presentation_options_v1' : 'cb4g_moveset_options_v1'} as menu_query;
use config_io::${location} as LOCATION;
${fs.readFileSync(path.join(__dirname,'settings-host.rs'),'utf8')}
fn main() {
    check_reader(); check_storage(); check_roundtrip(config::Config::DEFAULT);
    assert_eq!(config::Config::parse(LOCATION.defaults).unwrap(), config::Config::DEFAULT);
    let mut custom = config::Config::DEFAULT; custom.enabled=false;
    ${presentation ? `
    assert_eq!(core::mem::offset_of!(config::Config, shield_thrust_duration),12);
    assert_eq!(core::mem::offset_of!(config::Config, shield_thrust_4g),228);
    custom.sounds=false; custom.patch_srq=false; custom.patch_pts=false; custom.volume_4a=-3.9;
    assert!(config::Config::DEFAULT.mute_aed_phial_blood);
    custom.mute_aed_phial_blood=false;
    assert!(config::Config::DEFAULT.phial_charge_cues);custom.phial_charge_cues=false;
    custom.effects=false; custom.shield_thrust=false; custom.shield_thrust_duration=19.5;
    assert!(!config::Config::DEFAULT.shield_thrust_4g);
    assert!(!config::Config::parse("[effects]\\nshield_thrust=true").unwrap().shield_thrust_4g);
    custom.shield_thrust_4g=true;
    for value in [false,true] {
        let c=config::Config::parse(&format!("[effects]\\nshield_thrust_4g={value}")).unwrap();
        assert_eq!(c.shield_thrust_4g,value);check_roundtrip(c);
    }
    assert!(config::Config::parse("[effects]\\nshield_thrust_4g=1").is_err());
    assert_eq!(config::Config::DEFAULT.four_g,config::FourGEffects{
        aed_explosion:true,saed_explosion:true,phial_attachment:false,ed_blast:false,aed_blast:false,saed_blast:false});
    for bits in 0..64 {
        let mut c=config::Config::DEFAULT;c.four_g=config::FourGEffects{
            aed_explosion:bits&1!=0,saed_explosion:bits&2!=0,phial_attachment:bits&4!=0,
            ed_blast:bits&8!=0,aed_blast:bits&16!=0,saed_blast:bits&32!=0};
        check_roundtrip(c);
    }
    custom.four_g=config::FourGEffects{aed_explosion:false,saed_explosion:false,phial_attachment:false,
        ed_blast:false,aed_blast:false,saed_blast:false};
    for value in ["true","false"] {
        let text=format!("[effects]\\nuse_4g_sequences={value}\\naed_4g_duration=82.5\\nsaed_4g_duration=0\\n[impacts]\\naed_hit_4g=true\\nsaed_ground_4g=true");
        let legacy=config::Config::parse(&text).unwrap();assert_eq!(legacy,config::Config::DEFAULT);
        let mut serialized=String::new();legacy.write_ini(&mut serialized).unwrap();
        assert!(serialized.contains("[4g_effects]"));
        for old in ["[impacts]","aed_hit_4g","saed_ground_4g","use_4g_sequences","aed_4g_duration","saed_4g_duration"]{assert!(!serialized.contains(old));}
    }
    for key in ["aed_explosion","saed_explosion","phial_attachment","ed_blast","aed_blast","saed_blast"] {
        assert!(config::Config::parse(&format!("[4g_effects]\\n{key}=1")).is_err());
        assert!(config::Config::parse(&format!("[effects]\\n{key}=true")).is_err());
    }
    for t in custom.action.iter_mut().chain(custom.burst.iter_mut()) {t.enabled=false;t.frame+=3.5;if t.duration_frames>0.0 {t.duration_frames=11.5;}}
    for bad in ["[action.17]", "[sounds]\\nvolume_4a=NaN", "[effects]\\nshield_thrust_duration=0", "[burst.0]\\nduration_frames=1", "[action.0]\\nframe=-1", "[action.0]\\nduration_frames=0", "[effects]\\naed_4g_duration=-1", "[effects]\\nsaed_4g_duration=NaN"] {assert!(config::Config::parse(bad).is_err(),"{bad}");}
    ` : `
    custom.styles.yellow_shield_aed=config::StyleSet::NONE; custom.styles.shield_multiplier=config::StyleSet::NONE;
    custom.styles.guard_performance=config::StyleSet::NONE;
    custom.styles.j_guard_aed=config::StyleSet::NONE; custom.aed_camera_shake=false; custom.rise_arts=false;
    let legacy=config::Config::parse("[styles]\\nrise_arts=none\\naed_camera_shake=6").unwrap();
    assert!(!legacy.rise_arts && legacy.aed_camera_shake);
    let explicit=config::Config::parse("[global]\\nrise_arts=true\\naed_camera_shake=false\\n[styles]\\nrise_arts=none\\naed_camera_shake=6").unwrap();
    assert!(explicit.rise_arts && !explicit.aed_camera_shake);
    custom.saed.enabled=false; custom.saed.effect_gear=4; custom.styles.hitdata=config::StyleSet::NONE; custom.styles.counter_morph_sword=config::StyleSet::ALL;
    custom.styles.gp_recoil=config::StyleSet::parse("0,6,7").unwrap();
    custom.styles.shield_thrust_yellow=config::StyleSet::parse("1,7").unwrap();
    custom.styles.guard_recoil_yellow=config::StyleSet::parse("2,6").unwrap();
    custom.styles.aed_followups=config::StyleSet::parse("3,5").unwrap();
    custom.styles.aed_recovery=config::StyleSet::parse("1,7").unwrap();
    custom.aed_recovery_frames[6]=43;
    for value in ["2","121","-1","1.5"] {assert!(config::Config::parse(&format!("[values]\\naed_recovery_frames={value}")).is_err());}
    for bad in ["[saed]\\neffect_gear=0", "[saed]\\nthird_hit=false", "[moveset]\\naed_shake_strength=256"] {assert!(config::Config::parse(bad).is_err());}
    `}
    check_roundtrip(custom);
    ${presentation ? '' : `
    let mut longest=custom;
    let many=config::StyleSet::parse("0,1,2,3,4,5,7").unwrap();
    longest.styles.yellow_shield_aed=many;longest.styles.gp_recoil=many;
    longest.styles.guard_performance=many;longest.styles.shield_thrust_yellow=many;
    longest.styles.guard_recoil_yellow=many;longest.styles.aed_followups=many;longest.styles.aed_recovery=many;
    longest.aed_recovery_frames.fill(120);check_roundtrip(longest);
    `}
    // 关闭插件时仍可配置。战斗逻辑继续读取启动快照。
    assert_eq!(menu_query(0,0,0), 0);
    file_bytes(b"[plugin]\\nenabled=false");
    let running=*config_file::initialize();
    ui::initialize(running);
    assert!(!running.enabled);
    let count = menu_query(0,0,0) as u32;
    assert_eq!(count, ${presentation ? 23 : 17});
    for index in 0..count {
        let row = menu_row(index);
        assert!(!path_text(row.label).is_empty());
        let _unit = path_text(row.unit);
        assert!(row.step > 0 && row.min <= menu_get(index) && menu_get(index) <= row.max);
        let help = menu_text(5,index);
        assert!(!help.contains(['/', '／']));
        let (zh,en) = help.split_once('\\n').unwrap();
        assert!(!zh.is_ascii() && en.is_ascii() && en.contains(' '), "{help}");
    }
    assert_eq!(menu_text(4,0), "${presentation ? '盾斧表现力变4G' : '盾斧派生变4G'}");
    assert!(menu_text(8,0).contains('\\n'));
    let mut all = Vec::new();
    for page in 0..${presentation ? 4 : 3} {
        let address = menu_query(9,page,0);
        assert_ne!(address, 0);
        let page = unsafe { &*(address as *const settings_menu::Page) };
        assert!(!page.rows().is_empty() && page.rows().len() <= 8);
        all.extend(page.rows().iter().copied());
    }
    all.sort_unstable();
    assert_eq!(all,(0..count as u8).collect::<Vec<_>>());
    for index in 0..count {
        let row = menu_row(index);
        if row.format == settings_menu::BOOL {
            let off = menu_text_for(7,index,0);
            let on = menu_text_for(7,index,1);
            assert!(!off.contains(['/', '／']) && !on.contains(['/', '／']));
            assert_ne!(off, on);
            assert!(off.contains('\\n') && on.contains('\\n'));
        }
    }
    assert_eq!(menu_query(9,${presentation ? 4 : 3},0), 0);
    assert_eq!(menu_query(3,count,1), 0);

    ${presentation ? `
    assert_eq!(menu_get(2),0);
    assert_eq!(menu_text_for(6,2,0),"GU");
    assert_eq!(menu_text_for(6,2,1),"4G");
    menu_set(19,-390);
    menu_set(9,2125);
    menu_set(8,1);
    menu_set(17,0);
    menu_set(18,0);
    for index in 0..6 { menu_set(index,0); }
    let mut se_index=0;
    let mut effect_index=0;
    for (group,tasks) in [(0,tasks::ACTION_TASKS),(1,tasks::BURST_ACTION_TASKS)] {
        for (index, task) in tasks.iter().enumerate() {
            let frame=(group*20+index) as i32 * 100 + 125;
            let (selector,choice) = match task.action {
                tasks::TaskAction::PlaySe { request_id, .. } => {
                    let choice=se_index; se_index+=1;
                    menu_set(20,choice);
                    assert!(menu_text(6,20).contains(&format!("0x{request_id:X}")));
                    menu_set(21,0);
                    menu_set(22,frame);
                    (20,choice)
                }
                tasks::TaskAction::CreateShieldEffect { effect_id, .. } => {
                    let choice=effect_index; effect_index+=1;
                    menu_set(10,choice);
                    assert!(menu_text(6,10).contains(&format!("{effect_id:X}")));
                    menu_set(11,0);
                    menu_set(12,frame);
                    menu_set(13,1735);
                    (10,choice)
                }
            };
            assert_eq!(menu_get(selector),choice);
            let saved=saved_config();
            let record=if group==0 { saved.action[index] } else { saved.burst[index] };
            assert_eq!(record.frame, frame as f32 / 100.0);
            assert!(!record.enabled);
            assert_eq!(record.duration_frames, if selector==10 { 17.35 } else { 0.0 });
        }
    }
    let saved=saved_config();
    assert_eq!((se_index,effect_index),(13,4));
    assert!(menu_text_for(7,20,10).contains("including empty phials"));
    assert_ne!(menu_text_for(7,10,2),menu_text_for(7,10,3));
    assert_eq!(saved.volume_4a,-3.9);
    assert_eq!(saved.shield_thrust_duration,21.25);
    assert!(!saved.mute_aed_phial_blood && !saved.phial_charge_cues && saved.shield_thrust_4g);
    assert_eq!(saved.four_g,custom.four_g);
    assert_eq!(menu_query(3,9,0),0);
    ` : `
    assert_eq!(menu_text(6,0),"4G");
    assert_eq!(menu_text_for(6,0,0),"公会");
    assert_ne!(menu_text_for(7,0,0),menu_text_for(7,0,6));
    assert_eq!(menu_get(0),6);
    let before=STORAGE.with(|s|s.borrow().writes);
    menu_set(0,7);
    assert_eq!(menu_text(6,0),"预留风格槽");
    assert_eq!(STORAGE.with(|s|s.borrow().writes),before);
    menu_set(2,3);
    menu_set(12,0);
    menu_set(14,0);
    for index in [4,6,7,8,9,15] { menu_set(index,1); }
    menu_set(16,32);
    menu_set(0,6);
    assert_eq!((menu_get(12),menu_get(14)),(0,0));
    menu_set(5,0);
    let saved=saved_config();
    assert_eq!(saved.saed.effect_gear,3);
    assert!(!saved.aed_camera_shake && !saved.rise_arts);
    assert!(saved.styles.hitdata.contains(6) && !saved.styles.hitdata.contains(7));
    assert!(saved.styles.gp_recoil.contains(6) && saved.styles.gp_recoil.contains(7));
    for set in [saved.styles.shield_thrust_yellow,saved.styles.guard_recoil_yellow,saved.styles.aed_followups,saved.styles.aed_recovery,saved.styles.counter_morph_sword] {
        assert!(set.contains(7) && !set.contains(6));
    }
    assert!(saved.styles.j_guard_aed.is_empty());
    assert!(saved.styles.guard_performance.is_empty());
    assert_eq!(saved.aed_recovery_frames[7],32);
    assert_eq!(saved.aed_recovery_frames[6],20);
    assert_eq!(menu_query(3,16,121),0);
    `}
    assert_eq!(*config_file::get(),running);
    assert_eq!(LOCATION.load(config::Config::DEFAULT,config::Config::parse),saved);
    let current = menu_get(${presentation ? 19 : 2});
    STORAGE.with(|s|s.borrow_mut().open_error=true);
    assert_eq!(menu_query(3,${presentation ? 19 : 2},${presentation ? -700 : 4}),0);
    assert_eq!(menu_get(${presentation ? 19 : 2}),current);
    assert!(!saved.enabled);
    assert_eq!(saved_config(),saved);
    STORAGE.with(|s|{let s=s.borrow();assert_eq!((s.handles,s.active_mounts),(0,0));assert!(s.mounts>0&&s.commits>0);});
    check_save_errors();
    println!("PASS: ${project} ${presentation ? 4 : 3} pages, value-specific descriptions and savedata");
}
`);
}
