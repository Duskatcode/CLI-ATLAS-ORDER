use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::types::{ActionStatus, FileAction};

use super::state::{App, Focus, MainContent, SIDEBAR_ACTIONS, SPINNER_FRAMES};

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

    if let MainContent::Plan {
        actions,
        confirm_apply: true,
        ..
    } = &app.main_content
    {
        draw_confirm_popup(frame, actions);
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
        .map(|label| ListItem::new(format!(" {label}")))
        .collect();

    let list = List::new(items)
        .block(focused_block("Acciones", app.focus == Focus::Sidebar))
        .highlight_symbol("❯ ")
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );

    let mut list_state = ratatui::widgets::ListState::default();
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

/// Panel principal: presentación al iniciar, spinner mientras se
/// calcula el plan en segundo plano, o la lista con colores por
/// estado una vez listo.
fn draw_main_content(frame: &mut Frame, app: &mut App, area: Rect) {
    match &mut app.main_content {
        MainContent::Welcome => draw_welcome(frame, area),
        MainContent::Loading { .. } => draw_loading(frame, area, app.spinner_frame),
        MainContent::Plan {
            actions,
            list_state,
            ..
        } => draw_plan(frame, area, actions, list_state),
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

/// Spinner animado (mismo estilo braille que lazygit) mientras el
/// plan se calcula en un hilo aparte. El hilo es real: en una carpeta
/// grande, esto gira de verdad en vez de congelar la pantalla.
fn draw_loading(frame: &mut Frame, area: Rect, spinner_frame: usize) {
    let glyph = SPINNER_FRAMES[spinner_frame % SPINNER_FRAMES.len()];
    let line = Line::from(Span::styled(
        format!("{glyph} Calculando el plan..."),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    ));

    let paragraph = Paragraph::new(line).block(focused_block("Plan", true));
    frame.render_widget(paragraph, area);
}

fn draw_plan(
    frame: &mut Frame,
    area: Rect,
    actions: &[FileAction],
    list_state: &mut ratatui::widgets::ListState,
) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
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
        return;
    }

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
        .highlight_symbol("❯ ")
        .highlight_style(Style::default().add_modifier(Modifier::BOLD));

    frame.render_stateful_widget(list, rows[1], list_state);
}

/// Popup centrado, estilo lazygit, para confirmar `apply`. Se dibuja
/// por encima de todo lo demás en `draw`, con `Clear` debajo para que
/// no se mezcle con el contenido que tapa.
fn draw_confirm_popup(frame: &mut Frame, actions: &[FileAction]) {
    let has_ready = actions
        .iter()
        .any(|action| action.status == ActionStatus::Ready);
    let ready_count = App::count_by_status(actions, ActionStatus::Ready);

    let area = centered_rect(50, 7, frame.area());
    frame.render_widget(Clear, area);

    let lines = if has_ready {
        vec![
            Line::from(format!("¿Mover {ready_count} archivos Ready?")),
            Line::from(String::new()),
            Line::from(vec![
                Span::styled(
                    " y ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  Sí     "),
                Span::styled(
                    " n / Esc ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Red)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  Cancelar"),
            ]),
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

    let popup = Paragraph::new(lines)
        .alignment(ratatui::layout::Alignment::Center)
        .block(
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

/// Calcula un `Rect` centrado dentro de `area`, del tamaño relativo
/// pedido en porcentaje. Patrón estándar de popups en ratatui.
fn centered_rect(percent_x: u16, height: u16, area: Rect) -> Rect {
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
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);

    horizontal[1]
}

/// Barra inferior derecha: si la última operación se ejecutó y dónde
/// quedó su log/backup. Justo después de terminar, se resalta
/// ("flash") un instante antes de asentarse en su color normal —
/// la misma sensación de "esto acaba de pasar" que da lazygit al
/// terminar un comando.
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
