use core::cell::LazyCell;

use alloc::string::String;
use embassy_executor::{Spawner, task};
use ratatui::{
    Terminal,
    widgets::{ListState, ScrollDirection},
};

use crate::{
    drivers::{display::Display, file_system::FileName},
    services::{input::input, interpreter::Output, render::render, status::status},
    system::null_lock::NullLock,
};

use ratatui::layout::Size;

#[derive(Clone)]
pub enum View {
    Edit,
    FileManager,
    TaskManager,
    TextEditor(FileName),
    Terminal(Output),
}

impl View {
    pub fn as_str(&self) -> (&str, &str) {
        match self {
            View::Edit => (
                " Edit ",
                "Paste or pipe in your text and then press escape to save.",
            ),
            View::FileManager => (
                " File Manager ",
                "<w - up, s - down, enter - view, d - del, x - exec, n - new, t - tasks, r - resize>",
            ),
            View::TaskManager => (
                " Task Manager ",
                "<w - up, s - down, enter - terminal, k - kill, f - files, r - resize>",
            ),
            View::TextEditor(_) => (
                " File Viewer ",
                "<w - up, s - down, o - overwrite, esc - files, r - resize>",
            ),
            View::Terminal(_) => (" Terminal ", "<w - up, s - down, esc - tasks, r - resize>"),
        }
    }
}

pub enum RenderCommand {
    StatusUpdate,
    ResizeWindow(Size),
    SwitchView(View),
    ScrollFile(ScrollDirection),
    ScrollTask(ScrollDirection),
    ScrollText(ScrollDirection),
    ScrollTerminal(ScrollDirection),
}

pub enum InterpreterCommand {
    Run(FileName),
    Kill(usize),
    SendOutput(usize),
}

pub struct State {
    pub status: String,
    pub view: View,
    pub file_manager_state: LazyCell<ListState>,
    pub task_manager_state: LazyCell<ListState>,
    pub text_scroll: u16,
    pub terminal_scroll: u16,
}

pub static STATE: NullLock<State> = NullLock::new(State {
    status: String::new(),
    view: View::FileManager,
    file_manager_state: LazyCell::new(ListState::default),
    task_manager_state: LazyCell::new(ListState::default),
    text_scroll: 0,
    terminal_scroll: 0,
});

/// Handle the display and input, and spawn background tasks for the interface.
#[task]
pub async fn tui(spawner: Spawner) {
    let display = Display::new().await;
    if let Ok(terminal) = Terminal::new(display) {
        // Unwrap is fine since only one of these tasks is ever spawned, so this can never fail.
        spawner.spawn(render(terminal).unwrap());
        spawner.spawn(input().unwrap());
        spawner.spawn(status().unwrap());
    }
}
