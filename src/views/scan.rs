use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    widgets::Paragraph,
    Frame,
};

use crate::utils;

pub fn draw(frame: &mut Frame, area: Rect) {
    let lines = [
        "Present an ITSO compliant card!",
        "This will scan and then display",
        "all the ticket info on it :D",
    ]
    .join("\n");
    let paragraph = Paragraph::new(lines).alignment(Alignment::Left);
    //frame.render_widget(paragraph, area);

    let [icon, other] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);

    let [text, qr] =
        Layout::vertical([Constraint::Percentage(20), Constraint::Percentage(80)]).areas(other);

    frame.render_widget(utils::image::contactless(), icon);
    frame.render_widget(paragraph, text);
    frame.render_widget(utils::image::aboutqr(), qr);
}
