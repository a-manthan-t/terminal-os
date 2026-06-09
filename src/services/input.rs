use embassy_executor::task;
use ratatui::widgets::ScrollDirection;

use crate::{
    drivers::{
        display::Display,
        file_system::{self, FileContents, FileName},
        io::{read_char, read_str},
    },
    services::{
        interpreter::INTERPRETER_CHANNEL,
        render::RENDER_CHANNEL,
        tui::{InterpreterCommand, RenderCommand, STATE, View},
    },
};

/// Await user input.
#[task]
pub async fn input() -> ! {
    loop {
        let input = read_char().await;
        let view = STATE.lock().view.clone();

        let command = match view {
            View::Edit => continue,
            View::FileManager => match input {
                'r' => RenderCommand::ResizeWindow(Display::get_window_size().await),
                't' => RenderCommand::SwitchView(View::TaskManager),
                'w' => RenderCommand::ScrollFile(ScrollDirection::Backward),
                's' => RenderCommand::ScrollFile(ScrollDirection::Forward),
                'd' => {
                    if let Some(n) = STATE.lock().file_manager_state.selected()
                        && let Some(file) = file_system::nth(n)
                    {
                        file_system::delete(&file);
                    } else {
                        continue;
                    }
                    RenderCommand::SwitchView(View::FileManager)
                }
                'x' => {
                    let n = STATE.lock().file_manager_state.selected();
                    if let Some(n) = n
                        && let Some(file) = file_system::nth(n)
                    {
                        INTERPRETER_CHANNEL
                            .send(InterpreterCommand::Run(file))
                            .await;
                    }
                    continue;
                }
                'n' => {
                    RENDER_CHANNEL
                        .send(RenderCommand::SwitchView(View::Edit))
                        .await;
                    let name = FileName::new(&read_str('\x1b').await);
                    file_system::write(name.clone(), FileContents::new(""));
                    RenderCommand::SwitchView(View::TextEditor(name))
                }
                '\r' => {
                    if let Some(n) = STATE.lock().file_manager_state.selected()
                        && let Some(file) = file_system::nth(n)
                    {
                        RenderCommand::SwitchView(View::TextEditor(file))
                    } else {
                        continue;
                    }
                }
                _ => continue,
            },
            View::TaskManager => match input {
                'r' => RenderCommand::ResizeWindow(Display::get_window_size().await),
                'f' => RenderCommand::SwitchView(View::FileManager),
                'w' => RenderCommand::ScrollTask(ScrollDirection::Backward),
                's' => RenderCommand::ScrollTask(ScrollDirection::Forward),
                'k' => {
                    let n = STATE.lock().task_manager_state.selected();
                    if let Some(n) = n {
                        INTERPRETER_CHANNEL.send(InterpreterCommand::Kill(n)).await;
                    }
                    continue;
                }
                '\r' => {
                    let n = STATE.lock().task_manager_state.selected();
                    if let Some(n) = n {
                        INTERPRETER_CHANNEL
                            .send(InterpreterCommand::SendOutput(n))
                            .await;
                    }
                    continue;
                }
                _ => continue,
            },
            View::TextEditor(name) => match input {
                'r' => RenderCommand::ResizeWindow(Display::get_window_size().await),
                'o' => {
                    RENDER_CHANNEL
                        .send(RenderCommand::SwitchView(View::Edit))
                        .await;
                    file_system::write(
                        name.clone(),
                        FileContents::new(&read_str('\x1b').await.replace('\r', "\n")),
                    );
                    RenderCommand::SwitchView(View::TextEditor(name))
                }
                '\x1b' => RenderCommand::SwitchView(View::FileManager),
                'w' => RenderCommand::ScrollText(ScrollDirection::Backward),
                's' => RenderCommand::ScrollText(ScrollDirection::Forward),
                _ => continue,
            },
            View::Terminal(_name) => match input {
                'r' => RenderCommand::ResizeWindow(Display::get_window_size().await),
                '\x1b' => RenderCommand::SwitchView(View::TaskManager),
                'w' => RenderCommand::ScrollTerminal(ScrollDirection::Backward),
                's' => RenderCommand::ScrollTerminal(ScrollDirection::Forward),
                _ => continue,
            },
        };

        RENDER_CHANNEL.send(command).await
    }
}
