use core::{
    intrinsics::black_box,
    ptr::{read_volatile, write_volatile},
};

const GPFSEL: *mut u32 = 0x3F200000 as *mut u32;
const GPPUD: *mut u32 = 0x3F200094 as *mut u32;
const GPPUDCLK: *mut u32 = 0x3F200098 as *mut u32;
const GPSET: *mut u32 = 0x3F20001C as *mut u32;
const GPLEV: *const u32 = 0x3F200034 as *const u32;

// Rune seems to have problems with enums so we'll use plain
// integers here. See the interpreter module for the available
// pins and constants.

/// Set a pin as input or output.
pub fn set(pin: u8, to_output: bool) {
    let gpfsel = pin / 10; // function select register
    let fsel = 3 * (pin % 10); // lowest bit of select field

    unsafe {
        let address = GPFSEL.add(gpfsel as usize);
        let current = read_volatile(address) & !(0b111 << fsel);
        write_volatile(address, current | ((to_output as u32) << fsel));
    }
}

/// Set pull mode for a pin (setting a default
/// value so noise doesn't interfere with readings).
/// mode can be 0 (none), 1 (down), 2 (up).
pub fn pull(pin: u8, mode: u8) {
    if mode > 2 {
        return;
    }

    // A weird dance with the pins required by Broadcom...
    unsafe {
        write_volatile(GPPUD, mode as u32);
        for i in 0..150 {
            black_box(i);
        }
        write_volatile(GPPUDCLK, 1 << pin);
        for i in 0..150 {
            black_box(i);
        }
        write_volatile(GPPUD, 0);
        write_volatile(GPPUDCLK, 0);
    }
}

/// Read a pin's state and return whether it is low.
pub fn is_low(pin: u8) -> bool {
    unsafe { read_volatile(GPLEV) & (1 << pin) == 0 }
}

/// Set a pin in output mode to high or low.
pub fn write(pin: u8, to_low: bool) {
    unsafe {
        // The GPCLR register is 12 bytes (3 ints) away from the GPSET register.
        write_volatile(GPSET.add(to_low as usize * 3), 1 << pin);
    }
}
