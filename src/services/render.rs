use embassy_executor::task;
use embassy_sync::channel::Channel;
use ratatui::{
    Terminal,
    layout::{Constraint, Direction, Layout, Margin},
    style::{Color, Stylize},
    text::Line,
    widgets::ScrollDirection,
};

use crate::{
    drivers::display::Display,
    print,
    services::tui::{RenderCommand, STATE, View},
    system::null_lock::RawNullLock,
    views::{
        file_manager::make_file_manager, file_viewer::make_file_viewer,
        task_manager::make_task_manager, terminal::make_terminal, window::make_window,
    },
};

/// For sending commands to the renderer.
pub static RENDER_CHANNEL: Channel<RawNullLock, RenderCommand, 64> = Channel::new();

pub const TAUPE: Color = Color::Rgb(70, 63, 58);
pub const GREY_OLIVE: Color = Color::Rgb(138, 129, 124);
pub const SILVER: Color = Color::Rgb(190, 194, 203);
pub const PARCHMENT: Color = Color::Rgb(244, 243, 238);
pub const POWDER_BLUSH: Color = Color::Rgb(224, 175, 160);

/// Draw to the terminal display.
#[task]
pub async fn render(mut terminal: Terminal<Display>) -> ! {
    loop {
        terminal
            .draw(|frame| {
                let mut state = STATE.lock();
                let (view_name, instructions) = state.view.as_str();
                let window = make_window(&state.status, view_name);
                let area = frame.area();
                let inner = window.inner(area).inner(Margin::new(1, 1));

                let layout = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(1), Constraint::Length(1)])
                    .split(inner);

                frame.render_widget(&window, area);
                frame.render_widget(
                    Line::from(instructions).centered().fg(GREY_OLIVE),
                    layout[1],
                );
                match &state.view {
                    View::Edit => (),
                    View::FileManager => {
                        make_file_manager(frame, layout[0], &mut state.file_manager_state)
                    }
                    View::TaskManager => {
                        make_task_manager(frame, layout[0], &mut state.task_manager_state)
                    }
                    View::TextEditor(file) => {
                        make_file_viewer(file, frame, layout[0], state.text_scroll)
                    }
                    View::Terminal(task) => {
                        make_terminal(task.clone(), frame, layout[0], state.terminal_scroll)
                    }
                };
            })
            .ok();

        // Push the buffer out.
        let backend = terminal.backend_mut();
        if !backend.buffer.is_empty() {
            print!("{}", unsafe {
                str::from_utf8_unchecked(backend.buffer.as_slice())
            });
            backend.buffer.clear();
        }

        let message = RENDER_CHANNEL.receive().await;
        let mut state = STATE.lock();

        // Wait till the screen needs to be redrawn.
        use ScrollDirection::{Backward, Forward};
        match message {
            RenderCommand::StatusUpdate => continue,
            RenderCommand::ResizeWindow(size) => backend.win_size = size,
            RenderCommand::SwitchView(view) => {
                state.text_scroll = 0;
                state.terminal_scroll = 0;
                state.view = view;
            }
            RenderCommand::ScrollFile(direction) => match direction {
                Backward => state.file_manager_state.scroll_up_by(1),
                Forward => state.file_manager_state.scroll_down_by(1),
            },
            RenderCommand::ScrollTask(direction) => match direction {
                Backward => state.task_manager_state.scroll_up_by(1),
                Forward => state.task_manager_state.scroll_down_by(1),
            },
            RenderCommand::ScrollText(direction) => match direction {
                Backward => state.text_scroll = state.text_scroll.saturating_sub(1),
                Forward => state.text_scroll = state.text_scroll.saturating_add(1),
            },
            RenderCommand::ScrollTerminal(direction) => match direction {
                Backward => state.terminal_scroll = state.terminal_scroll.saturating_sub(1),
                Forward => state.terminal_scroll = state.terminal_scroll.saturating_add(1),
            },
        }
    }
}
