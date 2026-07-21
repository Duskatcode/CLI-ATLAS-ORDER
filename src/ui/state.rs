use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;
use ratatui::widgets::ListState;

use crate::actions::{
    apply_ready_actions, find_latest_log, mark_as_undone, move_path, read_log, undo_moves,
    write_log, MoveRecord,
};
use crate::app::{build_configured_plan, duplicate_candidates};
use crate::audit::{audit_projects, AuditIssue};
use crate::config::{config_path, load_config, resolve_sources, write_default_config_if_missing};
use crate::duplicates::{find_duplicate_groups, rename_with_suffix, DuplicateGroup};
use crate::scanner::{scan_sources, ScanEntry};
use crate::types::{ActionStatus, FileAction};

/// Todas las acciones de Atlas-Order alcanzables desde la TUI. Cada
/// entrada del sidebar mapea a una de estas — no hay ninguna acción
/// que se resuelva por fuera de este enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionKind {
    Scan,
    Plan,
    Apply,
    Undo,
    Duplicates,
    Config,
    Audit,
}

pub const SIDEBAR_ACTIONS: [(&str, ActionKind); 7] = [
    ("Scan", ActionKind::Scan),
    ("Plan", ActionKind::Plan),
    ("Apply", ActionKind::Apply),
    ("Undo", ActionKind::Undo),
    ("Duplicates", ActionKind::Duplicates),
    ("Config", ActionKind::Config),
    ("Audit", ActionKind::Audit),
];
/// Entrada extra del sidebar que no es una acción de negocio.
pub const QUIT_LABEL: &str = "Salir";

/// Fotogramas del spinner, estilo braille (el mismo tipo de animación
/// que usa lazygit mientras espera un comando de git en segundo plano).
pub const SPINNER_FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];

/// Cuánto dura el resaltado ("flash") de la barra de Estado justo
/// después de que termina una operación.
const STATUS_FLASH_DURATION: Duration = Duration::from_millis(1200);

/// Qué panel recibe las teclas de flecha/j-k en este momento.
#[derive(Debug, PartialEq, Eq)]
pub enum Focus {
    Sidebar,
    MainList,
}

/// Resultado que entrega el hilo de fondo de `dispatch`, uno por cada
/// `ActionKind`. Es el "endpoint" de llegada: `on_tick` lo recibe y
/// `on_action_output` decide qué mostrar, sin que ninguna acción
/// tenga un camino especial fuera de este canal.
enum ActionOutput {
    Scan(Vec<ScanEntry>),
    Plan(Vec<FileAction>),
    Undo(UndoLoad),
    Duplicates(Vec<DuplicateGroup>),
    Config(ConfigSnapshot),
    Audit(Vec<AuditIssue>),
}

enum UndoLoad {
    NoLog,
    ReadError(String),
    Loaded {
        log_path: PathBuf,
        moves: Vec<MoveRecord>,
    },
}

pub struct ConfigSnapshot {
    pub created: bool,
    pub path: PathBuf,
    pub sources: Vec<PathBuf>,
    pub exclusions: Vec<String>,
}

/// Un duplicado pendiente de decisión, aplanado a partir de los
/// grupos que devuelve `find_duplicate_groups`: uno por cada copia
/// que no es el "original" (primera ruta en orden alfabético del
/// grupo). El original nunca aparece aquí, nunca se toca.
pub struct DuplicateItem {
    pub original: PathBuf,
    pub duplicate: PathBuf,
    pub resolution: Option<DuplicateResolution>,
}

#[derive(Clone)]
pub enum DuplicateResolution {
    Deleted,
    Renamed(PathBuf),
    Failed(String),
}

