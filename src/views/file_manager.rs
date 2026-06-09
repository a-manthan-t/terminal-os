use ratatui::{
    Frame,
    layout::Rect,
    style::{Style, Stylize},
    widgets::{HighlightSpacing, ListState},
};

use crate::{
    drivers::file_system,
    services::render::{PARCHMENT, SILVER},
};

pub fn make_file_manager(frame: &mut Frame, area: Rect, file_manager_state: &mut ListState) {
    let list = file_system::list()
        .scroll_padding(1)
        .fg(SILVER)
        .highlight_symbol(">> ")
        .highlight_style(Style::default().underlined().fg(PARCHMENT))
        .highlight_spacing(HighlightSpacing::Always);

    frame.render_stateful_widget(list, area, file_manager_state);
}
