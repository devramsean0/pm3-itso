use crossterm::event::{KeyCode, KeyEvent};
use ratatui::widgets::ListState;

/// The screens the app can show. [`Screen::ALL`] defines both the tab order and
/// the number keys (`1`, `2`, `3`, ...) used to jump straight to a screen.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Home,
    Tasks,
    Settings,
}

impl Screen {
    pub const ALL: [Screen; 3] = [Screen::Home, Screen::Tasks, Screen::Settings];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Home => "Home",
            Screen::Tasks => "Tasks",
            Screen::Settings => "Settings",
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
    pub tasks: Vec<Task>,
    pub task_state: ListState,
    pub volume: u16,
    pub notifications: bool,
}

impl App {
    pub fn new() -> Self {
        let mut task_state = ListState::default();
        task_state.select(Some(0));
        Self {
            screen: Screen::Home,
            should_quit: false,
            tasks: vec![
                Task {
                    label: "Wire up mousefood backend",
                    done: true,
                },
                Task {
                    label: "Flash to the framebuffer",
                    done: false,
                },
                Task {
                    label: "Admire the pixels",
                    done: false,
                },
            ],
            task_state,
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
            KeyCode::Down | KeyCode::Char('j') => self.on_down(),
            KeyCode::Up | KeyCode::Char('k') => self.on_up(),
            KeyCode::Enter | KeyCode::Char(' ') => self.on_select(),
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

    fn on_down(&mut self) {
        match self.screen {
            Screen::Tasks => self.task_state.select_next(),
            Screen::Settings => self.volume = self.volume.saturating_sub(5),
            Screen::Home => {}
        }
    }

    fn on_up(&mut self) {
        match self.screen {
            Screen::Tasks => self.task_state.select_previous(),
            Screen::Settings => self.volume = (self.volume + 5).min(100),
            Screen::Home => {}
        }
    }

    fn on_select(&mut self) {
        match self.screen {
            Screen::Tasks => {
                if let Some(i) = self.task_state.selected() {
                    if let Some(task) = self.tasks.get_mut(i) {
                        task.done = !task.done;
                    }
                }
            }
            Screen::Settings => self.notifications = !self.notifications,
            Screen::Home => {}
        }
    }
}
