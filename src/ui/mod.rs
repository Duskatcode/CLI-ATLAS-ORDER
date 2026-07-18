mod state;
mod view;

use std::io::{self, Stdout};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use state::App;

type Term = Terminal<CrosstermBackend<Stdout>>;

/// Punto de entrada de la TUI: se lanza cuando `atlas-order` se
/// ejecuta sin subcomando. Deja la terminal en el estado en el que la
/// encontró tanto si sale normalmente como si algo falla a mitad de
/// camino.
pub fn run() -> io::Result<()> {
    let mut terminal = setup_terminal()?;
    let result = run_app(&mut terminal);
    restore_terminal(&mut terminal)?;
    result
}

fn setup_terminal() -> io::Result<Term> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal(terminal: &mut Term) -> io::Result<()> {
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()
}

fn run_app(terminal: &mut Term) -> io::Result<()> {
    let mut app = App::new();

    while !app.should_quit {
        terminal.draw(|frame| view::draw(frame, &mut app))?;

        if let Event::Key(key) = event::read()? {
            // En algunas terminales cada tecla genera evento de
            // "press" y "release"; solo actuamos en el press para no
            // procesar la misma tecla dos veces.
            if key.kind == KeyEventKind::Press {
                app.on_key(key.code);
            }
        }
    }

    Ok(())
}