/// Contenido del panel principal (derecha).
pub enum MainContent {
    /// Presentación de qué es Atlas-Order: al iniciar, o al volver
    /// del panel de lista.
    Welcome,
    /// Se está esperando el resultado de `dispatch(kind)` en segundo
    /// plano; el spinner anima mientras tanto.
    Loading(ActionKind),
    /// Resultado de `Scan`: solo lectura, sin clasificar.
    Scan {
        entries: Vec<ScanEntry>,
        list_state: ListState,
    },
    /// Resultado de `Plan` o de la primera fase de `Apply`.
    Plan {
        actions: Vec<FileAction>,
        list_state: ListState,
        /// Si es `true`, venimos de "Apply": aparece un popup de
        /// confirmación y/n antes de mover nada.
        confirm_apply: bool,
        /// Índices (sobre `actions`) que el usuario marcó para no
        /// tocar en esta sesión, con `i`. Solo vive en memoria: un
        /// nuevo `Plan`/`Apply` vuelve a calcular el plan desde cero
        /// y empieza sin nada ignorado.
        ignored: HashSet<usize>,
    },
    /// Segunda fase de `Apply`: preguntar, una por una, si mover cada
    /// carpeta de proyecto detectada. Nunca hay "sí a todos".
    ConfirmProjects {
        projects: Vec<FileAction>,
        current: usize,
        moved_so_far: Vec<MoveRecord>,
        /// Cuántos archivos `Ready` fallaron al moverse en la primera
        /// fase (antes de llegar a esta pantalla). Se arrastra hasta
        /// `finish_apply` para que el resumen final no lo pierda.
        failed_so_far: usize,
    },
    /// No hay ningún log de aplicación pendiente de deshacer.
    UndoEmpty(String),
    /// Popup de confirmación para `Undo`: hay un log cargado,
    /// esperando `y`/`n`.
    ConfirmUndo {
        log_path: PathBuf,
        moves: Vec<MoveRecord>,
    },
    /// Lista aplanada de duplicados pendientes de decisión.
    Duplicates {
        items: Vec<DuplicateItem>,
        list_state: ListState,
    },
    /// Resultado de `Config`: solo lectura.
    Config(ConfigSnapshot),
    /// Resultado de `Audit`: solo lectura, lista de problemas de
    /// organización encontrados en `Projects/` (vacía si todo está
    /// bien).
    Audit(Vec<AuditIssue>),
}

/// Resultado de la última operación mutable (Apply/Undo) en esta
/// sesión, para la barra de Estado inferior. Persiste hasta la
/// siguiente; se resalta un instante justo después de fijarse.
pub struct LastRun {
    pub summary: String,
    pub log_path: Option<PathBuf>,
    finished_at: Instant,
}

