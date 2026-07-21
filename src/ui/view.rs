use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use crate::audit::AuditIssue;
use crate::types::{ActionStatus, FileAction};

use super::state::{
    ActionKind, App, ConfigSnapshot, DuplicateItem, DuplicateResolution, Focus, MainContent,
    QUIT_LABEL, SIDEBAR_ACTIONS, SPINNER_FRAMES,
};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let outer = title_block("atlas order");
    let inner_area = outer.inner(frame.area());
    frame.render_widget(outer, frame.area());

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(24), Constraint::Min(0)])
        .split(inner_area);

    draw_sidebar(frame, app, columns[0]);
    draw_right_column(frame, app, columns[1]);

    match &app.main_content {
        MainContent::Plan {
            actions,
            confirm_apply: true,
            ignored,
            ..
        } => draw_confirm_apply_popup(frame, actions, ignored),
        MainContent::ConfirmProjects {
            projects, current, ..
        } => draw_confirm_project_popup(frame, projects, *current),
        MainContent::ConfirmUndo { moves, .. } => draw_confirm_undo_popup(frame, moves.len()),
        _ => {}
    }
}

fn status_color(status: ActionStatus) -> Color {
    match status {
        ActionStatus::Ready => Color::Green,
        ActionStatus::Conflict => Color::Red,
        ActionStatus::SkippedProject => Color::Magenta,
        ActionStatus::SkippedSensitive => Color::LightRed,
        ActionStatus::SkippedProtected => Color::Blue,
        ActionStatus::SkippedBackup => Color::Cyan,
        ActionStatus::SkippedUnknown => Color::DarkGray,
        ActionStatus::Review => Color::Yellow,
    }
}

fn status_label(status: ActionStatus) -> &'static str {
    match status {
        ActionStatus::Ready => "Ready",
        ActionStatus::Conflict => "Conflict",
        ActionStatus::SkippedProject => "Project",
        ActionStatus::SkippedSensitive => "Sensitive",
        ActionStatus::SkippedProtected => "Protected",
        ActionStatus::SkippedBackup => "Backup",
        ActionStatus::SkippedUnknown => "Unknown",
        ActionStatus::Review => "Review",
    }
}

fn loading_label(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Scan => "Escaneando las carpetas fuente...",
        ActionKind::Plan => "Calculando el plan...",
        ActionKind::Apply => "Calculando el plan...",
        ActionKind::Undo => "Buscando el último backup...",
        ActionKind::Duplicates => "Calculando hashes SHA-256...",
        ActionKind::Config => "Preparando la configuración...",
        ActionKind::Audit => "Auditando la organización de Projects...",
    }
}

fn title_block(title: &str) -> Block<'_> {
    Block::default()
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
}

fn focused_block(title: &str, focused: bool) -> Block<'_> {
    let border_color = if focused {
        Color::Cyan
    } else {
        Color::DarkGray
    };
    Block::default()
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(Color::White),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
}

/// Panel izquierdo: todas las acciones de Atlas-Order alcanzables
/// desde la TUI, siempre visible, igual que el panel de comandos de
/// lazygit. No hay ninguna acción que viva fuera de esta lista.
fn draw_sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let mut items: Vec<ListItem> = SIDEBAR_ACTIONS
        .iter()
        .map(|(label, _)| ListItem::new(format!(" {label}")))
        .collect();
    items.push(ListItem::new(format!(" {QUIT_LABEL}")));

    let list = List::new(items)
        .block(focused_block("Acciones", app.focus == Focus::Sidebar))
        .highlight_symbol("❯ ")
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

    let mut list_state = ListState::default();
    list_state.select(Some(app.sidebar_index));
    frame.render_stateful_widget(list, area, &mut list_state);
}

fn draw_right_column(frame: &mut Frame, app: &mut App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4)])
        .split(area);

    draw_main_content(frame, app, rows[0]);
    draw_status_bar(frame, app, rows[1]);
}

fn draw_main_content(frame: &mut Frame, app: &mut App, area: Rect) {
    match &mut app.main_content {
        MainContent::Welcome => draw_welcome(frame, area),
        MainContent::Loading(kind) => draw_loading(frame, area, *kind, app.spinner_frame),
        MainContent::Scan {
            entries,
            list_state,
        } => draw_scan(frame, area, entries, list_state),
        MainContent::Plan {
            actions,
            list_state,
            ignored,
            ..
        } => draw_plan(frame, area, actions, list_state, ignored),
        MainContent::ConfirmProjects {
            projects, current, ..
        } => draw_projects_progress(frame, area, projects, *current),
        MainContent::UndoEmpty(message) => draw_message(frame, area, "Undo", message),
        MainContent::ConfirmUndo { log_path, moves } => {
            draw_undo_preview(frame, area, log_path, moves.len())
        }
        MainContent::Duplicates { items, list_state } => {
            draw_duplicates(frame, area, items, list_state)
        }
        MainContent::Config(snapshot) => draw_config(frame, area, snapshot),
        MainContent::Audit(issues) => draw_audit(frame, area, issues),
    }
}

