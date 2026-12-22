use ratatui::{
    layout::{Alignment, Rect},
    widgets::Paragraph,
    Frame,
};

use crate::app::App;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let lines = [
        "We had an error reading your card!",
        format!(
            "The error we had was {}",
            app.err_msg.as_deref().unwrap_or_default()
        )
        .as_str(),
        "Maybe try again?",
    ]
    .join("\n");
    let paragraph = Paragraph::new(lines).alignment(Alignment::Center);

    frame.render_widget(paragraph, area);
}
