use ratatui::{
    Frame,
    layout::Rect,
    style::Stylize,
    widgets::{Paragraph, Wrap},
};

use crate::{
    drivers::file_system::{self, FileName},
    services::render::SILVER,
};

pub fn make_file_viewer(file: &FileName, frame: &mut Frame, area: Rect, scroll: u16) {
    frame.render_widget(
        Paragraph::new(file_system::read(file).unwrap().get())
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0))
            .fg(SILVER),
        area,
    );
}