fn draw_welcome(frame: &mut Frame, area: Rect) {
    let lines = vec![
        Line::from(Span::styled(
            "Atlas-Order",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(String::new()),
        Line::from("Organiza y ordena el contenido de tu computadora: analiza"),
        Line::from("~/Downloads, ~/Desktop y ~/Documents, clasifica lo que"),
        Line::from("encuentra y propone dónde debería ir cada cosa. Nunca mueve"),
        Line::from("nada sin que lo confirmes."),
        Line::from(String::new()),
        Line::from(Span::styled(
            "Selecciona una acción en el panel izquierdo:",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from("  Scan       -> listar lo que hay, sin clasificar"),
        Line::from("  Plan       -> revisar el plan de organización, sin modificar nada"),
        Line::from("  Apply      -> mover los archivos Ready y proyectos confirmados"),
        Line::from("  Undo       -> revertir la última aplicación"),
        Line::from("  Duplicates -> detectar y resolver duplicados por contenido"),
        Line::from("  Config     -> ver/crear la configuración"),
        Line::from("  Audit      -> revisar si Projects está bien organizada por tecnología"),
        Line::from("  Salir      -> cerrar Atlas-Order"),
    ];

    let paragraph = Paragraph::new(lines)
        .block(focused_block("Bienvenida", false))
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}

/// Spinner animado (mismo estilo braille que lazygit) mientras una
/// acción corre en un hilo aparte. El hilo es real: en una carpeta
/// grande, esto gira de verdad en vez de congelar la pantalla.
fn draw_loading(frame: &mut Frame, area: Rect, kind: ActionKind, spinner_frame: usize) {
    let glyph = SPINNER_FRAMES[spinner_frame % SPINNER_FRAMES.len()];
    let line = Line::from(Span::styled(
        format!("{glyph} {}", loading_label(kind)),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ));

    let paragraph = Paragraph::new(line).block(focused_block("Cargando", true));
    frame.render_widget(paragraph, area);
}

fn draw_message(frame: &mut Frame, area: Rect, title: &str, message: &str) {
    let lines = vec![
        Line::from(String::new()),
        Line::from(message.to_string()),
        Line::from(String::new()),
        Line::from(Span::styled(
            "Presiona cualquier tecla para volver.",
            Style::default().fg(Color::DarkGray),
        )),
    ];
    let paragraph = Paragraph::new(lines)
        .block(focused_block(title, true))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn draw_scan(
    frame: &mut Frame,
    area: Rect,
    entries: &[crate::scanner::ScanEntry],
    list_state: &mut ListState,
) {
    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("No se encontró nada en las carpetas fuente configuradas.")
                .block(focused_block("Scan", true))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let items: Vec<ListItem> = entries
        .iter()
        .map(|entry| {
            let kind = if entry.is_symlink {
                ("symlink", Color::DarkGray)
            } else if entry.is_dir {
                ("carpeta", Color::Cyan)
            } else {
                ("archivo", Color::White)
            };
            let line = Line::from(vec![
                Span::styled(format!("[{:<7}] ", kind.0), Style::default().fg(kind.1)),
                Span::raw(entry.path.display().to_string()),
            ]);
            ListItem::new(line)
        })
        .collect();

    let title = format!("Scan ({} elementos)", entries.len());
    let list = List::new(items)
        .block(focused_block(&title, true))
        .highlight_symbol("❯ ")
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_stateful_widget(list, area, list_state);
}

fn draw_plan(
    frame: &mut Frame,
    area: Rect,
    actions: &[FileAction],
    list_state: &mut ListState,
    ignored: &std::collections::HashSet<usize>,
) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    let summary = Paragraph::new(Line::from(Span::styled(
        format!(
            "Ready: {}  Conflict: {}  Projects: {}  Sensitive: {}  Protected: {}  Backup: {}  Review: {}  Unknown: {}  Ignorados: {}",
            App::count_by_status(actions, ActionStatus::Ready),
            App::count_by_status(actions, ActionStatus::Conflict),
            App::count_by_status(actions, ActionStatus::SkippedProject),
            App::count_by_status(actions, ActionStatus::SkippedSensitive),
            App::count_by_status(actions, ActionStatus::SkippedProtected),
            App::count_by_status(actions, ActionStatus::SkippedBackup),
            App::count_by_status(actions, ActionStatus::Review),
            App::count_by_status(actions, ActionStatus::SkippedUnknown),
            ignored.len(),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(summary, rows[0]);

    if actions.is_empty() {
        let empty = Paragraph::new("No se encontró nada en las carpetas fuente configuradas.")
            .block(focused_block("Plan", true))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, rows[1]);
        return;
    }

    let items: Vec<ListItem> = actions
        .iter()
        .enumerate()
        .map(|(i, action)| {
            let is_ignored = ignored.contains(&i);
            let color = if is_ignored {
                Color::DarkGray
            } else {
                status_color(action.status)
            };
            let label = if is_ignored {
                "Ignored"
            } else {
                status_label(action.status)
            };
            let destination = action
                .destination
                .as_ref()
                .map(|d| d.display().to_string())
                .unwrap_or_else(|| "(sin destino)".to_string());

            let source_style = if is_ignored {
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::CROSSED_OUT)
            } else {
                Style::default()
            };

            let line = Line::from(vec![
                Span::styled(format!("[{label:<9}] "), Style::default().fg(color)),
                Span::styled(action.source.display().to_string(), source_style),
                Span::styled(" -> ", Style::default().fg(Color::DarkGray)),
                Span::styled(destination, Style::default().fg(Color::DarkGray)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let title = format!("Plan ({} elementos) — i: ignorar/restaurar", actions.len());
    let list = List::new(items)
        .block(focused_block(&title, true))
        .highlight_symbol("❯ ")
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_stateful_widget(list, rows[1], list_state);
}

fn draw_projects_progress(frame: &mut Frame, area: Rect, projects: &[FileAction], current: usize) {
    let lines: Vec<Line> = projects
        .iter()
        .enumerate()
        .map(|(i, project)| {
            let style = match i.cmp(&current) {
                std::cmp::Ordering::Less => Style::default().fg(Color::DarkGray),
                std::cmp::Ordering::Equal => Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
                std::cmp::Ordering::Greater => Style::default().fg(Color::White),
            };
            Line::from(Span::styled(project.source.display().to_string(), style))
        })
        .collect();

    let title = format!(
        "Proyectos ({}/{})",
        current.min(projects.len()),
        projects.len()
    );
    let paragraph = Paragraph::new(lines)
        .block(focused_block(&title, true))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn draw_undo_preview(frame: &mut Frame, area: Rect, log_path: &std::path::Path, count: usize) {
    let lines = vec![
        Line::from(format!("Log: {}", log_path.display())),
        Line::from(String::new()),
        Line::from(format!(
            "{count} archivos serán restaurados a su ubicación original."
        )),
    ];
    let paragraph = Paragraph::new(lines)
        .block(focused_block("Undo", true))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn duplicate_resolution_label(resolution: &Option<DuplicateResolution>) -> (String, Color) {
    match resolution {
        None => ("pendiente".to_string(), Color::Yellow),
        Some(DuplicateResolution::Deleted) => ("eliminado".to_string(), Color::Red),
        Some(DuplicateResolution::Renamed(path)) => {
            (format!("renombrado a {}", path.display()), Color::Blue)
        }
        Some(DuplicateResolution::Failed(err)) => (format!("error: {err}"), Color::Red),
    }
}

fn draw_duplicates(
    frame: &mut Frame,
    area: Rect,
    items: &[DuplicateItem],
    list_state: &mut ListState,
) {
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new("No se encontraron archivos duplicados.")
                .block(focused_block("Duplicates", true))
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(area);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "d: eliminar duplicado seleccionado · r: renombrarlo · flechas: moverse",
            Style::default().fg(Color::DarkGray),
        ))),
        rows[0],
    );

    let list_items: Vec<ListItem> = items
        .iter()
        .map(|item| {
            let (label, color) = duplicate_resolution_label(&item.resolution);
            let line = Line::from(vec![
                Span::styled(format!("[{label:<28}] "), Style::default().fg(color)),
                Span::raw(item.duplicate.display().to_string()),
                Span::styled(" (idéntico a ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    item.original.display().to_string(),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(")", Style::default().fg(Color::DarkGray)),
            ]);
            ListItem::new(line)
        })
        .collect();

    let title = format!("Duplicates ({} elementos)", items.len());
    let list = List::new(list_items)
        .block(focused_block(&title, true))
        .highlight_symbol("❯ ")
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_stateful_widget(list, rows[1], list_state);
}

fn draw_config(frame: &mut Frame, area: Rect, snapshot: &ConfigSnapshot) {
    let mut lines = vec![
        Line::from(if snapshot.created {
            format!(
                "No existía configuración: se creó una por defecto en {}",
                snapshot.path.display()
            )
        } else {
            format!("Archivo de configuración: {}", snapshot.path.display())
        }),
        Line::from(String::new()),
        Line::from(Span::styled(
            "Fuentes configuradas:",
            Style::default().add_modifier(Modifier::BOLD),
        )),
    ];
    for source in &snapshot.sources {
        lines.push(Line::from(format!("  {}", source.display())));
    }

    lines.push(Line::from(String::new()));
    if snapshot.exclusions.is_empty() {
        lines.push(Line::from("Sin exclusiones configuradas."));
    } else {
        lines.push(Line::from(Span::styled(
            "Exclusiones configuradas:",
            Style::default().add_modifier(Modifier::BOLD),
        )));
        for pattern in &snapshot.exclusions {
            lines.push(Line::from(format!("  {pattern}")));
        }
    }

    let paragraph = Paragraph::new(lines)
        .block(focused_block("Config", true))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn draw_audit(frame: &mut Frame, area: Rect, issues: &[AuditIssue]) {
    if issues.is_empty() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "Projects está bien organizada: no se encontraron problemas.",
                Style::default().fg(Color::Green),
            )))
            .block(focused_block("Audit", true))
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let mut lines = Vec::with_capacity(issues.len() * 2);
    for issue in issues {
        lines.push(Line::from(Span::styled(
            issue.path.display().to_string(),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::from(format!("  {}", issue.message)));
    }

    let title = format!("Audit ({} problemas)", issues.len());
    let paragraph = Paragraph::new(lines)
        .block(focused_block(&title, true))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

/// Popup centrado, estilo lazygit. Se dibuja por encima de todo lo
/// demás en `draw`, con `Clear` debajo para que no se mezcle con el
/// contenido que tapa.
fn popup_area(area: Rect, height: u16) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(height),
            Constraint::Min(0),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(50),
            Constraint::Percentage(25),
        ])
        .split(vertical[1]);

    horizontal[1]
}

fn render_popup(frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>) {
    frame.render_widget(Clear, area);
    let popup = Paragraph::new(lines).alignment(Alignment::Center).block(
        Block::default()
            .title(Span::styled(
                " Confirmar ",
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow)),
    );
    frame.render_widget(popup, area);
}

fn yes_no_line(yes_label: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            " y ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  {yes_label}     ")),
        Span::styled(
            " n / Esc ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Red)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  Cancelar"),
    ])
}

fn draw_confirm_apply_popup(
    frame: &mut Frame,
    actions: &[FileAction],
    ignored: &std::collections::HashSet<usize>,
) {
    let ready_count = actions
        .iter()
        .enumerate()
        .filter(|(i, action)| action.status == ActionStatus::Ready && !ignored.contains(i))
        .count();
    let has_ready = ready_count > 0;
    let area = popup_area(frame.area(), 7);

    let lines = if has_ready {
        vec![
            Line::from(format!("¿Mover {ready_count} archivos Ready?")),
            Line::from(String::new()),
            yes_no_line("Sí"),
        ]
    } else {
        vec![
            Line::from("No hay archivos Ready para mover."),
            Line::from(String::new()),
            Line::from(Span::styled(
                " Esc ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            )),
        ]
    };
    render_popup(frame, area, lines);
}

fn draw_confirm_project_popup(frame: &mut Frame, projects: &[FileAction], current: usize) {
    let Some(project) = projects.get(current) else {
        return;
    };
    let Some(destination) = &project.destination else {
        return;
    };
    let area = popup_area(frame.area(), 8);

    let lines = vec![
        Line::from(format!("Proyecto {}/{}", current + 1, projects.len())),
        Line::from(project.source.display().to_string()),
        Line::from(format!("-> {}", destination.display())),
        Line::from(String::new()),
        yes_no_line("Mover"),
    ];
    render_popup(frame, area, lines);
}

fn draw_confirm_undo_popup(frame: &mut Frame, count: usize) {
    let area = popup_area(frame.area(), 7);
    let lines = vec![
        Line::from(format!(
            "¿Restaurar {count} archivos a su ubicación original?"
        )),
        Line::from(String::new()),
        yes_no_line("Sí"),
    ];
    render_popup(frame, area, lines);
}

/// Barra inferior derecha: si la última operación se ejecutó y dónde
/// quedó su log/backup. Justo después de terminar, se resalta
/// ("flash") un instante antes de asentarse en su color normal.
fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let lines = match &app.last_run {
        Some(last_run) => {
            let summary_style = if last_run.is_flashing() {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Green)
            };

            let mut lines = vec![Line::from(Span::styled(
                last_run.summary.clone(),
                summary_style,
            ))];
            let log_line = match &last_run.log_path {
                Some(path) => format!("Log: {}", path.display()),
                None => "Sin backup (no se movió ningún archivo).".to_string(),
            };
            lines.push(Line::from(Span::styled(
                log_line,
                Style::default().fg(Color::DarkGray),
            )));
            lines
        }
        None => vec![Line::from(Span::styled(
            "Todavía no se ejecutó ningún plan en esta sesión.",
            Style::default().fg(Color::DarkGray),
        ))],
    };

    let paragraph = Paragraph::new(lines)
        .block(title_block("Estado"))
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}
