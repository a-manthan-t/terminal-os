use core::{arch::asm, ptr::null_mut};

use alloc::boxed::Box;
use embassy_executor::raw::Executor;

use crate::{
    services::{interpreter::interpreter, tui::tui},
    system::interrupts::check_interrupts,
};

/// Wake up cores.
#[unsafe(no_mangle)]
fn __pender(_: *mut ()) {
    unsafe {
        asm!("sev");
    }
}

/// Initialises the executor, starts core tasks, and starts polling.
pub fn run() -> ! {
    let executor = Box::leak(Box::new(Executor::new(null_mut())));
    let spawner = executor.spawner();

    // Only one of these tasks is ever spawned so unwrap is fine.
    spawner.spawn(tui(spawner).unwrap());
    spawner.spawn(interpreter(spawner).unwrap());

    loop {
        unsafe {
            executor.poll();
            asm!("wfe"); // Any hardware interrupt will wake the core.
            check_interrupts(); // Check for hardware interrupts on wake.
        }
    }
}