impl LastRun {
    fn new(summary: String, log_path: Option<PathBuf>) -> Self {
        Self {
            summary,
            log_path,
            finished_at: Instant::now(),
        }
    }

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
    pub spinner_frame: usize,
    /// Canal de la acción en curso, si hay una. Separado de
    /// `main_content` porque `Receiver` no puede clonarse ni vivir
    /// dentro de un valor que también queremos poder mover/reemplazar
    /// libremente al dibujar.
    pending: Option<(ActionKind, Receiver<ActionOutput>)>,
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
            pending: None,
        }
    }

    /// Se llama en cada tick del loop de eventos, llegue o no una
    /// tecla. Avanza el spinner y revisa si la acción en curso ya
    /// entregó su resultado por el canal.
    pub fn on_tick(&mut self) {
        self.spinner_frame = (self.spinner_frame + 1) % SPINNER_FRAMES.len();

        if let Some((kind, receiver)) = &self.pending {
            if let Ok(output) = receiver.try_recv() {
                let kind = *kind;
                self.pending = None;
                self.on_action_output(kind, output);
            }
        }
    }

    pub fn on_key(&mut self, key: KeyCode) {
        if self.pending.is_some() {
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
        // hay forma segura de interrumpir un fs::read_dir o un hash a
        // mitad de camino), pero la interfaz deja de esperarlo: al
        // llegar, `on_tick` ya no encontrará `pending` y lo ignorará.
        if matches!(key, KeyCode::Esc | KeyCode::Char('q')) {
            self.pending = None;
            self.return_to_sidebar();
        }
    }

    fn on_key_sidebar(&mut self, key: KeyCode) {
        let total_items = SIDEBAR_ACTIONS.len() + 1; // + "Salir"
        match key {
            KeyCode::Up | KeyCode::Char('k') => {
                self.sidebar_index = self.sidebar_index.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.sidebar_index = (self.sidebar_index + 1).min(total_items - 1);
            }
            KeyCode::Enter => {
                if self.sidebar_index < SIDEBAR_ACTIONS.len() {
                    self.dispatch(SIDEBAR_ACTIONS[self.sidebar_index].1);
                } else {
                    self.should_quit = true;
                }
            }
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            _ => {}
        }
    }

    /// El "endpoint" de salida: lanza la acción en un hilo aparte y
    /// deja `main_content` en `Loading` mientras tanto. Toda acción
    /// nueva se agrega dando una rama aquí y otra en
    /// `on_action_output`; no hay otro camino para ejecutar nada.
    fn dispatch(&mut self, kind: ActionKind) {
        let (sender, receiver) = mpsc::channel();

        thread::spawn(move || {
            let output = match kind {
                ActionKind::Scan => {
                    let config = load_config();
                    let sources = resolve_sources(&config);
                    ActionOutput::Scan(scan_sources(&sources))
                }
                ActionKind::Plan | ActionKind::Apply => {
                    let config = load_config();
                    ActionOutput::Plan(build_configured_plan(&config))
                }
                ActionKind::Undo => {
                    let load = match find_latest_log() {
                        None => UndoLoad::NoLog,
                        Some(log_path) => match read_log(&log_path) {
                            Ok(log) if log.moves.is_empty() => UndoLoad::NoLog,
                            Ok(log) => UndoLoad::Loaded {
                                log_path,
                                moves: log.moves,
                            },
                            Err(err) => UndoLoad::ReadError(err.to_string()),
                        },
                    };
                    ActionOutput::Undo(load)
                }
                ActionKind::Duplicates => {
                    let config = load_config();
                    let actions = build_configured_plan(&config);
                    let candidates = duplicate_candidates(&actions);
                    ActionOutput::Duplicates(find_duplicate_groups(&candidates))
                }
                ActionKind::Config => {
                    let path = config_path();
                    let created = write_default_config_if_missing(&path).unwrap_or(false);
                    let config = load_config();
                    ActionOutput::Config(ConfigSnapshot {
                        created,
                        path,
                        sources: resolve_sources(&config),
                        exclusions: config.exclusions,
                    })
                }
                ActionKind::Audit => {
                    let config = load_config();
                    let sources = resolve_sources(&config);
                    ActionOutput::Audit(audit_projects(&sources))
                }
            };
            // Si la interfaz ya no está esperando (Esc canceló), esto
            // simplemente falla en silencio: no hay nada que limpiar.
            let _ = sender.send(output);
        });

        self.main_content = MainContent::Loading(kind);
        self.pending = Some((kind, receiver));
    }

    /// El "endpoint" de entrada: recibe lo que produjo `dispatch` y
    /// decide qué panel mostrar. Cada `ActionKind` tiene aquí su
    /// única rama de interpretación.
    fn on_action_output(&mut self, kind: ActionKind, output: ActionOutput) {
        match (kind, output) {
            (ActionKind::Scan, ActionOutput::Scan(entries)) => {
                let mut list_state = ListState::default();
                list_state.select(if entries.is_empty() { None } else { Some(0) });
                self.main_content = MainContent::Scan {
                    entries,
                    list_state,
                };
                self.focus = Focus::MainList;
            }
            (ActionKind::Plan, ActionOutput::Plan(actions))
            | (ActionKind::Apply, ActionOutput::Plan(actions)) => {
                let mut list_state = ListState::default();
                list_state.select(if actions.is_empty() { None } else { Some(0) });
                self.main_content = MainContent::Plan {
                    actions,
                    list_state,
                    confirm_apply: kind == ActionKind::Apply,
                    ignored: HashSet::new(),
                };
                self.focus = Focus::MainList;
            }
            (ActionKind::Undo, ActionOutput::Undo(UndoLoad::NoLog)) => {
                self.main_content = MainContent::UndoEmpty(
                    "No hay ninguna operación previa registrada para deshacer.".to_string(),
                );
                self.focus = Focus::MainList;
            }
            (ActionKind::Undo, ActionOutput::Undo(UndoLoad::ReadError(err))) => {
                self.main_content =
                    MainContent::UndoEmpty(format!("No se pudo leer el último log: {err}"));
                self.focus = Focus::MainList;
            }
            (ActionKind::Undo, ActionOutput::Undo(UndoLoad::Loaded { log_path, moves })) => {
                self.main_content = MainContent::ConfirmUndo { log_path, moves };
                self.focus = Focus::MainList;
            }
            (ActionKind::Duplicates, ActionOutput::Duplicates(groups)) => {
                let items: Vec<DuplicateItem> = groups
                    .into_iter()
                    .filter_map(|group| {
                        let mut paths = group.paths;
                        paths.sort();
                        let mut iter = paths.into_iter();
                        let original = iter.next()?;
                        Some(iter.map(move |duplicate| DuplicateItem {
                            original: original.clone(),
                            duplicate,
                            resolution: None,
                        }))
                    })
                    .flatten()
                    .collect();

                let mut list_state = ListState::default();
                list_state.select(if items.is_empty() { None } else { Some(0) });
                self.main_content = MainContent::Duplicates { items, list_state };
                self.focus = Focus::MainList;
            }
            (ActionKind::Config, ActionOutput::Config(snapshot)) => {
                self.main_content = MainContent::Config(snapshot);
                self.focus = Focus::MainList;
            }
            (ActionKind::Audit, ActionOutput::Audit(issues)) => {
                self.main_content = MainContent::Audit(issues);
                self.focus = Focus::MainList;
            }
            _ => unreachable!("dispatch y on_action_output deben mantenerse en sync"),
        }
    }

    fn on_key_main_list(&mut self, key: KeyCode) {
        // Copiamos el enum discriminante para poder tomar prestado
        // `self` mutablemente después sin pelear con el borrow
        // checker por matchear sobre `self.main_content`.
        match &self.main_content {
            MainContent::Plan { .. } => self.on_key_plan(key),
            MainContent::ConfirmProjects { .. } => self.on_key_confirm_projects(key),
            MainContent::ConfirmUndo { .. } => self.on_key_confirm_undo(key),
            MainContent::Duplicates { .. } => self.on_key_duplicates(key),
            MainContent::Scan { .. } => self.on_key_scan(key),
            MainContent::UndoEmpty(_) | MainContent::Config(_) | MainContent::Audit(_) => {
                if matches!(key, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter) {
                    self.return_to_sidebar();
                }
            }
            MainContent::Welcome | MainContent::Loading(_) => {}
        }
    }

    fn on_key_scan(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => self.move_scan_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_scan_selection(1),
            KeyCode::Esc | KeyCode::Char('q') => self.return_to_sidebar(),
            _ => {}
        }
    }

    fn move_scan_selection(&mut self, delta: i32) {
        let MainContent::Scan {
            entries,
            list_state,
        } = &mut self.main_content
        else {
            return;
        };
        move_list_selection(list_state, entries.len(), delta);
    }

    fn on_key_plan(&mut self, key: KeyCode) {
        let MainContent::Plan {
            actions,
            confirm_apply,
            ignored,
            list_state,
        } = &self.main_content
        else {
            return;
        };
        let confirm_apply = *confirm_apply;
        let has_ready = actions
            .iter()
            .enumerate()
            .any(|(i, action)| action.status == ActionStatus::Ready && !ignored.contains(&i));
        let selected = list_state.selected();

        match key {
            KeyCode::Up | KeyCode::Char('k') => self.move_plan_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_plan_selection(1),
            KeyCode::Char('i') => {
                if let Some(index) = selected {
                    self.toggle_ignore_plan_item(index);
                }
            }
            KeyCode::Char('y') if confirm_apply && has_ready => self.apply_ready_files(),
            KeyCode::Char('n') if confirm_apply => self.return_to_sidebar(),
            KeyCode::Esc | KeyCode::Char('q') => self.return_to_sidebar(),
            _ => {}
        }
    }

    fn move_plan_selection(&mut self, delta: i32) {
        let MainContent::Plan {
            actions,
            list_state,
            ..
        } = &mut self.main_content
        else {
            return;
        };
        move_list_selection(list_state, actions.len(), delta);
    }

    /// Marca/desmarca un elemento del plan como "ignorado": nunca se
    /// mueve en esta sesión, sin importar su estado (`Ready` o una
    /// carpeta de proyecto detectada). Es puramente en memoria — un
    /// nuevo `Plan`/`Apply` lo olvida, igual que el resto del plan.
    fn toggle_ignore_plan_item(&mut self, index: usize) {
        let MainContent::Plan { ignored, .. } = &mut self.main_content else {
            return;
        };
        if !ignored.remove(&index) {
            ignored.insert(index);
        }
    }

    /// Primera fase de `Apply`: mueve los archivos `Ready` que no
    /// hayan sido marcados como ignorados. Si además hay carpetas de
    /// proyecto detectadas (y no ignoradas), pasa a preguntarlas una
    /// por una; si no, cierra la operación de una vez.
    fn apply_ready_files(&mut self) {
        let MainContent::Plan {
            actions, ignored, ..
        } = &self.main_content
        else {
            return;
        };

        let considered: Vec<FileAction> = actions
            .iter()
            .enumerate()
            .filter(|(i, _)| !ignored.contains(i))
            .map(|(_, action)| action.clone())
            .collect();

        let result = apply_ready_actions(&considered);
        let projects: Vec<FileAction> = considered
            .into_iter()
            .filter(|action| action.status == ActionStatus::SkippedProject)
            .collect();

        if projects.is_empty() {
            self.finish_apply(result.moved, result.failed.len());
        } else {
            self.main_content = MainContent::ConfirmProjects {
                projects,
                current: 0,
                moved_so_far: result.moved,
                failed_so_far: result.failed.len(),
            };
        }
    }

    fn on_key_confirm_projects(&mut self, key: KeyCode) {
        let MainContent::ConfirmProjects {
            projects, current, ..
        } = &self.main_content
        else {
            return;
        };

        if *current >= projects.len() {
            self.finalize_confirm_projects();
            return;
        }

        match key {
            KeyCode::Char('y') => self.move_current_project(),
            KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                self.advance_confirm_projects()
            }
            _ => {}
        }
    }

    fn move_current_project(&mut self) {
        let MainContent::ConfirmProjects {
            projects,
            current,
            moved_so_far,
            ..
        } = &mut self.main_content
        else {
            return;
        };

        let project = &projects[*current];
        if let Some(destination) = project.destination.clone() {
            if !destination.exists() && move_path(&project.source, &destination).is_ok() {
                moved_so_far.push(MoveRecord {
                    source: project.source.clone(),
                    destination,
                });
            }
        }

        self.advance_confirm_projects();
    }

    fn advance_confirm_projects(&mut self) {
        let MainContent::ConfirmProjects {
            projects, current, ..
        } = &mut self.main_content
        else {
            return;
        };
        *current += 1;
        if *current >= projects.len() {
            self.finalize_confirm_projects();
        }
    }

    fn finalize_confirm_projects(&mut self) {
        let MainContent::ConfirmProjects {
            moved_so_far,
            failed_so_far,
            ..
        } = std::mem::replace(&mut self.main_content, MainContent::Welcome)
        else {
            return;
        };
        self.finish_apply(moved_so_far, failed_so_far);
    }

    fn finish_apply(&mut self, moved: Vec<MoveRecord>, failed_count: usize) {
        let log_path = if moved.is_empty() {
            None
        } else {
            write_log(&moved).ok()
        };

        let summary = if failed_count == 0 {
            format!("Apply: {} elementos movidos correctamente.", moved.len())
        } else {
            format!("Apply: {} movidos, {} fallaron.", moved.len(), failed_count)
        };

        self.last_run = Some(LastRun::new(summary, log_path));
        self.return_to_sidebar();
    }

    fn on_key_confirm_undo(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char('y') => self.run_undo(),
            KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => self.return_to_sidebar(),
            _ => {}
        }
    }

    fn run_undo(&mut self) {
        let MainContent::ConfirmUndo { log_path, moves } = &self.main_content else {
            return;
        };

        let result = undo_moves(moves);
        let restored = result.restored.len();
        let total = moves.len();

        if restored == total {
            let _ = mark_as_undone(log_path);
        }

        let summary = if result.skipped.is_empty() {
            format!("Undo: {restored} archivos restaurados correctamente.")
        } else {
            format!(
                "Undo: {restored} restaurados, {} omitidos.",
                result.skipped.len()
            )
        };

        self.last_run = Some(LastRun::new(summary, Some(log_path.clone())));
        self.return_to_sidebar();
    }

    fn on_key_duplicates(&mut self, key: KeyCode) {
        match key {
            KeyCode::Up | KeyCode::Char('k') => self.move_duplicate_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => self.move_duplicate_selection(1),
            KeyCode::Char('d') => self.resolve_current_duplicate(DuplicateAction::Delete),
            KeyCode::Char('r') => self.resolve_current_duplicate(DuplicateAction::Rename),
            KeyCode::Esc | KeyCode::Char('q') => self.return_to_sidebar(),
            _ => {}
        }
    }

    fn move_duplicate_selection(&mut self, delta: i32) {
        let MainContent::Duplicates { items, list_state } = &mut self.main_content else {
            return;
        };
        move_list_selection(list_state, items.len(), delta);
    }

    fn resolve_current_duplicate(&mut self, action: DuplicateAction) {
        let MainContent::Duplicates { items, list_state } = &mut self.main_content else {
            return;
        };
        let Some(index) = list_state.selected() else {
            return;
        };
        let Some(item) = items.get_mut(index) else {
            return;
        };
        if item.resolution.is_some() {
            return;
        }

        item.resolution = Some(match action {
            DuplicateAction::Delete => match std::fs::remove_file(&item.duplicate) {
                Ok(()) => DuplicateResolution::Deleted,
                Err(err) => DuplicateResolution::Failed(err.to_string()),
            },
            DuplicateAction::Rename => match rename_with_suffix(&item.duplicate) {
                Ok(new_path) => DuplicateResolution::Renamed(new_path),
                Err(err) => DuplicateResolution::Failed(err.to_string()),
            },
        });

        move_list_selection(list_state, items.len(), 1);
    }

    fn return_to_sidebar(&mut self) {
        self.main_content = MainContent::Welcome;
        self.focus = Focus::Sidebar;
    }

    pub fn count_by_status(actions: &[FileAction], status: ActionStatus) -> usize {
        actions.iter().filter(|a| a.status == status).count()
    }
}

