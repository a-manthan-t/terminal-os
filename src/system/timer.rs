use core::{arch::asm, task::Waker};

use embassy_time_driver::{Driver, time_driver_impl};
use embassy_time_queue_utils::Queue;

use crate::system::null_lock::NullLock;

pub struct SystemTimer(&'static NullLock<Queue>);
pub static TIMER_QUEUE: NullLock<Queue> = NullLock::new(Queue::new());
time_driver_impl!(static TIMER: SystemTimer = SystemTimer(&TIMER_QUEUE));

impl SystemTimer {
    /// Get's clock frequency.
    fn get_freq() -> u64 {
        let freq: u64;
        unsafe { asm!("mrs {}, cntfrq_el0", out(reg) freq) }
        freq
    }

    /// Converts hardware time to embassy time.
    fn from_hardware(now: u64) -> u64 {
        ((now as u128 * 10_000_000) / Self::get_freq() as u128) as u64
    }

    /// Converts embassy time to hardware time.
    fn to_hardware(now: u64) -> u64 {
        ((now as u128 * Self::get_freq() as u128) / 10_000_000) as u64
    }

    /// Arms the hardware timer.
    pub fn arm_timer(alarm_time: u64) {
        if alarm_time == u64::MAX {
            unsafe { asm!("msr cntp_ctl_el0, {}", in(reg) 0_u64) } // Disable timer if no timers in queue.
        } else {
            unsafe {
                asm!("msr cntp_cval_el0, {}", in(reg) Self::to_hardware(alarm_time)); // Set wake time.
                asm!("msr cntp_ctl_el0, {}", in(reg) 1_u64); // Enable arm.
            }
        }
    }
}

impl Driver for SystemTimer {
    /// Calculates the current time using the scale value.
    fn now(&self) -> u64 {
        let now: u64;
        unsafe { asm!("mrs {}, cntpct_el0", out(reg) now) }
        Self::from_hardware(now)
    }

    /// Enqueues and updates earliest wake if schedule time is earlier than current.
    fn schedule_wake(&self, at: u64, waker: &Waker) {
        let mut queue = self.0.lock();
        if queue.schedule_wake(at, waker) {
            Self::arm_timer(queue.next_expiration(self.now()));
        }
    }
}
