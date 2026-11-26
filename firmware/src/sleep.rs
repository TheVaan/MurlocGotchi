//! Task 12: light sleep, deep sleep and what survives them.
//!
//! - Light sleep keeps RAM and CPU state; execution simply continues after the wake-up. Wake
//!   sources: the touch controller INT line (GPIO 11, low = touch report pending) and a timer.
//! - Deep sleep powers almost everything off: the wake-up is a reboot. Wake sources: INT (ext0,
//!   GPIO 11 is an RTC pin) and a timer. A few variables live in RTC fast memory and survive it.
//!
//! The PWR button is not a wake source for the chip: it only reaches the ESP32 over I2C (IO
//! expander), so the firmware naps in short intervals and polls it between them; see main.
use crate::touch;
use core::ptr::{addr_of, addr_of_mut};
use core::time::Duration;
use esp_hal::{
    peripherals::GPIO11,
    ram,
    rtc_cntl::{
        sleep::{Ext0WakeupSource, GpioWakeupSource, TimerWakeupSource, WakeupLevel},
        wakeup_cause, Rtc,
    },
    system::SleepSource,
};

/// Marks the RTC memory below as written by [`record_deep_sleep`] (after a power-on it is random).
const MAGIC: u32 = 0x4D47_534C; // "MGSL"

#[ram(unstable(rtc_fast, persistent))]
static mut DEEP_MAGIC: u32 = 0;
#[ram(unstable(rtc_fast, persistent))]
static mut DEEP_SLEEPS: u32 = 0;
#[ram(unstable(rtc_fast, persistent))]
static mut DEEP_START_UNIX: u64 = 0;

// The deep-sleep helpers below work (tested on the board, wake by touch or timer) but the PWR
// button no longer triggers them: "off" is the PMU shutdown, see `pmu.shutdown()` in main.
/// Remember that a deep sleep starts now (`unix` = RTC chip time, UTC seconds).
#[allow(dead_code)]
pub fn record_deep_sleep(unix: u64) {
    // SAFETY: single core, only called from the main loop right before sleeping.
    unsafe {
        let count = if addr_of!(DEEP_MAGIC).read_volatile() == MAGIC {
            addr_of!(DEEP_SLEEPS).read_volatile()
        } else {
            0
        };
        addr_of_mut!(DEEP_SLEEPS).write_volatile(count + 1);
        addr_of_mut!(DEEP_START_UNIX).write_volatile(unix);
        addr_of_mut!(DEEP_MAGIC).write_volatile(MAGIC);
    }
}

/// Number of deep sleeps and the time the last one started, if the memory holds valid data.
pub fn deep_sleep_record() -> Option<(u32, u64)> {
    // SAFETY: plain reads of RTC memory.
    unsafe {
        (addr_of!(DEEP_MAGIC).read_volatile() == MAGIC)
            .then(|| (addr_of!(DEEP_SLEEPS).read_volatile(), addr_of!(DEEP_START_UNIX).read_volatile()))
    }
}

/// Small number for the on-screen readout after waking: 1 = GPIO (touch), 2 = timer, 3 = ext0,
/// 4 = ext1, 5 = all sources, 0 = undefined, 9 = anything else.
pub fn cause_code(cause: &str) -> u32 {
    match cause {
        "Gpio" => 1,
        "Timer" => 2,
        "Ext0" => 3,
        "Ext1" => 4,
        "All" => 5,
        "Pwr" => 6, // the PWR button (found by polling, not reported by esp-hal)
        "Int" => 7, // the touch line was low when checked after a nap
        "Undefined" => 0,
        _ => 9,
    }
}

/// Enter light sleep until the touch INT line goes low or `max_ms` milliseconds have passed.
/// Returns the wake-up cause and the time spent asleep (µs, from the RTC timer). Both are
/// unreliable: the cause is `Undefined` after light sleep, and the time read 0 for naps of
/// 100 ms, so the caller must not depend on either (the timer itself runs about 10 % fast).
pub fn light_sleep(rtc: &mut Rtc<'_>, max_ms: u64) -> (SleepSource, u64) {
    touch::set_wakeup(true);
    let timer = TimerWakeupSource::new(Duration::from_millis(max_ms));
    let gpio = GpioWakeupSource::new();
    let t0 = rtc.current_time_us();
    rtc.sleep_light(&[&timer, &gpio]);
    let slept = rtc.current_time_us().saturating_sub(t0);
    touch::set_wakeup(false);
    (wakeup_cause(), slept)
}

/// Enter deep sleep until the touch INT line goes low or `max_secs` have passed. Does not
/// return: the wake-up is a reboot.
#[allow(dead_code)]
pub fn deep_sleep(rtc: &mut Rtc<'_>, max_secs: u64) -> ! {
    let timer = TimerWakeupSource::new(Duration::from_secs(max_secs));
    // SAFETY: the touch driver keeps this pin as an input for INT; nothing else uses it, and
    // this call never returns.
    let int_pin = unsafe { GPIO11::steal() };
    let ext0 = Ext0WakeupSource::new(int_pin, WakeupLevel::Low);
    rtc.sleep_deep(&[&timer, &ext0])
}
