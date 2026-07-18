use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;
use ratatui::widgets::ListState;

use crate::actions::{apply_ready_actions, write_log};
use crate::app::build_configured_plan;
use crate::config::load_config;
use crate::types::{ActionStatus, FileAction};

pub const SIDEBAR_ACTIONS: [&str; 3] = ["Plan", "Apply", "Salir"];

/// Fotogramas del spinner, estilo braille (el mismo tipo de animación
/// que usa lazygit mientras espera un comando de git en segundo plano).
pub const SPINNER_FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Cuánto dura el resaltado ("flash") de la barra de Estado justo
/// después de que termina una operación, antes de volver a su color
/// normal.
const STATUS_FLASH_DURATION: Duration = Duration::from_millis(1200);

/// Qué panel recibe las teclas de flecha/j-k en este momento. El
/// sidebar de acciones siempre está visible; el foco se mueve al
/// panel principal solo cuando hay una lista que recorrer.
#[derive(Debug, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    MainList,
}

/// Contenido del panel principal (derecha).
pub enum MainContent {
    /// Presentación de qué es Atlas-Order: al iniciar, o al volver
    /// del panel de lista.
    Welcome,
    /// El plan se está calculando en un hilo aparte; `receiver`
    /// entrega el resultado cuando esté listo, sin bloquear la
    /// interfaz mientras tanto (así el spinner puede animarse).
    Loading {
        confirm_apply: bool,
        receiver: Receiver<Vec<FileAction>>,
    },
    /// El plan ya se calculó y se muestra en una lista con scroll.
    Plan {
        actions: Vec<FileAction>,
        list_state: ListState,
        /// Si es `true`, estamos aquí porque el usuario eligió
        /// "Apply": aparece un popup de confirmación y/n antes de
        /// mover nada. Si es `false`, es solo lectura (vino de "Plan").
        confirm_apply: bool,
    },
}

/// Resultado de la última vez que se ejecutó `apply`, para la barra
/// de estado inferior. Persiste hasta la siguiente ejecución.
pub struct LastRun {
    pub summary: String,
    pub log_path: Option<PathBuf>,
    /// Cuándo terminó, para poder mostrar el "flash" solo un
    /// instante y luego asentarse en el color normal.
    pub finished_at: Instant,
}

impl LastRun {
    pub fn is_flashing(&self) -> bool {
        self.finished_at.elapsed() < STATUS_FLASH_DURATION
    }
}

pub struct App {
    pub should_quit: bool,
    pub focus: Focus,
    pub sidebar_index: usize,
    pub main_content: MainContent,
    pub last_run: Option<LastRun>,
    /// Fotograma actual del spinner (avanza en cada tick, ver
    /// `on_tick`). Independiente de si algo se está cargando: solo se
    /// usa mientras `main_content` es `Loading`.
    pub spinner_frame: usize,
}

impl App {
    pub fn new() -> Self {
        Self {
            should_quit: false,
            focus: Focus::Sidebar,
            sidebar_index: 0,
            main_content: MainContent::Welcome,
            last_run: None,
            spinner_frame: 0,
        }
    }

    /// Se llama en cada tick del loop de eventos (ver `ui::mod`),
    /// llegue o no una tecla. Avanza el spinner y revisa si el plan
    /// que se estaba calculando en segundo plano ya terminó.
    pub fn on_tick(&mut self) {
        self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();

        if let MainContent::Loading {
            confirm_apply,
            receiver,
        } = &self.main_content
        {
            if let Ok(actions) = receiver.try_recv() {
                let confirm_apply = *confirm_apply;
                let mut list_state = ListState::default();
                list_state.select(if actions.is_empty() { None } else { Some(0) });
                self.main_content = MainContent::Plan {
                    actions,
                    list_state,
                    confirm_apply,
                };
                self.focus = Focus::MainList;
            }
        }
    }

    pub fn on_key(&mut self, key: KeyCode) {
        if matches!(self.main_content, MainContent::Loading { .. }) {
            self.on_key_loading(key);
            return;
        }

        match self.focus {
            Focus::Sidebar => self.on_key_sidebar(key),
            Focus::MainList => self.on_key_main_list(key),
        }
    }

    fn on_key_loading(&mut self, key: KeyCode) {
        // El hilo de fondo sigue corriendo hasta terminar igual (no
        // hay forma segura de cancelarlo a mitad de un fs::read_dir),
        // pero la interfaz deja de esperar su resultado: al llegar,
        // `on_tick` lo recibirá y simplemente no hará nada porque
        // `main_content` ya cambió.
        if matches!(key, KeyCode::Esc | KeyCode::Char('q')) {
            self.return_to_sidebar();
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

    /// Lanza el cálculo del plan en un hilo aparte (misma función que
    /// usa la CLI: fuentes resueltas + exclusiones aplicadas) y pone
    /// el panel principal en `Loading` mientras tanto. No modifica el
    /// sistema de archivos.
    fn load_plan(&mut self, confirm_apply: bool) {
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            let config = load_config();
            let actions = build_configured_plan(&config);
            // Si la interfaz ya no está esperando (el usuario canceló
            // con Esc), el receiver se soltó y este send simplemente
            // falla sin que nadie lo note: no hay nada que limpiar.
            let _ = sender.send(actions);
        });

        self.main_content = MainContent::Loading {
            confirm_apply,
            receiver,
        };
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

        self.last_run = Some(LastRun {
            summary,
            log_path,
            finished_at: Instant::now(),
        });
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
