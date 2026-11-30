//! Time supplied by the host, owned by each plugin instance.
use crate::{rt, signal::AbortSignal, store::Unsubscribe};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
pub type Cancel = Unsubscribe;

/// `CalendarDay`: a day on a calendar: the year, the month from 1 to 12, and
/// the day of the month from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

type DeviceToday = Rc<dyn Fn() -> CalendarDay>;
thread_local! {
    /// The browser's calendar, which `epdf-web` installs (`new Date()`): a
    /// wasm32 build has no other.
    static DEVICE_TODAY: RefCell<Option<DeviceToday>> = const { RefCell::new(None) };
}

/// Install where a wasm32 host reads the device's calendar (`epdf-web`:
/// `new Date()`'s local year, month and day). Native builds read the OS.
pub fn set_device_today(today: Option<DeviceToday>) {
    DEVICE_TODAY.with(|slot| *slot.borrow_mut() = today);
}

/// `deviceToday()`: today on the device's own calendar, in its time zone.
pub fn device_today() -> CalendarDay {
    if let Some(today) = DEVICE_TODAY.with(|slot| slot.borrow().clone()) {
        return today();
    }
    os_today()
}

#[cfg(unix)]
fn os_today() -> CalendarDay {
    // SAFETY: `time` with a null pointer only returns the time; `localtime_r`
    // writes into the `tm` we own and reads the time zone as `new Date()`
    // does, through the C library's local time.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return utc_today();
        }
        CalendarDay {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1) as u32,
            day: tm.tm_mday as u32,
        }
    }
}

#[cfg(windows)]
fn os_today() -> CalendarDay {
    // SAFETY: `GetLocalTime` fills the struct we own.
    unsafe {
        let mut time: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time);
        CalendarDay {
            year: i32::from(time.wYear),
            month: u32::from(time.wMonth),
            day: u32::from(time.wDay),
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn os_today() -> CalendarDay {
    utc_today()
}

/// The UTC day of the system clock, where no local calendar can be read:
/// days since 1970 to a civil date (Howard Hinnant's `civil_from_days`).
#[cfg(not(target_arch = "wasm32"))]
fn utc_today() -> CalendarDay {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil_from_days(seconds.div_euclid(86_400))
}

#[cfg(target_arch = "wasm32")]
fn utc_today() -> CalendarDay {
    civil_from_days(0)
}

/// The civil (proleptic Gregorian) date `days` after 1970-01-01.
pub fn civil_from_days(days: i64) -> CalendarDay {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    CalendarDay { year, month, day }
}

pub trait HostClock {
    fn now(&self) -> f64;
    fn after(&self, ms: f64, run: Box<dyn FnOnce()>) -> Cancel;
    fn has_frames(&self) -> bool {
        false
    }
    fn next_frame(&self, run: Box<dyn FnOnce(f64)>) -> Cancel {
        let now = self.now();
        self.after(0.0, Box::new(move || run(now)))
    }
    /// `today()`: what day it is where the host is. The default is the
    /// device's own calendar, in its time zone, as the TypeScript's absent
    /// `today` reads it.
    fn today(&self) -> CalendarDay {
        device_today()
    }
}
pub struct TimerClock;
impl HostClock for TimerClock {
    fn now(&self) -> f64 {
        rt::now()
    }
    fn after(&self, ms: f64, run: Box<dyn FnOnce()>) -> Cancel {
        let id = rt::set_timeout(ms, run);
        Unsubscribe::new(move || rt::clear_timer(id))
    }
    fn next_frame(&self, run: Box<dyn FnOnce(f64)>) -> Cancel {
        self.after(0.0, Box::new(move || run(rt::now())))
    }
}
#[derive(Clone)]
pub struct PluginClock {
    host: Rc<dyn HostClock>,
    lifetime: AbortSignal,
    pending: Rc<RefCell<Vec<(u64, Cancel)>>>,
    next: Rc<Cell<u64>>,
}
impl PluginClock {
    pub fn new(host: Rc<dyn HostClock>, lifetime: AbortSignal) -> Self {
        let pending: Rc<RefCell<Vec<(u64, Cancel)>>> = Rc::default();
        let weak = Rc::downgrade(&pending);
        lifetime.on_abort(Rc::new(move |_| {
            if let Some(p) = weak.upgrade() {
                let cancels = std::mem::take(&mut *p.borrow_mut());
                for (_, cancel) in cancels {
                    cancel.call();
                }
            }
        }));
        Self { host, lifetime, pending, next: Rc::new(Cell::new(0)) }
    }
    pub fn has_frames(&self) -> bool {
        self.host.has_frames()
    }
    pub fn now(&self) -> f64 {
        self.host.now()
    }
    /// `today()`: what day it is where the person is: the host's calendar,
    /// else the device's in its time zone.
    pub fn today(&self) -> CalendarDay {
        self.host.today()
    }
    fn own(
        &self,
        schedule: impl FnOnce(Box<dyn FnOnce()>) -> Cancel,
        run: Box<dyn FnOnce()>,
    ) -> Cancel {
        if self.lifetime.aborted() {
            return Cancel::noop();
        }
        let id = self.next.get();
        self.next.set(id + 1);
        let done = Rc::new(Cell::new(false));
        let cancel_host: Rc<RefCell<Option<Cancel>>> = Rc::default();
        let d = done.clone();
        let p = Rc::downgrade(&self.pending);
        let c = cancel_host.clone();
        let cancel = Cancel::new(move || {
            if d.replace(true) {
                return;
            }
            if let Some(p) = p.upgrade() {
                p.borrow_mut().retain(|(i, _)| *i != id);
            }
            if let Some(c) = c.borrow_mut().take() {
                c.call();
            }
        });
        self.pending.borrow_mut().push((id, cancel.clone()));
        let p = Rc::downgrade(&self.pending);
        let d = done.clone();
        let host = schedule(Box::new(move || {
            if d.replace(true) {
                return;
            }
            if let Some(p) = p.upgrade() {
                p.borrow_mut().retain(|(i, _)| *i != id);
            }
            run();
        }));
        if done.get() {
            host.call();
        } else {
            *cancel_host.borrow_mut() = Some(host);
        }
        cancel
    }
    pub fn after(&self, ms: f64, run: impl FnOnce() + 'static) -> Cancel {
        let host = self.host.clone();
        self.own(move |fire| host.after(ms, fire), Box::new(run))
    }
    pub fn next_frame(&self, run: impl FnOnce(f64) + 'static) -> Cancel {
        let host = self.host.clone();
        if !host.has_frames() {
            return self.after(0.0, move || run(host.now()));
        }
        let time = Rc::new(Cell::new(0.0));
        let t = time.clone();
        self.own(
            move |fire| {
                host.next_frame(Box::new(move |now| {
                    t.set(now);
                    fire();
                }))
            },
            Box::new(move || run(time.get())),
        )
    }
}
