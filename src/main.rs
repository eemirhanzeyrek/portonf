mod app;
mod config;
mod context;
mod docker;
mod model;
mod platform;
mod ui;

use std::collections::HashSet;
use std::io;
use std::time::Duration;

use anyhow::{anyhow, Result};
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{generate, Shell};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::app::{App, InputMode};
use crate::config::AppConfig;
use crate::model::KillSignal;
use crate::platform::{current_scanner, PortScanner};

/// Interactive terminal UI for inspecting and managing active network ports and developer processes.
#[derive(Parser, Debug)]
#[command(name = "portonf", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Show system/OS background ports on startup (hidden by default)
    #[arg(short = 'a', long = "all")]
    all: bool,

    /// Include UDP sockets in addition to TCP listening ports
    #[arg(short = 'u', long = "udp")]
    udp: bool,

    /// Print active ports once in plain text and exit (non-interactive)
    #[arg(short = 'l', long = "list")]
    list: bool,

    /// Auto-refresh interval in milliseconds (overrides config.toml)
    #[arg(short = 'i', long = "interval")]
    interval_ms: Option<u64>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// List active ports in plain text or JSON
    List {
        /// Include system/OS background ports
        #[arg(short = 'a', long = "all")]
        all: bool,

        /// Include UDP sockets
        #[arg(short = 'u', long = "udp")]
        udp: bool,

        /// Output as formatted JSON
        #[arg(long = "json")]
        json: bool,
    },

    /// Inspect what process is listening on a specific port
    Find {
        /// Port number to inspect
        port: u16,

        /// Include UDP sockets
        #[arg(short = 'u', long = "udp")]
        udp: bool,

        /// Output as formatted JSON
        #[arg(long = "json")]
        json: bool,
    },

    /// Terminate process(es) listening on one or more ports
    Kill {
        /// One or more port numbers to terminate
        #[arg(required = true)]
        ports: Vec<u16>,

        /// Force kill with SIGKILL instead of graceful SIGTERM
        #[arg(short = 'f', long = "force")]
        force: bool,

        /// Include UDP sockets when matching ports
        #[arg(short = 'u', long = "udp")]
        udp: bool,

        /// Allow terminating system/root processes without safety refusal
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Check whether a port is free (exit 0) or occupied (exit 1)
    Check {
        /// Port number to check
        port: u16,

        /// Include UDP sockets
        #[arg(short = 'u', long = "udp")]
        udp: bool,

        /// Suppress output (useful in scripts)
        #[arg(short = 'q', long = "quiet")]
        quiet: bool,
    },

    /// Generate shell completion scripts (bash, zsh, fish, powershell, elvish)
    Completions {
        /// Target shell
        shell: Shell,
    },

    /// Generate a default configuration file at ~/.config/portonf/config.toml
    InitConfig,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = AppConfig::load();
    let mut scanner = current_scanner();

    if let Some(cmd) = cli.command {
        return match cmd {
            Commands::List { all, udp, json } => run_list_mode(
                scanner.as_mut(),
                all || config.show_system,
                udp || config.include_udp,
                json,
                &config,
            ),
            Commands::Find { port, udp, json } => run_find_mode(scanner.as_mut(), port, udp, json),
            Commands::Kill {
                ports,
                force,
                udp,
                yes,
            } => run_kill_mode(scanner.as_mut(), &ports, force, udp, yes),
            Commands::Check { port, udp, quiet } => {
                run_check_mode(scanner.as_mut(), port, udp, quiet)
            }
            Commands::Completions { shell } => {
                let mut cmd = Cli::command();
                generate(shell, &mut cmd, "portonf", &mut io::stdout());
                Ok(())
            }
            Commands::InitConfig => {
                let path = AppConfig::write_default_file()?;
                println!("Created default config at {}", path.display());
                Ok(())
            }
        };
    }

    if cli.list {
        return run_list_mode(
            scanner.as_mut(),
            cli.all || config.show_system,
            cli.udp || config.include_udp,
            false,
            &config,
        );
    }

    run_tui(scanner.as_mut(), cli, &config)
}