enum DuplicateAction {
    Delete,
    Rename,
}

fn move_list_selection(list_state: &mut ListState, len: usize, delta: i32) {
    if len == 0 {
        return;
    }
    let current = list_state.selected().unwrap_or(0) as i32;
    let next = (current + delta).clamp(0, len as i32 - 1);
    list_state.select(Some(next as usize));
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Categoria;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "atlas-order-ui-state-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ready_action(source: PathBuf, destination: PathBuf) -> FileAction {
        FileAction::new(
            source,
            Some(destination),
            Categoria::Images,
            ActionStatus::Ready,
            None,
        )
    }

    fn plan_app(actions: Vec<FileAction>) -> App {
        let mut app = App::new();
        let mut list_state = ListState::default();
        list_state.select(Some(0));
        app.main_content = MainContent::Plan {
            actions,
            list_state,
            confirm_apply: true,
            ignored: HashSet::new(),
        };
        app
    }

    #[test]
    fn ignorar_un_elemento_lo_excluye_de_apply() {
        let src = temp_dir("ignore-apply");
        let a = src.join("a.png");
        let b = src.join("b.png");
        fs::write(&a, "").unwrap();
        fs::write(&b, "").unwrap();
        let dest_dir = src.join("Images");

        let actions = vec![
            ready_action(a.clone(), dest_dir.join("a.png")),
            ready_action(b.clone(), dest_dir.join("b.png")),
        ];
        let mut app = plan_app(actions);

        // Selecciona e ignora el primer elemento (a.png).
        app.toggle_ignore_plan_item(0);
        app.apply_ready_files();

        assert!(a.exists(), "el archivo ignorado no debería haberse movido");
        assert!(!b.exists(), "el archivo no ignorado sí debería moverse");
        assert!(dest_dir.join("b.png").exists());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn ignorar_dos_veces_restaura_el_elemento() {
        let src = temp_dir("ignore-toggle");
        let a = src.join("a.png");
        fs::write(&a, "").unwrap();
        let dest_dir = src.join("Images");

        let actions = vec![ready_action(a.clone(), dest_dir.join("a.png"))];
        let mut app = plan_app(actions);

        app.toggle_ignore_plan_item(0);
        app.toggle_ignore_plan_item(0);
        app.apply_ready_files();

        assert!(!a.exists(), "tras des-ignorar, el archivo sí debe moverse");
        assert!(dest_dir.join("a.png").exists());

        fs::remove_dir_all(&src).unwrap();
    }

    #[test]
    fn fallo_al_mover_ready_no_se_pierde_cuando_hay_proyectos_pendientes() {
        let src = temp_dir("failed-count-with-projects");
        // El origen no existe: `move_path` fallará al intentar
        // moverlo, así que `apply_ready_actions` debe reportarlo en
        // `failed`.
        let missing = src.join("no-existe.png");
        let dest_dir = src.join("Images");

        let project_src = src.join("mi-proyecto");
        fs::create_dir_all(&project_src).unwrap();
        let project_dest = src.join("Projects").join("Other").join("mi-proyecto");
        let project = FileAction::new(
            project_src,
            Some(project_dest),
            Categoria::Projects,
            ActionStatus::SkippedProject,
            None,
        );

        let actions = vec![
            ready_action(missing, dest_dir.join("no-existe.png")),
            project,
        ];
        let mut app = plan_app(actions);

        app.apply_ready_files();

        let MainContent::ConfirmProjects { failed_so_far, .. } = &app.main_content else {
            panic!("se esperaba pasar a ConfirmProjects (hay un proyecto pendiente)");
        };
        assert_eq!(*failed_so_far, 1);

        fs::remove_dir_all(&src).unwrap();
    }
}
