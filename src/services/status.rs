use alloc::format;
use embassy_executor::task;
use embassy_time::{Instant, Timer};

use crate::{
    services::{
        render::RENDER_CHANNEL,
        tui::{RenderCommand, STATE},
    },
    system::heap::mem_stats,
};

/// Updates the status bar every second.
#[task]
pub async fn status() -> ! {
    loop {
        let time = Instant::now().as_secs();
        let days = time / (24 * 3600);
        let hours = (time / 3600) % 24;
        let mins = (time / 60) % 60;
        let secs = time % 60;

        let mem = mem_stats();
        {
            let mut state = STATE.lock();
            state.status = format!(
                " {:02}d:{:02}h:{:02}m:{:02}s | {:.2}/{:.2} MB RAM ",
                days,
                hours,
                mins,
                secs,
                (mem.allocated_bytes + mem.overhead_bytes()) as f64 / 1_000_000.0,
                mem.claimed_bytes as f64 / 1_000_000.0,
            );
        }

        RENDER_CHANNEL.send(RenderCommand::StatusUpdate).await;
        Timer::after_secs(1).await;
    }
}
