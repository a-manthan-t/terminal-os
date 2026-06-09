use ratatui::{
    layout::HorizontalAlignment,
    style::{Style, Stylize},
    widgets::{Block, Borders},
};

use crate::services::render::{GREY_OLIVE, PARCHMENT, POWDER_BLUSH, TAUPE};

pub fn make_window<'a>(status: &'a str, window: &'a str) -> Block<'a> {
    Block::default()
        .title(status.fg(PARCHMENT))
        .title_bottom(window.fg(POWDER_BLUSH))
        .title_alignment(HorizontalAlignment::Center)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GREY_OLIVE))
        .bg(TAUPE)
}
