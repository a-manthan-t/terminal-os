use core::{arch::asm, ptr::write_volatile};

use embassy_time_driver::now;

use crate::{
    drivers::io::{self, UART_WAKER},
    system::timer::{SystemTimer, TIMER_QUEUE},
};

const ENABLE_IRQS_1: *mut u32 = 0x3F00B210 as *mut u32;
const TIMER_CONTROL: *mut u32 = 0x40000040 as *mut u32;

/// Allows hardware interrupts to interact with the CPU.
pub fn setup_interrupts() {
    unsafe {
        // Turns out that writing 0 to bits doesn't turn
        // the interrupts off, so no need to read first.
        write_volatile(ENABLE_IRQS_1, 1 << 29); // uart
        write_volatile(TIMER_CONTROL, 1 << 1); // timer
    }
}

/// Checks for hardware interrupts. Checks registers to
/// prevent the wrong tasks being woken up as well.
pub fn check_interrupts() {
    if io::can_read()
        && let Some(waker) = UART_WAKER.lock().take()
    {
        waker.wake(); // uart automatically silences the interrupt.
    }

    // If the alarm is ringing, turn it off and arm it with the next one.
    let ringing: u64;
    unsafe { asm!("mrs {}, cntp_ctl_el0", out(reg) ringing) }
    if ringing & 4 != 0 {
        unsafe { asm!("msr cntp_ctl_el0, {}", in(reg) 0_u64) }
        SystemTimer::arm_timer(TIMER_QUEUE.lock().next_expiration(now()));
    }
}
