use std::path::PathBuf;

use crossterm::event::KeyCode;
use ratatui::widgets::ListState;

use crate::actions::{apply_ready_actions, write_log};
use crate::app::build_configured_plan;
use crate::config::load_config;
use crate::types::{ActionStatus, FileAction};

pub const MENU_ITEMS: [&str; 3] = [
    "Plan — revisar el plan de organización (no modifica nada)",
    "Apply — mover archivos Ready (con confirmación)",
    "Salir",
];

#[derive(Debug)]
pub enum Screen {
    MainMenu,
    Review,
    Report,
}

#[derive(Debug)]
pub struct ReportSummary {
    pub moved: usize,
    pub failed: Vec<(PathBuf, String)>,
    pub log_path: Option<PathBuf>,
}

pub struct App {
    pub screen: Screen,
    pub should_quit: bool,
    pub menu_index: usize,
    pub actions: Vec<FileAction>,
    pub list_state: ListState,
    /// Si estamos en `Review` porque el usuario eligió "Apply", se
    /// muestra un pie con confirmación y/n antes de mover nada. Si
    /// vino de "Plan", la pantalla es de solo lectura.
    pub confirm_apply: bool,
    pub report: Option<ReportSummary>,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::MainMenu,
            should_quit: false,
            menu_index: 0,
            actions: Vec::new(),
            list_state: ListState::default(),
            confirm_apply: false,
            report: None,
        }
    }

    pub fn on_key(&mut self, key: KeyCode) {
        match self.screen {
            Screen::MainMenu => self.on_key_main_menu(key),
            Screen::Review => self.on_key_review(key),
            Screen::Report => self.on_key_report(key),
        }
    }

    fn on_key_main_menu(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => {
                self.menu_index = self.menu_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.menu_index = (self.menu_index + 1).min(MENU_ITEMS.len() - 1);
            }
            KeyCode::Enter => match self.menu_index {
                0 => self.enter_review(false),
                1 => self.enter_review(true),
                _ => self.should_quit = true,
            },
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            _ => {}
        }
    }

    fn enter_review(&mut self, confirm_apply: bool) {
        let config = load_config();
        self.actions = build_configured_plan(&config);
        self.list_state.select(if self.actions.is_empty() {
            None
        } else {
            Some(0)
        });
        self.confirm_apply = confirm_apply;
        self.screen = Screen::Review;
    }

    fn on_key_review(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Char('y') if self.confirm_apply => self.do_apply(),
            KeyCode::Char('n') if self.confirm_apply => self.back_to_menu(),
            KeyCode::Esc | KeyCode::Char('q') => self.back_to_menu(),
            _ => {}
        }
    }

    fn on_key_report(&mut self, _key: KeyCode) {
        self.back_to_menu();
    }

    fn back_to_menu(&mut self) {
        self.screen = Screen::MainMenu;
        self.confirm_apply = false;
        self.report = None;
    }

    fn move_selection(&mut self, delta: i32) {
        let len = self.actions.len();
        if len == 0 {
            return;
        }
        let current = self.list_state.selected().unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, len as i32 - 1);
        self.list_state.select(Some(next as usize));
    }

    /// Mueve únicamente las acciones `Ready` (igual que `apply` en la
    /// CLI). Mover proyectos completos, uno por uno, se deja para una
    /// versión posterior de la TUI; en esta primera versión esa parte
    /// del flujo sigue siendo exclusiva de la CLI.
    fn do_apply(&mut self) {
        let result = apply_ready_actions(&self.actions);
        let log_path = if result.moved.is_empty() {
            None
        } else {
            write_log(&result.moved).ok()
        };

        self.report = Some(ReportSummary {
            moved: result.moved.len(),
            failed: result.failed,
            log_path,
        });
        self.screen = Screen::Report;
    }

    pub fn count_by_status(&self, status: ActionStatus) -> usize {
        self.actions.iter().filter(|a| a.status == status).count()
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
