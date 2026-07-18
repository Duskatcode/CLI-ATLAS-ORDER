mod state;
mod view;

use std::io::{self, Stdout};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use state::App;

type Term = Terminal<CrosstermBackend<Stdout>>;

/// Cada cuánto se refresca la pantalla como mínimo, aunque no llegue
/// ninguna tecla. Es lo que permite animar el spinner y el flash de
/// la barra de Estado sin bloquear en espera de input, igual que
/// lazygit refresca su UI mientras corre un comando en segundo plano.
const TICK_RATE: Duration = Duration::from_millis(80);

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
    let mut last_tick = Instant::now();

    while !app.should_quit {
        terminal.draw(|frame| view::draw(frame, &mut app))?;

        // No bloquea: espera como mucho lo que falte para el próximo
        // tick. Si llega una tecla antes, se procesa de inmediato; si
        // no llega nada, igual se redibuja para animar spinner/flash.
        let timeout = TICK_RATE.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                // En algunas terminales cada tecla genera evento de
                // "press" y "release"; solo actuamos en el press para
                // no procesar la misma tecla dos veces.
                if key.kind == KeyEventKind::Press {
                    app.on_key(key.code);
                }
            }
        }

        if last_tick.elapsed() >= TICK_RATE {
            app.on_tick();
            last_tick = Instant::now();
        }
    }

    Ok(())
}
