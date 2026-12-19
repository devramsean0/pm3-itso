use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::Line;
use ratatui::widgets::{Block, Gauge, List, ListItem, Paragraph, Tabs};
use ratatui::Frame;

use crate::app::{App, Screen};

pub fn draw(frame: &mut Frame, app: &mut App) {
    // Inset from the physical edges so corner content doesn't get clipped by a round display's
    // bezel - the corners of a rectangular layout are the parts furthest from its center.
    let area = frame.area().inner(Margin {
        horizontal: 4,
        vertical: 2,
    });

    let [tabs_area, body_area, help_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);

    draw_tabs(frame, tabs_area, app.screen);

    match app.screen {
        Screen::Home => draw_home(frame, body_area),
        Screen::Tasks => draw_tasks(frame, body_area, app),
        Screen::Settings => draw_settings(frame, body_area, app),
    }

    draw_help(frame, help_area, app.screen);
}

fn draw_tabs(frame: &mut Frame, area: Rect, current: Screen) {
    let titles = Screen::ALL.iter().map(|s| s.title());
    let selected = Screen::ALL.iter().position(|s| *s == current).unwrap_or(0);
    let tabs = Tabs::new(titles)
        .block(Block::bordered().title(" Multiscreen Ratatui Demo "))
        .highlight_style(Style::new().fg(Color::Black).bg(Color::Cyan).bold())
        .select(selected);
    frame.render_widget(tabs, area);
}

fn draw_home(frame: &mut Frame, area: Rect) {
    let text = vec![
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
        .alignment(Alignment::Left);
    frame.render_widget(paragraph, area);
}

fn draw_tasks(frame: &mut Frame, area: Rect, app: &mut App) {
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
}

fn draw_settings(frame: &mut Frame, area: Rect, app: &App) {
    let outer = Block::bordered().title("Settings");
    let inner_area = outer.inner(area);
    frame.render_widget(outer, area);

    let [volume_area, notif_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Length(3)])
            .margin(1)
            .areas(inner_area);

    let gauge = Gauge::default()
        .block(Block::bordered().title("Volume (Up/Down)"))
        .gauge_style(Style::new().fg(Color::Cyan))
        .percent(app.volume);
    frame.render_widget(gauge, volume_area);

    let notif_text = if app.notifications {
        "Enabled"
    } else {
        "Disabled"
    };
    let notif_style = if app.notifications {
        Style::new().fg(Color::Green)
    } else {
        Style::new().fg(Color::Red)
    };
    let notif = Paragraph::new(notif_text)
        .style(notif_style)
        .block(Block::bordered().title("Notifications (Enter/Space to toggle)"));
    frame.render_widget(notif, notif_area);
}

fn draw_help(frame: &mut Frame, area: Rect, screen: Screen) {
    let hint = match screen {
        Screen::Home => "Tab: switch screen  |  q: quit",
        Screen::Tasks => "Up/Down: select  Enter/Space: toggle  Tab: switch screen  q: quit",
        Screen::Settings => {
            "Up/Down: volume  Enter/Space: toggle notifications  Tab: switch screen  q: quit"
        }
    };
    let help = Paragraph::new(hint).style(Style::new().fg(Color::DarkGray));
    frame.render_widget(help, area);
}
