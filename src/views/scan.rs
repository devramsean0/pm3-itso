use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::Stylize,
    text::Line,
    widgets::{Block, Clear, Paragraph},
    Frame,
};

use crate::utils;

pub fn draw(frame: &mut Frame, area: Rect) {
    /* let text = vec![
        Line::from("Welcome!".bold()),
        Line::from(""),
        Line::from("This is a basic multi-screen Ratatui app."),
        Line::from("It renders the same UI either to your terminal,"),
        Line::from("or to a Linux framebuffer via mousefood."),
        Line::from(""),
        Line::from("Use Tab / Shift+Tab, arrow keys, or 1/2/3 to move between screens."),
    ];
    let paragraph = Paragraph::new(text)
        .block(Block::bordered().title("Home"))
        .alignment(Alignment::Left); */
    //frame.render_widget(paragraph, area);

    let [icon, text] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(area);

    frame.render_widget(utils::image::contactless(), icon);
    //frame.render_widget(Clear, icon);
}
