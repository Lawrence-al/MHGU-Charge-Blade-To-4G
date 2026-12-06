// 运行真实原生设置回调。替身只提供互斥锁和 NN 文件系统。
use std::{cell::RefCell, collections::BTreeMap, ffi::{CStr, c_char, c_void}};

#[derive(Default)]
struct Storage {
    files: BTreeMap<String, Vec<u8>>,
    reads: usize, writes: usize, closes: usize, mounts: usize,
    active_mounts: usize, handles: usize, commits: usize, commit_error: bool,
    open_error: bool, read_error: bool, size_error: bool, write_error: bool, create_error: bool,
    negative_size: bool, mount_error: bool,
}
thread_local! { static STORAGE: RefCell<Storage> = RefCell::new(Storage::default()); }
#[macro_export] macro_rules! error { ($($arg:tt)*) => {{ let _ = format!($($arg)*); }}; }
pub mod log { pub mod prelude { pub use crate::error; pub use crate::error as info; pub use crate::error as warn; } }
pub mod os { pub mod sync {
    pub use std::sync::{LazyLock, OnceLock};
    pub struct Mutex(std::sync::Mutex<()>);
    impl Mutex { pub fn new() -> Self { Self(std::sync::Mutex::new(())) } }
    pub struct ScopedLock<'a>(#[allow(dead_code)] std::sync::MutexGuard<'a, ()>);
    impl<'a> ScopedLock<'a> { pub fn new(m: &'a Mutex) -> Self { Self(m.0.lock().unwrap()) } }
} }
fn path_text(p: *const c_char) -> String { unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned() }
fn saved_path() -> String { LOCATION.save_path.to_str().unwrap().to_owned() }
fn file_bytes(bytes: &[u8]) {
    STORAGE.with(|s| {let mut s=s.borrow_mut();*s=Storage::default();s.files.insert(saved_path(),bytes.to_vec());});
}
#[unsafe(export_name="forge_fs_mountSaveData")]
extern "C" fn mount()->bool {
    STORAGE.with(|s|{let mut s=s.borrow_mut();s.mounts+=1;if s.mount_error{false}else{s.active_mounts+=1;true}})
}
#[unsafe(export_name="forge_fs_unmountSaveData")]
extern "C" fn unmount(){STORAGE.with(|s|{let mut s=s.borrow_mut();assert_eq!(s.handles,0);assert!(s.active_mounts>0);s.active_mounts-=1;});}
#[unsafe(export_name="_ZN2nn2fs14CommitSaveDataEPKc")]
extern "C" fn commit(name:*const c_char)->u32 {
    assert_eq!(path_text(name),"savedata");STORAGE.with(|s|{let mut s=s.borrow_mut();assert_eq!(s.handles,0);assert!(s.active_mounts>0);s.commits+=1;u32::from(s.commit_error)})
}
#[unsafe(export_name="_ZN2nn2fs8OpenFileEPNS0_10FileHandleEPKci")]
extern "C" fn open(handle:*mut u32,path:*const c_char,mode:i32)->u32 {
    assert!(path_text(path).starts_with("savedata:/"),"SDK write-open on app:/ causes the reported Abort");
    assert_eq!(path_text(path),saved_path());assert!([1,6].contains(&mode));
    STORAGE.with(|s|{let mut s=s.borrow_mut();assert_eq!(s.active_mounts,1);
        if s.open_error{1}else if !s.files.contains_key(&saved_path()){0x202}else{s.handles+=1;unsafe{*handle=if mode==1{0x11}else{0x22}};0}})
}
#[unsafe(export_name="_ZN2nn2fs10CreateFileEPKcx")]
extern "C" fn create(path:*const c_char,size:i64)->u32 {
    assert_eq!(size,0);assert_eq!(path_text(path),saved_path());
    STORAGE.with(|s|{let mut s=s.borrow_mut();if s.create_error{1}else{s.files.insert(saved_path(),Vec::new());0}})
}
#[unsafe(export_name="_ZN2nn2fs11GetFileSizeEPxNS0_10FileHandleE")]
extern "C" fn get_size(size:*mut i64,handle:u32)->u32 {
    assert_eq!(handle,0x11);STORAGE.with(|s|{let s=s.borrow();if s.size_error{return 1;}unsafe{*size=if s.negative_size{-1}else{s.files[&saved_path()].len() as i64}};0})
}
#[unsafe(export_name="_ZN2nn2fs8ReadFileENS0_10FileHandleExPvj")]
extern "C" fn read(handle:u32,offset:i64,bytes:*mut c_void,size:usize)->u32 {
    assert_eq!((handle,offset),(0x11,0));STORAGE.with(|s|{let mut s=s.borrow_mut();s.reads+=1;if s.read_error{1}else{unsafe{std::slice::from_raw_parts_mut(bytes.cast::<u8>(),size)}.copy_from_slice(&s.files[&saved_path()]);0}})
}
#[unsafe(export_name="_ZN2nn2fs11SetFileSizeENS0_10FileHandleEx")]
extern "C" fn set_size(handle:u32,size:i64)->u32 {
    assert_eq!(handle,0x22);STORAGE.with(|s|{let mut s=s.borrow_mut();if s.size_error{1}else{s.files.get_mut(&saved_path()).unwrap().resize(size as usize,0);0}})
}
#[unsafe(export_name="_ZN2nn2fs9WriteFileENS0_10FileHandleExPKvjRKNS0_11WriteOptionE")]
extern "C" fn write(handle:u32,offset:i64,bytes:*const c_void,size:usize,flags:*const i32)->u32 {
    assert_eq!((handle,offset),(0x22,0));assert_eq!(unsafe{*flags},1);
    STORAGE.with(|s|{let mut s=s.borrow_mut();s.writes+=1;if s.write_error{1}else{let data=unsafe{std::slice::from_raw_parts(bytes.cast::<u8>(),size)};s.files.get_mut(&saved_path()).unwrap().copy_from_slice(data);0}})
}
#[unsafe(export_name="_ZN2nn2fs9CloseFileENS0_10FileHandleE")]
extern "C" fn close(handle:u32){assert!([0x11,0x22].contains(&handle));STORAGE.with(|s|{let mut s=s.borrow_mut();s.closes+=1;s.handles-=1;});}
fn check_save_errors() {
    assert!(LOCATION.save(&"x".repeat(config_io::MAX_BYTES + 1)).is_err());
    file_bytes(b"old");STORAGE.with(|s|s.borrow_mut().mount_error=true);
    assert!(LOCATION.save("new").is_err());
    file_bytes(b"old");STORAGE.with(|s|s.borrow_mut().commit_error=true);
    assert!(LOCATION.save("new").is_err());
    STORAGE.with(|s|assert_eq!((s.borrow().handles,s.borrow().active_mounts),(0,0)));
}

#[repr(C)]
struct NativeRow {
    label: *const c_char,
    unit: *const c_char,
    min: i32,
    max: i32,
    step: i32,
    format: u32,
}

fn menu_text(op: u32, index: u32) -> String {
    menu_text_for(op, index, if op == 6 { menu_get(index) } else { 0 })
}

fn menu_text_for(op: u32, index: u32, value: i32) -> String {
    let address = menu_query(op, index, value);
    assert_ne!(address, 0);
    path_text(address as *const c_char)
}

fn menu_row(index: u32) -> &'static NativeRow {
    let address = menu_query(1, index, 0);
    assert_ne!(address, 0);
    unsafe { &*(address as *const NativeRow) }
}

