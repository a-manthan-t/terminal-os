#![allow(internal_features)]
#![feature(core_intrinsics)]
#![no_main]
#![no_std]

mod drivers;
mod services;
mod system;
mod views;

extern crate alloc;

use core::arch::global_asm;

use drivers::io::setup_uart;
use system::{interrupts::setup_interrupts, scheduler::run};

/// Initialise peripherals and then yield control to the async executor.
#[unsafe(no_mangle)]
pub extern "C" fn main() -> ! {
    setup_interrupts();
    setup_uart();

    run();
}

// Initialise cores, stack pointer, and zero bss.
global_asm!(
    "
    .section .text.boot           // Put this code at the start.
    .global _start                // Make start function available to the linker.
    _start:
        // Detect which core the assembly is running on.
        mrs     x0, mpidr_el1     // Load multiprocessor affinity register.
        and     x0, x0, #3        // Mask out core id.
        cbnz    x0, 0f            // If core id is not 0 (main core) go to sleep.

        // Set up stack pointer (to x80000, giving ≈512 kB of memory on the stack).
        ldr     x1, =_start       // Load the address of _start into x0.
        mov     sp, x1            // And then into the stack pointer.

        // Zero out bss using a while loop from over the addresses.
        ldr     x1, =__bss_start  // Retrieve bss start address.
        ldr     x2, =__bss_end    // Retrieve bss end address.
        cmp     x1, x2            // Check if no bss space.
        b.eq    2f                // In that case don't zero anything.
    1:
        str     xzr, [x1], #8     // Put 8 bytes of 0 (from ZR) into x0's location and increment.
        cmp     x1, x2            // Compare the addresses.
        b.lo    1b                // Loop if we still have more locations to 0.
    2:
        b       main              // Go to our Rust kernel code.
    0:
        wfe                       // Go to sleep.
        b       0b                // Go back to sleep if spuriously woken up.
    "
);
