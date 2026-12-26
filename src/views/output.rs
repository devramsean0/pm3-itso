use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Row, Table},
    Frame,
};

use crate::{app::App, itso::Card};

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let [shell_block_area, products_block_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .spacing(1)
            .areas(area);

    let [shell_block, products_block] = [shell_block_area, products_block_area]
        .map(|_| Block::bordered().border_style(Style::default().fg(Color::Blue)));
    let card = app.card_data.as_ref().expect("Card parse invalid"); // Safe because we check for errors at insert
    draw_shell(frame, shell_block.inner(shell_block_area), card);

    frame.render_widget(shell_block, shell_block_area);
    frame.render_widget(products_block, products_block_area);
}

fn draw_shell(frame: &mut Frame, area: Rect, card: &Card) {
    let shell = card.clone().shell;
    let (format_revision, media_format) =
        (shell.format_revision.to_string(), shell.fvc.to_string());
    let condensed_shell = shell.details.is_some().to_string();

    let mut rows = vec![
        Row::new(["Format Revision", format_revision.as_str()]),
        Row::new(["Media Format", media_format.as_str()]),
        Row::new(["Condensed Shell?", condensed_shell.as_str()]),
    ];

    if shell.details.is_some() {
        let details = shell.details.expect("Details should be valid");

        let expiry_ymd = details.expiry.ymd();
        let expiry = format!("{:02}/{:02}/{}", expiry_ymd.0, expiry_ymd.1, expiry_ymd.2);
        rows.push(Row::new(["Expires On".to_string(), expiry]));

        let ooid = details.isrn[6..10].to_string();
        let serial = details.isrn[11..18].to_string();
        rows.push(Row::new(["Operator ID".to_string(), ooid]));
        rows.push(Row::new(["Serial".to_string(), serial]));

        if details.mcrn.is_some() {
            let mcrn: Vec<String> = details
                .mcrn
                .expect("MCRN should be valid")
                .iter()
                .map(|v| v.to_string())
                .collect();
            let mcrn = mcrn.join("");
            rows.push(Row::new(["MCRN".to_string(), mcrn]))
        }
    }

    let table = Table::new(
        rows,
        [Constraint::Percentage(50), Constraint::Percentage(50)],
    )
    .style(Color::White)
    .column_spacing(1)
    .row_highlight_style(Style::new().on_black().bold());

    frame.render_widget(table, area);
}
