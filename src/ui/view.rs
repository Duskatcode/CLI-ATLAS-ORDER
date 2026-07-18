use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::types::ActionStatus;

use super::state::{App, Focus, MainContent, SIDEBAR_ACTIONS};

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

/// Panel izquierdo: las acciones disponibles (Plan / Apply / Salir),
/// siempre visible, igual que el panel de comandos de lazygit.
fn draw_sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let items: Vec<ListItem> = SIDEBAR_ACTIONS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let style = if i == app.sidebar_index {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            ListItem::new(format!(" {label} ")).style(style)
        })
        .collect();

    let list = List::new(items).block(focused_block("Acciones", app.focus == Focus::Sidebar));
    frame.render_widget(list, area);
}

fn draw_right_column(frame: &mut Frame, app: &mut App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(4)])
        .split(area);

    draw_main_content(frame, app, rows[0]);
    draw_status_bar(frame, app, rows[1]);
}

/// Panel principal: presentación al iniciar, y la lista del plan (con
/// colores por estado) al elegir "Plan" o "Apply" en el sidebar.
fn draw_main_content(frame: &mut Frame, app: &mut App, area: Rect) {
    match &mut app.main_content {
        MainContent::Welcome => draw_welcome(frame, area),
        MainContent::Plan {
            actions,
            list_state,
            confirm_apply,
        } => draw_plan(frame, area, actions, list_state, *confirm_apply),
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
        Line::from("  Plan   -> revisar el plan de organización, sin modificar nada"),
        Line::from("  Apply  -> mover los archivos Ready, con confirmación"),
        Line::from("  Salir  -> cerrar Atlas-Order"),
    ];

    let paragraph = Paragraph::new(lines)
        .block(focused_block("Bienvenida", false))
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}

fn draw_plan(
    frame: &mut Frame,
    area: Rect,
    actions: &[crate::types::FileAction],
    list_state: &mut ratatui::widgets::ListState,
    confirm_apply: bool,
) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(if confirm_apply { 1 } else { 0 }),
        ])
        .split(area);

    let summary = Paragraph::new(Line::from(Span::styled(
        format!(
            "Ready: {}  Conflict: {}  Projects: {}  Sensitive: {}  Protected: {}  Backup: {}  Review: {}  Unknown: {}",
            App::count_by_status(actions, ActionStatus::Ready),
            App::count_by_status(actions, ActionStatus::Conflict),
            App::count_by_status(actions, ActionStatus::SkippedProject),
            App::count_by_status(actions, ActionStatus::SkippedSensitive),
            App::count_by_status(actions, ActionStatus::SkippedProtected),
            App::count_by_status(actions, ActionStatus::SkippedBackup),
            App::count_by_status(actions, ActionStatus::Review),
            App::count_by_status(actions, ActionStatus::SkippedUnknown),
        ),
        Style::default().fg(Color::DarkGray),
    )));
    frame.render_widget(summary, rows[0]);

    if actions.is_empty() {
        let empty = Paragraph::new("No se encontró nada en las carpetas fuente configuradas.")
            .block(focused_block("Plan", true))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, rows[1]);
    } else {
        let items: Vec<ListItem> = actions
            .iter()
            .map(|action| {
                let color = status_color(action.status);
                let label = status_label(action.status);
                let destination = action
                    .destination
                    .as_ref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| "(sin destino)".to_string());

                let line = Line::from(vec![
                    Span::styled(format!("[{label:<9}] "), Style::default().fg(color)),
                    Span::raw(action.source.display().to_string()),
                    Span::styled(" -> ", Style::default().fg(Color::DarkGray)),
                    Span::styled(destination, Style::default().fg(Color::DarkGray)),
                ]);
                ListItem::new(line)
            })
            .collect();

        let title = format!("Plan ({} elementos)", actions.len());
        let list = List::new(items)
            .block(focused_block(&title, true))
            .highlight_style(
                Style::default()
                    .add_modifier(Modifier::BOLD)
                    .add_modifier(Modifier::REVERSED),
            );

        frame.render_stateful_widget(list, rows[1], list_state);
    }

    if confirm_apply {
        let has_ready = actions
            .iter()
            .any(|action| action.status == ActionStatus::Ready);
        let hint = if has_ready {
            "y: mover archivos Ready · n / Esc: cancelar y volver"
        } else {
            "No hay archivos Ready para mover · Esc: volver"
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                hint,
                Style::default().fg(Color::Yellow),
            ))),
            rows[2],
        );
    }
}

/// Barra inferior derecha: si la última operación se ejecutó y dónde
/// quedó su log/backup, para poder revisarlo o deshacerlo con
/// `atlas-order undo` desde la CLI.
fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let lines = match &app.last_run {
        Some(last_run) => {
            let mut lines = vec![Line::from(Span::styled(
                last_run.summary.clone(),
                Style::default().fg(Color::Green),
            ))];
            let log_line = match &last_run.log_path {
                Some(path) => format!("Último backup: {}", path.display()),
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