fn run_list_mode(
    scanner: &mut dyn PortScanner,
    show_all: bool,
    include_udp: bool,
    json: bool,
    config: &AppConfig,
) -> Result<()> {
    let entries = scanner.scan_enriched(include_udp)?;
    let visible: Vec<_> = entries
        .iter()
        .filter(|e| {
            if show_all {
                return true;
            }
            if e.is_system {
                return false;
            }
            if config.ignore_ports.contains(&e.port) {
                return false;
            }
            let proc_lower = e.process_name.to_lowercase();
            !config.ignore_processes.contains(&proc_lower)
        })
        .collect();

    if json {
        let payload: Vec<_> = visible.iter().map(|e| e.to_json_value()).collect();
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    if visible.is_empty() {
        println!("No active listening ports found.");
        return Ok(());
    }

    println!(
        "{:<7} {:<5} {:<28} {:<10} {:<15} {:<8} {:<9} COMMAND",
        "PORT", "PROTO", "PROJECT / CONTEXT", "TYPE", "PROCESS", "PID", "RAM"
    );
    println!("{}", "-".repeat(108));

    for e in visible {
        println!(
            "{:<7} {:<5} {:<28} {:<10} {:<15} {:<8} {:<9} {}",
            e.port,
            e.protocol,
            truncate_plain(&e.display_project(), 27),
            e.category.label(),
            truncate_plain(&e.process_name, 14),
            e.pid,
            e.display_memory(),
            truncate_plain(&e.command, 48),
        );
    }

    Ok(())
}

fn run_find_mode(
    scanner: &mut dyn PortScanner,
    port: u16,
    include_udp: bool,
    json: bool,
) -> Result<()> {
    let entries = scanner.scan_enriched(include_udp)?;
    let matches: Vec<_> = entries.iter().filter(|e| e.port == port).collect();

    if json {
        let payload: Vec<_> = matches.iter().map(|e| e.to_json_value()).collect();
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    if matches.is_empty() {
        println!("No active process listening on port {port}.");
        return Ok(());
    }

    for (idx, e) in matches.iter().enumerate() {
        if idx > 0 {
            println!("{}", "-".repeat(60));
        }
        println!("Port:      {} ({})", e.port, e.protocol);
        println!("Project:   {}", e.display_project());
        println!("Type:      {}", e.category.label());
        println!("Process:   {} (PID {})", e.process_name, e.pid);
        if let Some(parent) = e.display_parent() {
            println!("Parent:    {parent}");
        }
        println!("User:      {}", e.user);
        println!("Bind:      {}", e.display_bind());
        println!(
            "Resources: {} RAM | {:.1}% CPU | Uptime {}",
            e.display_memory(),
            e.cpu_percent,
            e.display_uptime()
        );
        if let Some(ref cwd) = e.cwd {
            println!("Directory: {}", cwd.display());
        }
        println!("Command:   {}", e.command);
    }

    Ok(())
}

fn run_check_mode(
    scanner: &mut dyn PortScanner,
    port: u16,
    include_udp: bool,
    quiet: bool,
) -> Result<()> {
    let entries = scanner.scan_enriched(include_udp)?;
    let matches: Vec<_> = entries.iter().filter(|e| e.port == port).collect();

    if matches.is_empty() {
        if !quiet {
            println!("Port {port} is available.");
        }
        return Ok(());
    }

    if !quiet {
        for e in &matches {
            eprintln!(
                "Port {} ({}) is in use by {} (PID {})",
                e.port,
                e.protocol,
                e.display_project(),
                e.pid
            );
        }
    }
    std::process::exit(1);
}

fn run_kill_mode(
    scanner: &mut dyn PortScanner,
    ports: &[u16],
    force: bool,
    include_udp: bool,
    allow_system: bool,
) -> Result<()> {
    let entries = scanner.scan_enriched(include_udp)?;
    let target_ports: HashSet<u16> = ports.iter().copied().collect();
    let matches: Vec<_> = entries
        .iter()
        .filter(|e| target_ports.contains(&e.port))
        .collect();

    if matches.is_empty() {
        let list: Vec<String> = ports.iter().map(|p| p.to_string()).collect();
        return Err(anyhow!(
            "No active process found on port(s): {}",
            list.join(", ")
        ));
    }

    let signal = if force {
        KillSignal::ForceKill
    } else {
        KillSignal::Terminate
    };

    let mut seen_pids = HashSet::new();
    let mut had_error = false;

    for entry in matches {
        if !seen_pids.insert(entry.pid) {
            continue;
        }
        if entry.is_system && !allow_system {
            eprintln!(
                "Refusing to stop system process {} (PID {}) on port {}. Pass --yes to override.",
                entry.process_name, entry.pid, entry.port
            );
            had_error = true;
            continue;
        }

        match scanner.kill_process(entry.pid, signal) {
            Ok(()) => {
                println!(
                    "Sent {} to {} (PID {}) on port {}",
                    signal.name(),
                    entry.display_project(),
                    entry.pid,
                    entry.port
                );
            }
            Err(err) => {
                eprintln!(
                    "Failed to stop PID {} on port {}: {err}",
                    entry.pid, entry.port
                );
                had_error = true;
            }
        }
    }

    if had_error {
        return Err(anyhow!("One or more processes could not be terminated"));
    }
    Ok(())
}

fn truncate_plain(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let p: String = s.chars().take(max.saturating_sub(1)).collect();
        format!("{p}…")
    }
}

fn run_tui(scanner: &mut dyn PortScanner, cli: Cli, config: &AppConfig) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let show_system = cli.all || config.show_system;
    let include_udp = cli.udp || config.include_udp;
    let mut app = App::new(show_system, include_udp, config);
    app.refresh(scanner);

    let interval_ms = cli
        .interval_ms
        .unwrap_or(config.refresh_interval_ms)
        .max(500);
    let refresh_interval = Duration::from_millis(interval_ms);
    let res = event_loop(&mut terminal, &mut app, scanner, refresh_interval);

    // Always restore terminal state cleanly, even on error
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    scanner: &mut dyn PortScanner,
    refresh_interval: Duration,
) -> Result<()> {
    while !app.should_quit {
        app.clear_expired_status();
        terminal.draw(|frame| ui::render(frame, app))?;

        let timeout = refresh_interval
            .checked_sub(app.last_refresh.elapsed())
            .unwrap_or(Duration::from_millis(50))
            .min(Duration::from_millis(200));

        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    handle_key(app, key, scanner);
                }
                Event::Mouse(mouse) => {
                    handle_mouse(app, mouse);
                }
                _ => {}
            }
        }

        // Pause background refresh while confirmation modal is open
        if app.pending_kill.is_none()
            && app.pending_restart.is_none()
            && app.last_refresh.elapsed() >= refresh_interval
        {
            app.refresh(scanner);
        }
    }

    Ok(())
}

