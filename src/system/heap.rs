use talc::{TalcLock, base::Counters, source::Claim};

use crate::system::null_lock::RawNullLock;

const RAM_SIZE: usize = 490 * 1024 * 1024; // Leaving memory for stack, bss, gpu, etc.
unsafe extern "C" {
    static mut __heap: u8; // From the linker.
}

#[global_allocator]
static ALLOCATOR: TalcLock<RawNullLock, Claim> =
    TalcLock::new(unsafe { Claim::new(&raw mut __heap, RAM_SIZE) }); // Initialise thread safe heap.

pub fn mem_stats() -> Counters {
    *ALLOCATOR.lock().counters()
}
