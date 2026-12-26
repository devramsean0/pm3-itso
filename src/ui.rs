use ratatui::layout::{Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::Tabs;
use ratatui::Frame;

use crate::app::{App, Screen};
use crate::views;

pub fn draw(frame: &mut Frame, app: &mut App) {
    // Inset from the physical edges so corner content doesn't get clipped by a round display's
    // bezel - the corners of a rectangular layout are the parts furthest from its center.
    let area = frame.area().inner(Margin {
        horizontal: 4,
        vertical: 2,
    });

    let [tabs_area, body_area, /* help_area */] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        //Constraint::Length(1),
    ])
    .areas(area);

    draw_tabs(frame, tabs_area, app.screen);

    match app.screen {
        Screen::Scan => views::scan::draw(frame, body_area),
        Screen::Error => views::error::draw(frame, body_area, app),
        Screen::Output => views::output::draw(frame, body_area, app),
        //         Screen::Tasks => draw_tasks(frame, body_area, app),
    }

    //draw_help(frame, help_area, app.screen);
}

fn draw_tabs(frame: &mut Frame, area: Rect, current: Screen) {
    let titles = Screen::ALL.iter().map(|s| s.title());
    let selected = Screen::ALL.iter().position(|s| *s == current).unwrap_or(0);
    let tabs = Tabs::new(titles)
        //.block(Block::bordered().title("ITSO Scanner"))
        .style(Style::new().fg(Color::White).bg(Color::Black))
        .highlight_style(Style::new().fg(Color::Black).bg(Color::Cyan).bold())
        .select(selected);
    frame.render_widget(tabs, area);
}

/* fn draw_tasks(frame: &mut Frame, area: Rect, app: &mut App) {
    let items: Vec<ListItem> = app
        .tasks
        .iter()
        .map(|task| {
            let marker = if task.done { "[x]" } else { "[ ]" };
            let style = if task.done {
                Style::new()
                    .fg(Color::Green)
                    .add_modifier(Modifier::CROSSED_OUT)
            } else {
                Style::new()
            };
            ListItem::new(format!("{marker} {}", task.label)).style(style)
        })
        .collect();

    let list = List::new(items)
        .block(Block::bordered().title("Tasks"))
        .highlight_style(Style::new().bg(Color::Cyan).fg(Color::Black))
        .highlight_symbol("> ");

    frame.render_stateful_widget(list, area, &mut app.task_state);
} */

/*  fn draw_help(frame: &mut Frame, area: Rect, screen: Screen) {
    let hint = match screen {
        Screen::Home => "Tab: switch screen  |  q: quit",
    };
    let help = Paragraph::new(hint).style(Style::new().fg(Color::DarkGray));
    frame.render_widget(help, area);
}
 */
