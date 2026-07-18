use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

use crate::types::ActionStatus;

use super::state::{App, Screen, MENU_ITEMS};

pub fn draw(frame: &mut Frame, app: &mut App) {
    match app.screen {
        Screen::MainMenu => draw_main_menu(frame, app),
        Screen::Review => draw_review(frame, app),
        Screen::Report => draw_report(frame, app),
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

fn footer(hints: &str) -> Paragraph<'static> {
    Paragraph::new(Line::from(Span::styled(
        hints.to_string(),
        Style::default().fg(Color::DarkGray),
    )))
}

fn draw_main_menu(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(area);

    let items: Vec<ListItem> = MENU_ITEMS
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let style = if i == app.menu_index {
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

    let list = List::new(items).block(title_block("Atlas-Order — organizador de archivos"));
    frame.render_widget(list, chunks[0]);
    frame.render_widget(
        footer("↑/↓ ó j/k: moverse · Enter: seleccionar · q: salir"),
        chunks[1],
    );
}

fn draw_review(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let has_footer_prompt = app.confirm_apply;

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(3),
            Constraint::Length(if has_footer_prompt { 2 } else { 1 }),
        ])
        .split(area);

    draw_action_list(frame, app, chunks[0]);
    draw_summary_bar(frame, app, chunks[1]);

    let hints = if app.confirm_apply {
        "y: mover archivos Ready · n / Esc: cancelar y volver"
    } else {
        "↑/↓ ó j/k: moverse · Esc / q: volver al menú"
    };
    frame.render_widget(footer(hints), chunks[2]);
}

fn draw_action_list(frame: &mut Frame, app: &mut App, area: Rect) {
    if app.actions.is_empty() {
        let empty = Paragraph::new("No se encontró nada en las carpetas fuente configuradas.")
            .block(title_block("Plan"))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, area);
        return;
    }

    let items: Vec<ListItem> = app
        .actions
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

    let title = format!("Plan ({} elementos)", app.actions.len());
    let list = List::new(items).block(title_block(&title)).highlight_style(
        Style::default()
            .add_modifier(Modifier::BOLD)
            .add_modifier(Modifier::REVERSED),
    );

    frame.render_stateful_widget(list, area, &mut app.list_state);
}

fn draw_summary_bar(frame: &mut Frame, app: &App, area: Rect) {
    let total = app.actions.len().max(1);
    let ready = app.count_by_status(ActionStatus::Ready);
    let ratio = ready as f64 / total as f64;

    let label = format!(
        "Ready: {}  Conflict: {}  Projects: {}  Sensitive: {}  Protected: {}  Review: {}  Unknown: {}",
        ready,
        app.count_by_status(ActionStatus::Conflict),
        app.count_by_status(ActionStatus::SkippedProject),
        app.count_by_status(ActionStatus::SkippedSensitive),
        app.count_by_status(ActionStatus::SkippedProtected),
        app.count_by_status(ActionStatus::Review),
        app.count_by_status(ActionStatus::SkippedUnknown),
    );

    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(" Resumen "))
        .gauge_style(Style::default().fg(Color::Green).bg(Color::DarkGray))
        .ratio(ratio)
        .label(label);

    frame.render_widget(gauge, area);
}

fn draw_report(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let mut lines = vec![Line::from(String::new())];

    if let Some(report) = &app.report {
        lines.push(Line::from(Span::styled(
            format!("{} archivos movidos correctamente.", report.moved),
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )));

        if let Some(path) = &report.log_path {
            lines.push(Line::from(format!("Log: {}", path.display())));
        }

        if !report.failed.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("{} elementos fallaron:", report.failed.len()),
                Style::default().fg(Color::Red),
            )));
            for (path, error) in &report.failed {
                lines.push(Line::from(format!("  {} -> {error}", path.display())));
            }
        }
    } else {
        lines.push(Line::from("Sin resultados que mostrar."));
    }

    lines.push(Line::from(String::new()));
    lines.push(Line::from(Span::styled(
        "Presiona cualquier tecla para volver al menú.",
        Style::default().fg(Color::DarkGray),
    )));

    let paragraph = Paragraph::new(lines)
        .block(title_block("Reporte"))
        .wrap(Wrap { trim: true });

    frame.render_widget(paragraph, area);
}