fn menu_get(index: u32) -> i32 {
    menu_query(2, index, 0) as i32
}

fn menu_set(index: u32, value: i32) {
    assert_eq!(menu_query(3, index, value), 1, "index={index}, value={value}");
}

fn saved_config() -> config::Config {
    STORAGE.with(|s| config::Config::parse(std::str::from_utf8(&s.borrow().files[&saved_path()]).unwrap()).unwrap())
}

fn check_reader() {
    let default = config::Config::DEFAULT;
    assert_eq!(LOCATION.load(default, config::Config::parse), default);
    for data in [vec![0xFF], vec![b' '; config_io::MAX_BYTES + 1], b"[unknown]\nenabled=true".to_vec()] {
        file_bytes(&data);
        assert_eq!(LOCATION.load(default, config::Config::parse), default);
        STORAGE.with(|s| assert_eq!(s.borrow().closes,1));
    }
    for kind in 0..4 {
        file_bytes(b"[plugin]\nenabled=false");
        STORAGE.with(|s| {let mut s=s.borrow_mut();s.open_error=kind==0;s.read_error=kind==1;s.size_error=kind==2;s.negative_size=kind==3;});
        assert_eq!(LOCATION.load(default,config::Config::parse),default);
        STORAGE.with(|s|assert_eq!(s.borrow().closes,usize::from(kind!=0)));
    }
    file_bytes(b"[plugin]\nenabled=false");
    STORAGE.with(|s|s.borrow_mut().mount_error=true);
    assert!(LOCATION.load(default,config::Config::parse).enabled);
    let mut limit=b"[plugin]\nenabled=false\n".to_vec();limit.resize(config_io::MAX_BYTES,b' ');file_bytes(&limit);
    assert!(!LOCATION.load(default,config::Config::parse).enabled);
    STORAGE.with(|s| { *s.borrow_mut() = Storage::default(); });
}
fn check_storage() {
    file_bytes(b"old contents");
    LOCATION.save_text("long old contents").unwrap(); LOCATION.save_text("new").unwrap();
    STORAGE.with(|s| {
        let s = s.borrow(); assert_eq!(s.files[&saved_path()], b"new"); assert_eq!((s.writes, s.closes), (2, 2));
    });
    for kind in 0..4 {
        file_bytes(b"existing");
        STORAGE.with(|s| {let mut s=s.borrow_mut();s.size_error=kind==0;s.write_error=kind==1;s.open_error=kind>=2;s.create_error=kind==3;});
        assert!(LOCATION.save_text("config").is_err());
        STORAGE.with(|s| assert_eq!(s.borrow().closes,usize::from(kind<2)));
    }
    STORAGE.with(|s| { *s.borrow_mut() = Storage::default(); });
}
fn check_roundtrip(c: config::Config) {
    let mut text = config::ini::Text::<{ config_io::MAX_BYTES + 1 }>::new(); c.write_ini(&mut text).unwrap();
    assert_eq!(config::Config::parse(text.as_str()).unwrap(), c);
    assert!(text.as_str().contains(';')); assert!(text.as_str().len() <= config_io::MAX_BYTES);
}
