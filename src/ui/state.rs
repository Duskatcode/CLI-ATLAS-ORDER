use std::path::PathBuf;

use crossterm::event::KeyCode;
use ratatui::widgets::ListState;

use crate::actions::{apply_ready_actions, write_log};
use crate::app::build_configured_plan;
use crate::config::load_config;
use crate::types::{ActionStatus, FileAction};

pub const SIDEBAR_ACTIONS: [&str; 3] = ["Plan", "Apply", "Salir"];

/// Qué panel recibe las teclas de flecha/j-k en este momento. El
/// sidebar de acciones siempre está visible; el foco se mueve al
/// panel principal solo cuando hay una lista que recorrer.
#[derive(Debug, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    MainList,
}

/// Contenido del panel principal (derecha). Al iniciar la app, o
/// tras volver del panel de lista, se muestra `Welcome`: una
/// presentación de qué es Atlas-Order. Al elegir "Plan" o "Apply" en
/// el sidebar, pasa a `Plan` con la lista de acciones calculada.
pub enum MainContent {
    Welcome,
    Plan {
        actions: Vec<FileAction>,
        list_state: ListState,
        /// Si es `true`, estamos aquí porque el usuario eligió
        /// "Apply": la lista pide confirmación y/n antes de mover
        /// nada. Si es `false`, es solo lectura (vino de "Plan").
        confirm_apply: bool,
    },
}

/// Resultado de la última vez que se ejecutó `apply`, para la barra
/// de estado inferior. Persiste hasta la siguiente ejecución.
pub struct LastRun {
    pub summary: String,
    pub log_path: Option<PathBuf>,
}

pub struct App {
    pub should_quit: bool,
    pub focus: Focus,
    pub sidebar_index: usize,
    pub main_content: MainContent,
    pub last_run: Option<LastRun>,
}

impl App {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            focus: Focus::Sidebar,
            sidebar_index: 0,
            main_content: MainContent::Welcome,
            last_run: None,
        }
    }

    pub fn on_key(&mut self, key: KeyCode) {
        match self.focus {
            Focus::Sidebar => self.on_key_sidebar(key),
            Focus::MainList => self.on_key_main_list(key),
        }
    }

    fn on_key_sidebar(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => {
                self.sidebar_index = self.sidebar_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.sidebar_index = (self.sidebar_index + 1).min(SIDEBAR_ACTIONS.len() - 1);
            }
            KeyCode::Enter => match self.sidebar_index {
                0 => self.load_plan(false),
                1 => self.load_plan(true),
                _ => self.should_quit = true,
            },
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            _ => {}
        }
    }

    /// Genera el plan (misma función que usa la CLI: fuentes
    /// resueltas + exclusiones aplicadas) y lo muestra en el panel
    /// principal. No modifica el sistema de archivos.
    fn load_plan(&mut self, confirm_apply: bool) {
        let config = load_config();
        let actions = build_configured_plan(&config);

        let mut list_state = ListState::default();
        list_state.select(if actions.is_empty() { None } else { Some(0) });

        self.main_content = MainContent::Plan {
            actions,
            list_state,
            confirm_apply,
        };
        self.focus = Focus::MainList;
    }

    fn on_key_main_list(&mut self, key: KeyCode) {
        let MainContent::Plan {
            confirm_apply,
            actions,
            ..
        } = &self.main_content
        else {
            return;
        };
        let confirm_apply = *confirm_apply;
        let has_ready = actions
            .iter()
            .any(|action| action.status == ActionStatus::Ready);

        match key {
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Char('y') if confirm_apply && has_ready => self.do_apply(),
            KeyCode::Char('n') if confirm_apply => self.return_to_sidebar(),
            KeyCode::Esc | KeyCode::Char('q') => self.return_to_sidebar(),
            _ => {}
        }
    }

    fn return_to_sidebar(&mut self) {
        self.main_content = MainContent::Welcome;
        self.focus = Focus::Sidebar;
    }

    fn move_selection(&mut self, delta: i32) {
        let MainContent::Plan {
            actions,
            list_state,
            ..
        } = &mut self.main_content
        else {
            return;
        };

        let len = actions.len();
        if len == 0 {
            return;
        }
        let current = list_state.selected().unwrap_or(0) as i32;
        let next = (current + delta).clamp(0, len as i32 - 1);
        list_state.select(Some(next as usize));
    }

    /// Mueve únicamente las acciones `Ready` (igual que `apply` en la
    /// CLI). Mover proyectos completos, uno por uno, se deja para una
    /// versión posterior de la TUI; en esta primera versión esa parte
    /// del flujo sigue siendo exclusiva de la CLI.
    fn do_apply(&mut self) {
        let MainContent::Plan { actions, .. } = &self.main_content else {
            return;
        };

        let result = apply_ready_actions(actions);
        let log_path = if result.moved.is_empty() {
            None
        } else {
            write_log(&result.moved).ok()
        };

        let summary = if result.failed.is_empty() {
            format!(
                "Apply: {} archivos movidos correctamente.",
                result.moved.len()
            )
        } else {
            format!(
                "Apply: {} movidos, {} fallaron.",
                result.moved.len(),
                result.failed.len()
            )
        };

        self.last_run = Some(LastRun { summary, log_path });
        self.return_to_sidebar();
    }

    pub fn count_by_status(actions: &[FileAction], status: ActionStatus) -> usize {
        actions.iter().filter(|a| a.status == status).count()
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}
