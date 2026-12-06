//! 两个盾斧 NRO 共用的选项描述和持久化编辑状态。
use core::{cell::UnsafeCell, ffi::{CStr, c_char}};
use forge::os::sync::{Mutex, ScopedLock};

pub const COUNT: u32 = 0;
pub const DESCRIBE: u32 = 1;
pub const READ: u32 = 2;
pub const WRITE: u32 = 3;
pub const TITLE: u32 = 4;
pub const HELP: u32 = 5;
pub const VALUE_TEXT: u32 = 6;
pub const VALUE_HELP: u32 = 7;
pub const INTRO: u32 = 8;
pub const PAGE: u32 = 9;
pub const BOOL: u32 = 4;
pub const ROWS_PER_PAGE: usize = 8;

pub type Settings = extern "C" fn(u32, u32, i32) -> usize;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Setting {
    pub label: *const c_char,
    pub unit: *const c_char,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub format: u32,
}

// 描述表只持有不可变的静态 C 字符串。
unsafe impl Sync for Setting {}

#[derive(Clone, Copy)]
pub struct Row {
    setting: Setting,
    help: &'static CStr,
    on: Choice,
    off: Choice,
}

impl Row {
    pub const fn new(
        label: &'static CStr, help: &'static CStr, unit: &'static CStr,
        min: i32, max: i32, step: i32, format: u32,
    ) -> Self {
        Self {
            setting: Setting { label: label.as_ptr(), unit: unit.as_ptr(), min, max, step, format },
            help,
            on: Choice::new(c"", c""),
            off: Choice::new(c"", c""),
        }
    }

    pub const fn toggle(label: &'static CStr, help: &'static CStr) -> Self {
        Self::new(label, help, c"", 0, 1, 1, BOOL).names(c"关", c"开")
    }

    pub const fn outcomes(mut self, off: &'static CStr, on: &'static CStr) -> Self {
        self.off.help = off;
        self.on.help = on;
        self
    }

    pub const fn names(mut self, off: &'static CStr, on: &'static CStr) -> Self {
        self.off.text = off;
        self.on.text = on;
        self
    }

    pub const fn integer(label: &'static CStr, help: &'static CStr, min: i32, max: i32) -> Self {
        Self::new(label, help, c"", min, max, 1, 0)
    }

    pub fn accepts(&self, value: i32) -> bool {
        (self.setting.min..=self.setting.max).contains(&value)
    }
}

#[repr(C)]
pub struct Page {
    count: u8,
    rows: [u8; ROWS_PER_PAGE],
}

impl Page {
    pub const fn new(rows: &[u8]) -> Self {
        assert!(!rows.is_empty() && rows.len() <= ROWS_PER_PAGE);
        let mut page = Self { count: rows.len() as u8, rows: [0; ROWS_PER_PAGE] };
        let mut i = 0;
        while i < rows.len() {
            page.rows[i] = rows[i];
            i += 1;
        }
        page
    }

    pub fn rows(&self) -> &[u8] {
        &self.rows[..usize::from(self.count).min(ROWS_PER_PAGE)]
    }
}

#[derive(Clone, Copy)]
pub struct Choice {
    pub text: &'static CStr,
    pub help: &'static CStr,
}

impl Choice {
    pub const fn new(text: &'static CStr, help: &'static CStr) -> Self {
        Self { text, help }
    }

    /// READ runs separately. Here value can be the saved value or a previewed choice.
    pub fn query(self, op: u32) -> usize {
        match op {
            VALUE_TEXT => self.text.as_ptr() as usize,
            VALUE_HELP => self.help.as_ptr() as usize,
            _ => 0,
        }
    }
}

pub fn metadata(
    rows: &[Row], pages: &[Page], caption: &'static CStr, intro: &'static CStr,
    ready: bool, op: u32, index: u32, value: i32,
) -> Option<usize> {
    Some(match op {
        COUNT => if ready { rows.len() } else { 0 },
        DESCRIBE => rows.get(index as usize).map_or(0, |row| &row.setting as *const Setting as usize),
        TITLE => caption.as_ptr() as usize,
        HELP => rows.get(index as usize).map_or(0, |row| row.help.as_ptr() as usize),
        INTRO => intro.as_ptr() as usize,
        PAGE => pages.get(index as usize).map_or(0, |page| page as *const Page as usize),
        VALUE_TEXT | VALUE_HELP if rows.get(index as usize).is_some_and(|row| row.setting.format == BOOL) => {
            let row = &rows[index as usize];
            match value {
                0 => row.off.query(op),
                1 => row.on.query(op),
                _ => 0,
            }
        }
        _ => return None,
    })
}

pub struct Editor<C> {
    lock: Mutex,
    saved: UnsafeCell<C>,
}

unsafe impl<C: Send> Sync for Editor<C> {}

impl<C: Copy + PartialEq> Editor<C> {
    pub fn new(saved: C) -> Self {
        Self { lock: Mutex::new(), saved: UnsafeCell::new(saved) }
    }

    pub fn with<R>(&self, f: impl FnOnce(&mut C) -> R) -> R {
        let _lock = ScopedLock::new(&self.lock);
        f(unsafe { &mut *self.saved.get() })
    }
}

pub fn commit<C: Copy + PartialEq>(
    current: &mut C, next: C, save: fn(&C) -> Result<(), &'static str>,
) -> bool {
    if next != *current {
        if save(&next).is_err() {
            return false;
        }
        *current = next;
    }
    true
}
