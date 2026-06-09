use ratatui::{
    Frame,
    layout::Rect,
    style::{Style, Stylize},
    widgets::{HighlightSpacing, ListState},
};

use crate::services::{
    interpreter,
    render::{PARCHMENT, SILVER},
};

pub fn make_task_manager(frame: &mut Frame, area: Rect, task_manager_state: &mut ListState) {
    let list = interpreter::list()
        .scroll_padding(1)
        .fg(SILVER)
        .highlight_symbol(">> ")
        .highlight_style(Style::default().underlined().fg(PARCHMENT))
        .highlight_spacing(HighlightSpacing::Always);

    frame.render_stateful_widget(list, area, task_manager_state);
}
