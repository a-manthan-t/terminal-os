use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Paragraph, Wrap},
};

use crate::services::interpreter::Output;

pub fn make_terminal(output: Output, frame: &mut Frame, area: Rect, scroll: u16) {
    frame.render_widget(
        Paragraph::new(output.lock().as_str())
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        area,
    );
}
