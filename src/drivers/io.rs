use core::{
    future::poll_fn,
    ptr::{read_volatile, write_volatile},
    task::{Poll, Waker},
};

use alloc::string::String;

use crate::system::null_lock::NullLock;

const GPFSEL1: *mut u32 = 0x3F200004 as *mut u32;

const UART_ENABLE: *mut u32 = 0x3F215004 as *mut u32;
const UART_INTERRUPT_ENABLE: *mut u32 = 0x3F215044 as *mut u32;
const UART_INTERRUPT: *mut u32 = 0x3F215048 as *mut u32;
const UART_MODE: *mut u32 = 0x3F21504C as *mut u32;
const UART_CONTROL: *mut u32 = 0x3F215060 as *mut u32;
const UART_BAUD: *mut u32 = 0x3F215068 as *mut u32;

const UART_STATUS: *const u32 = 0x3F215054 as *const u32;
const UART_IO: *mut u32 = 0x3F215040 as *mut u32;

/// If another task besides IO needs to use this, make sure to save the IO
/// task's waker and replace it after reading input.
pub static UART_WAKER: NullLock<Option<Waker>> = NullLock::new(None);

/// Set up uart registers. Also initialise writer.
pub fn setup_uart() {
    unsafe {
        // Enable GPIO pins for uart communication with the CPU.
        write_volatile(GPFSEL1, read_volatile(GPFSEL1) & 0xFFFC0FFF | 0x00012000);
        write_volatile(UART_ENABLE, 1); // Enable uart.
        write_volatile(UART_INTERRUPT_ENABLE, 1); // Enable hardware interrupts from uart.

        write_volatile(UART_CONTROL, 0); // Disable uart during setup.
        write_volatile(UART_INTERRUPT, 0xC6); // Clear FIFO queues.
        write_volatile(UART_MODE, 3); // 8 bit mode (for characters).
        // Set baud rate to 115_000 using gpu_clock_rate / (8 * baud_rate) - 1
        write_volatile(UART_BAUD, (250_000_000) / (8 * 115_200) - 1);
        write_volatile(UART_CONTROL, 3); // Enable reading and writing to uart.
    }
}

pub fn can_read() -> bool {
    unsafe { read_volatile(UART_STATUS) & (1 << 0) != 0 }
}

pub fn can_write() -> bool {
    unsafe { read_volatile(UART_STATUS) & (1 << 5) != 0 }
}

/// Read a character, yield if none are available.
pub async fn read_char() -> char {
    // This block is essentially telling the interrupt which task
    // to wake up on receiving a character.
    poll_fn(|context| {
        if can_read() {
            Poll::Ready(unsafe { read_volatile(UART_IO) } as u8 as char)
        } else {
            UART_WAKER.lock().replace(context.waker().clone());
            Poll::Pending
        }
    })
    .await
}

/// Read characters from uart into until the provided
/// character is found and return a string.
pub async fn read_str(until: char) -> String {
    let mut s: String = String::with_capacity(32);

    loop {
        let c = read_char().await;
        if c == until {
            break;
        }
        s.push(c);
    }

    s
}

/// Read from uart until '\r' and return the read line as a string.
pub async fn read_line() -> String {
    read_str('\r').await
}

/// Write a string to uart.
pub async fn write_str(s: &str) {
    for &c in s.as_bytes() {
        poll_fn(|context| unsafe {
            // Cooperatively yield if there isn't space to write another character.
            if can_write() {
                let c = if c as u32 == '\r' as u32 {
                    '\n' as u32
                } else {
                    c as u32
                };
                write_volatile(UART_IO, c);
                Poll::Ready(())
            } else {
                context.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await;
    }
}

#[macro_export]
macro_rules! print {
    ($($text:tt)*) => {
        $crate::drivers::io::write_str(&alloc::format!($($text)*)).await
    };
}

#[macro_export]
macro_rules! println {
    () => {
        print!("\n")
    };
    ($($text:tt)*) => {
        print!("{}\n", format_args!($($text)*))
    };
}
