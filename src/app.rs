use crossterm::event::{KeyCode, KeyEvent};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
}

impl Screen {
    pub const ALL: [Screen; 1] = [Screen::Home];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Home => "Home",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|s| *s == self).unwrap()
    }
}

pub struct Task {
    pub label: &'static str,
    pub done: bool,
}

pub struct App {
    pub screen: Screen,
    pub should_quit: bool,
    pub volume: u16,
    pub notifications: bool,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::Home,
            should_quit: false,
            volume: 70,
            notifications: true,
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

    fn next_screen(&mut self) {
        self.screen = Screen::ALL[(self.screen.index() + 1) % Screen::ALL.len()];
    }

    fn prev_screen(&mut self) {
        let len = Screen::ALL.len();
        self.screen = Screen::ALL[(self.screen.index() + len - 1) % len];
    }
}
