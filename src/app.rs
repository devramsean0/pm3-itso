use crossterm::event::{KeyCode, KeyEvent};

use crate::itso::Card;
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Scan,
    Error,
    Output,
}

impl Screen {
    pub const ALL: [Screen; 2] = [Screen::Scan, Screen::Output];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Scan => "Scan",
            Screen::Error => "Error",
            Screen::Output => "Output",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap()
    }
}

pub struct App {
    pub screen: Screen,
    pub should_quit: bool,
    pub card_data: Option<Card>,
    pub err_msg: Option<String>,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::Scan,
            should_quit: false,
            card_data: None,
            err_msg: None,
        }
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => self.next_screen(),
            KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => self.prev_screen(),
            KeyCode::Char(c @ '1'..='3') => {
                let idx = c as usize - '1' as usize;
                self.screen = Screen::ALL[idx];
            }
            _ => {}
        }
    }

    pub fn set_screen(&mut self, screen: Screen) {
        self.screen = screen;
    }

    fn next_screen(&mut self) {
        self.screen = Screen::ALL[(self.screen.index() + 1) % Screen::ALL.len()];
    }

    fn prev_screen(&mut self) {
        let len = Screen::ALL.len();
        self.screen = Screen::ALL[(self.screen.index() + len - 1) % len];
    }
}
