#![cfg_attr(test, allow(unused_imports))]

use alloc::format;
use core::{
    arch::asm,
    ptr::{read_volatile, write_volatile},
};

#[cfg(not(test))]
use core::panic::{Location, PanicInfo};

/// Custom panic handler for free standing binary (go to sleep).
#[cfg(not(test))]
#[panic_handler]
fn panic_handler(info: &PanicInfo) -> ! {
    const UART_STATUS: *const u32 = 0x3F215054 as *const u32;
    const UART_IO: *mut u32 = 0x3F215040 as *mut u32;

    let err = format!(
        "{} {}",
        info.message(),
        info.location().unwrap_or(Location::caller())
    );

    for &c in err.as_bytes() {
        while unsafe { read_volatile(UART_STATUS) } & (1 << 5) == 0 {}
        let c = if c as u32 == '\r' as u32 {
            '\n' as u32
        } else {
            c as u32
        };
        unsafe { write_volatile(UART_IO, c) };
    }

    loop {
        unsafe {
            asm!("wfi");
        }
    }
}