fn handle_mouse(app: &mut App, mouse: MouseEvent) {
    if app.show_help || app.pending_kill.is_some() || app.pending_restart.is_some() {
        return;
    }

    match mouse.kind {
        MouseEventKind::ScrollDown => app.select_next(),
        MouseEventKind::ScrollUp => app.select_prev(),
        MouseEventKind::Down(MouseButton::Left) => {
            app.select_at_mouse_row(mouse.column, mouse.row);
        }
        _ => {}
    }
}

fn handle_key(app: &mut App, key: KeyEvent, scanner: &mut dyn PortScanner) {
    // Ctrl+C always exits cleanly
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        app.should_quit = true;
        return;
    }

    // 1. Help modal active
    if app.show_help {
        match key.code {
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter => {
                app.show_help = false;
            }
            _ => {}
        }
        return;
    }

    // 2. Kill confirmation modal active
    if app.pending_kill.is_some() {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.confirm_pending_kill(scanner);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                app.cancel_pending_kill();
            }
            _ => {}
        }
        return;
    }

    // 3. Restart confirmation modal active
    if app.pending_restart.is_some() {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                app.confirm_pending_restart(scanner);
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                app.cancel_pending_restart();
            }
            _ => {}
        }
        return;
    }

    // 4. Search input mode
    if app.input_mode == InputMode::Search {
        match key.code {
            KeyCode::Enter => {
                app.input_mode = InputMode::Normal;
            }
            KeyCode::Esc => {
                app.search_query.clear();
                app.input_mode = InputMode::Normal;
                app.rebuild_filtered(None);
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.rebuild_filtered(None);
            }
            KeyCode::Char(c) => {
                app.search_query.push(c);
                app.rebuild_filtered(None);
            }
            _ => {}
        }
        return;
    }

    // 5. Normal navigation mode
    match key.code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Esc => {
            if !app.search_query.is_empty() {
                app.search_query.clear();
                app.rebuild_filtered(None);
            } else if !app.marked.is_empty() {
                app.clear_marks();
            }
        }
        KeyCode::Down | KeyCode::Char('j') => app.select_next(),
        KeyCode::Up | KeyCode::Char('k') => app.select_prev(),
        KeyCode::Char('g') | KeyCode::Home => app.select_first(),
        KeyCode::Char('G') | KeyCode::End => app.select_last(),
        KeyCode::Char(' ') => app.toggle_mark_current(),
        KeyCode::Char('c') => app.clear_marks(),
        KeyCode::Char('x') | KeyCode::Enter => app.request_kill(KillSignal::Terminate, scanner),
        KeyCode::Char('X') => app.request_kill(KillSignal::ForceKill, scanner),
        KeyCode::Char('R') => app.request_restart(),
        KeyCode::Char('o') => app.open_selected_in_browser(),
        KeyCode::Char('y') => app.copy_selected_url(),
        KeyCode::Char('/') => app.input_mode = InputMode::Search,
        KeyCode::Char('S') => app.cycle_sort(),
        KeyCode::Char('v') => app.reverse_sort(),
        KeyCode::Char('t') => app.cycle_theme(),
        KeyCode::Char('s') => app.toggle_system(),
        KeyCode::Char('u') => app.toggle_udp(scanner),
        KeyCode::Tab => app.cycle_category(),
        KeyCode::Char('r') => {
            app.refresh(scanner);
            app.set_status("Refreshed active ports".to_string(), false);
        }
        KeyCode::Char('?') => app.show_help = true,
        _ => {}
    }
}
