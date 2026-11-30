pub mod theme;

use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::app::{App, InputMode, SortBy};
use crate::model::{KillSignal, PortEntry};
use crate::ui::theme::Palette;

pub fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let palette = Palette::from_theme(app.theme);
    let show_search = app.input_mode == InputMode::Search || !app.search_query.is_empty();

    let mut constraints = vec![Constraint::Length(3)]; // Header
    if show_search {
        constraints.push(Constraint::Length(3)); // Search bar
    }
    constraints.push(Constraint::Min(8)); // Main port table
    constraints.push(Constraint::Length(6)); // Detail panel
    constraints.push(Constraint::Length(2)); // Footer / status

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let mut idx = 0;
    render_header(frame, app, palette, chunks[idx]);
    idx += 1;

    if show_search {
        render_search(frame, app, palette, chunks[idx]);
        idx += 1;
    }

    render_table(frame, app, palette, chunks[idx]);
    idx += 1;

    render_details(frame, app, palette, chunks[idx]);
    idx += 1;

    render_footer(frame, app, palette, chunks[idx]);

    // Overlays
    if app.show_help {
        render_help_modal(frame, palette, area);
    } else if app.pending_kill.is_some() {
        render_confirm_modal(frame, app, palette, area);
    } else if app.pending_restart.is_some() {
        render_restart_modal(frame, app, palette, area);
    }
}

fn render_header(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let visible_count = app.filtered_indices.len();
    let hidden_sys = app.hidden_system_count();
    let marked_count = app.marked.len();

    let mut spans = vec![
        Span::styled(
            format!(" portonf v{} ", env!("CARGO_PKG_VERSION")),
            palette.header_brand(),
        ),
        Span::styled("│ ", Style::default().fg(theme::BORDER)),
        Span::styled("Ports: ", Style::default().fg(Color::Gray)),
        Span::styled(
            visible_count.to_string(),
            Style::default()
                .fg(theme::TEXT_BRIGHT)
                .add_modifier(Modifier::BOLD),
        ),
    ];

    if hidden_sys > 0 {
        spans.push(Span::styled(
            format!(" ({hidden_sys} hidden)"),
            Style::default().fg(theme::TEXT_MUTED),
        ));
    }

    if marked_count > 0 {
        spans.push(Span::styled("  │  ", Style::default().fg(theme::BORDER)));
        spans.push(Span::styled(
            format!("Selected: {marked_count}"),
            Style::default()
                .fg(theme::WARNING)
                .add_modifier(Modifier::BOLD),
        ));
    }

    spans.push(Span::styled("  │  ", Style::default().fg(theme::BORDER)));
    spans.push(Span::styled("[s] Sys: ", Style::default().fg(Color::Gray)));
    spans.push(if app.show_system {
        Span::styled(" ON ", palette.badge_on())
    } else {
        Span::styled("OFF", theme::badge_off())
    });

    spans.push(Span::raw("  "));
    spans.push(Span::styled("[u] UDP: ", Style::default().fg(Color::Gray)));
    spans.push(if app.include_udp {
        Span::styled(" ON ", palette.badge_on())
    } else {
        Span::styled("OFF", theme::badge_off())
    });

    spans.push(Span::raw("  "));
    spans.push(Span::styled("[Tab] ", Style::default().fg(Color::Gray)));
    spans.push(Span::styled(
        format!(" {} ", app.category_filter.label()),
        palette.badge_on(),
    ));

    spans.push(Span::raw("  "));
    let arrow = if app.sort_desc { "▼" } else { "▲" };
    spans.push(Span::styled("[S] ", Style::default().fg(Color::Gray)));
    spans.push(Span::styled(
        format!("{}{}", app.sort_by.label(), arrow),
        Style::default().fg(palette.accent),
    ));

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER));

    let header = Paragraph::new(Line::from(spans)).block(block);
    frame.render_widget(header, area);
}

fn render_search(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let is_editing = app.input_mode == InputMode::Search;
    let border_color = if is_editing {
        palette.accent
    } else {
        theme::BORDER
    };

    let cursor = if is_editing { "█" } else { "" };
    let hint = if is_editing {
        "  (Enter to apply, Esc to clear)"
    } else {
        "  (Press / to edit, Esc to clear)"
    };

    let line = Line::from(vec![
        Span::styled(" / ", palette.key_style()),
        Span::styled(
            format!("{}{}", app.search_query, cursor),
            Style::default().fg(theme::TEXT_BRIGHT),
        ),
        Span::styled(hint, Style::default().fg(theme::TEXT_MUTED)),
    ]);

    let block = Block::default()
        .title(" Filter ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    frame.render_widget(Paragraph::new(line).block(block), area);
}

fn col_label(base: &str, active: bool, desc: bool) -> String {
    if active {
        let arrow = if desc { "▼" } else { "▲" };
        format!("{base} {arrow}")
    } else {
        base.to_string()
    }
}

fn render_table(frame: &mut Frame, app: &mut App, palette: Palette, area: Rect) {
    app.table_area = area;

    if app.filtered_indices.is_empty() {
        let msg = if !app.search_query.is_empty() {
            format!(
                "No active ports match \"{}\". Press Esc to clear filter.",
                app.search_query
            )
        } else if !app.show_system && app.hidden_system_count() > 0 {
            format!(
                "No user/developer ports listening right now ({} system/ignored ports hidden — press 's' to view).",
                app.hidden_system_count()
            )
        } else {
            "No active listening ports found.".to_string()
        };

        let empty = Paragraph::new(Line::from(Span::styled(
            msg,
            Style::default().fg(Color::Gray),
        )))
        .block(
            Block::default()
                .title(" Active Ports ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme::BORDER)),
        );
        frame.render_widget(empty, area);
        return;
    }

    let header = Row::new(vec![
        Cell::from(" "),
        Cell::from(col_label(
            "PORT",
            app.sort_by == SortBy::Port,
            app.sort_desc,
        )),
        Cell::from("PROTO"),
        Cell::from(col_label(
            "PROJECT / CONTEXT",
            app.sort_by == SortBy::Project,
            app.sort_desc,
        )),
        Cell::from("TYPE"),
        Cell::from("PROCESS"),
        Cell::from(col_label("PID", app.sort_by == SortBy::Pid, app.sort_desc)),
        Cell::from(col_label(
            "RAM",
            app.sort_by == SortBy::Memory,
            app.sort_desc,
        )),
        Cell::from(col_label("CPU", app.sort_by == SortBy::Cpu, app.sort_desc)),
        Cell::from("COMMAND"),
    ])
    .style(theme::table_header())
    .height(1);

    let rows: Vec<Row> = app
        .filtered_indices
        .iter()
        .map(|&idx| {
            let entry = &app.entries[idx];
            build_row(entry, app.marked.contains(&entry.key()))
        })
        .collect();

    let widths = [
        Constraint::Length(3),      // mark
        Constraint::Length(8),      // port
        Constraint::Length(5),      // proto
        Constraint::Percentage(25), // project / context
        Constraint::Length(10),     // category
        Constraint::Length(14),     // process
        Constraint::Length(8),      // pid
        Constraint::Length(9),      // ram
        Constraint::Length(7),      // cpu
        Constraint::Fill(1),        // command
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::default()
                .title(" Active Ports ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme::BORDER)),
        )
        .row_highlight_style(palette.row_selected())
        .highlight_symbol("▸");

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn build_row<'a>(entry: &'a PortEntry, is_marked: bool) -> Row<'a> {
    let cat_color = theme::category_color(entry.category);
    let mark_cell = if is_marked {
        Cell::from(Span::styled(
            "[x]",
            Style::default()
                .fg(theme::WARNING)
                .add_modifier(Modifier::BOLD),
        ))
    } else {
        Cell::from("   ")
    };

    let port_cell = Cell::from(Span::styled(
        entry.port.to_string(),
        Style::default()
            .fg(theme::TEXT_BRIGHT)
            .add_modifier(Modifier::BOLD),
    ));

    let proto_cell = Cell::from(Span::styled(
        entry.protocol.to_string(),
        Style::default().fg(Color::DarkGray),
    ));

    let project_cell = Cell::from(Line::from(vec![
        Span::styled("● ", Style::default().fg(cat_color)),
        Span::styled(
            truncate(&entry.display_project(), 34),
            Style::default().fg(theme::TEXT_BRIGHT),
        ),
    ]));

    let cat_cell = Cell::from(Span::styled(
        entry.category.label(),
        Style::default().fg(cat_color),
    ));

    let proc_cell = Cell::from(truncate(&entry.process_name, 13));
    let pid_cell = Cell::from(entry.pid.to_string());
    let ram_cell = Cell::from(entry.display_memory());
    let cpu_cell = Cell::from(format!("{:.1}%", entry.cpu_percent));
    let cmd_cell = Cell::from(Span::styled(
        truncate(&entry.command, 60),
        Style::default().fg(Color::Gray),
    ));

    Row::new(vec![
        mark_cell,
        port_cell,
        proto_cell,
        project_cell,
        cat_cell,
        proc_cell,
        pid_cell,
        ram_cell,
        cpu_cell,
        cmd_cell,
    ])
}

fn render_details(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let block = Block::default()
        .title(" Process Details ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::BORDER));

    let Some(entry) = app.selected_entry() else {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "Select a port to inspect its working directory, command, and resource usage.",
                Style::default().fg(theme::TEXT_MUTED),
            ))
            .block(block),
            area,
        );
        return;
    };

    let cwd_display = entry
        .cwd
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unavailable".to_string());

    let mut meta_spans = vec![
        Span::styled("Bind: ", Style::default().fg(Color::Gray)),
        Span::styled(entry.display_bind(), Style::default().fg(palette.accent)),
        Span::styled("   User: ", Style::default().fg(Color::Gray)),
        Span::styled(&entry.user, Style::default().fg(theme::TEXT_BRIGHT)),
        Span::styled("   CPU: ", Style::default().fg(Color::Gray)),
        Span::styled(
            format!("{:.1}%", entry.cpu_percent),
            Style::default().fg(theme::TEXT_BRIGHT),
        ),
        Span::styled("   RAM: ", Style::default().fg(Color::Gray)),
        Span::styled(
            entry.display_memory(),
            Style::default().fg(theme::TEXT_BRIGHT),
        ),
        Span::styled("   Uptime: ", Style::default().fg(Color::Gray)),
        Span::styled(
            entry.display_uptime(),
            Style::default().fg(theme::TEXT_BRIGHT),
        ),
    ];

    if let Some(parent) = entry.display_parent() {
        meta_spans.push(Span::styled(
            "   Parent: ",
            Style::default().fg(Color::Gray),
        ));
        meta_spans.push(Span::styled(
            parent,
            Style::default().fg(theme::TEXT_BRIGHT),
        ));
    }

    let lines = vec![
        Line::from(vec![
            Span::styled("Directory: ", Style::default().fg(Color::Gray)),
            Span::styled(cwd_display, Style::default().fg(theme::TEXT_BRIGHT)),
        ]),
        Line::from(vec![
            Span::styled("Command:   ", Style::default().fg(Color::Gray)),
            Span::styled(&entry.command, Style::default().fg(Color::White)),
        ]),
        Line::from(meta_spans),
    ];

    let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_footer(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // Line 1: Toast / Status bar
    if let Some(ref status) = app.status {
        let style = if status.is_error {
            Style::default()
                .fg(theme::DANGER)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(theme::SUCCESS)
                .add_modifier(Modifier::BOLD)
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(format!(" {}", status.text), style))),
            chunks[0],
        );
    }

    // Line 2: Keybinding legend
    let keys = Line::from(vec![
        Span::raw(" "),
        Span::styled("[j/k]", palette.key_style()),
        Span::raw(" Move  "),
        Span::styled("[Space]", palette.key_style()),
        Span::raw(" Select  "),
        Span::styled("[x]", palette.key_style()),
        Span::raw(" Stop  "),
        Span::styled("[X]", palette.key_style()),
        Span::raw(" Kill  "),
        Span::styled("[R]", palette.key_style()),
        Span::raw(" Restart  "),
        Span::styled("[o]", palette.key_style()),
        Span::raw(" Open  "),
        Span::styled("[y]", palette.key_style()),
        Span::raw(" Copy  "),
        Span::styled("[/]", palette.key_style()),
        Span::raw(" Search  "),
        Span::styled("[S/v]", palette.key_style()),
        Span::raw(" Sort  "),
        Span::styled("[t]", palette.key_style()),
        Span::raw(" Theme  "),
        Span::styled("[?]", palette.key_style()),
        Span::raw(" Help  "),
        Span::styled("[q]", palette.key_style()),
        Span::raw(" Quit"),
    ]);

    frame.render_widget(Paragraph::new(keys), chunks[1]);
}

fn render_confirm_modal(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let Some(ref pending) = app.pending_kill else {
        return;
    };

    let popup = centered_rect(60, 40, area);
    frame.render_widget(Clear, popup);

    let title = match pending.signal {
        KillSignal::Terminate => " Confirm Terminate (SIGTERM) ",
        KillSignal::ForceKill => " Confirm Force Kill (SIGKILL) ",
    };

    let border_color = if pending.includes_system || pending.signal == KillSignal::ForceKill {
        theme::DANGER
    } else {
        theme::WARNING
    };

    let mut lines = Vec::new();
    if pending.includes_system {
        lines.push(Line::from(Span::styled(
            "WARNING: Selection includes a system or root-owned process!",
            Style::default()
                .fg(theme::DANGER)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::raw(""));
    }

    lines.push(Line::from(format!(
        "Send {} to {} target(s)?",
        pending.signal.name(),
        pending.targets.len()
    )));
    lines.push(Line::raw(""));

    for target in pending.targets.iter().take(6) {
        lines.push(Line::from(vec![
            Span::styled("  • ", Style::default().fg(theme::WARNING)),
            Span::styled(
                format!("Port {} ", target.port),
                Style::default()
                    .fg(theme::TEXT_BRIGHT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!(
                "- {} (PID {}, user: {})",
                target.display_project(),
                target.pid,
                target.user
            )),
        ]));
    }
    if pending.targets.len() > 6 {
        lines.push(Line::from(Span::styled(
            format!("  ... and {} more", pending.targets.len() - 6),
            Style::default().fg(Color::Gray),
        )));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(vec![
        Span::styled(
            "[y / Enter]",
            Style::default()
                .fg(theme::DANGER)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" Confirm    "),
        Span::styled("[n / Esc]", palette.key_style()),
        Span::raw(" Cancel"),
    ]));

    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let modal = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    frame.render_widget(modal, popup);
}

fn render_restart_modal(frame: &mut Frame, app: &App, palette: Palette, area: Rect) {
    let Some(ref entry) = app.pending_restart else {
        return;
    };

    let popup = centered_rect(64, 42, area);
    frame.render_widget(Clear, popup);

    let cwd_str = entry
        .cwd
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let lines = vec![
        Line::from(vec![
            Span::raw("Stop and relaunch "),
            Span::styled(
                entry.display_project(),
                Style::default()
                    .fg(theme::TEXT_BRIGHT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!(" (Port {}, PID {})?", entry.port, entry.pid)),
        ]),
        Line::raw(""),
        Line::from(vec![
            Span::styled("  Directory: ", Style::default().fg(Color::Gray)),
            Span::styled(cwd_str, Style::default().fg(palette.accent)),
        ]),
        Line::from(vec![
            Span::styled("  Command:   ", Style::default().fg(Color::Gray)),
            Span::styled(&entry.command, Style::default().fg(theme::TEXT_BRIGHT)),
        ]),
        Line::raw(""),
        Line::from(Span::styled(
            "  Note: Relaunched detached in the background (stdout/stderr detached).",
            Style::default().fg(theme::TEXT_MUTED),
        )),
        Line::raw(""),
        Line::from(vec![
            Span::styled(
                "[y / Enter]",
                Style::default()
                    .fg(theme::SUCCESS)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" Restart    "),
            Span::styled("[n / Esc]", palette.key_style()),
            Span::raw(" Cancel"),
        ]),
    ];

    let block = Block::default()
        .title(" Confirm Process Restart ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.accent));

    let modal = Paragraph::new(lines)
        .block(block)
        .wrap(Wrap { trim: false });
    frame.render_widget(modal, popup);
}

fn render_help_modal(frame: &mut Frame, palette: Palette, area: Rect) {
    let popup = centered_rect(60, 68, area);
    frame.render_widget(Clear, popup);

    let lines = vec![
        Line::from(Span::styled(
            "portonf — Keyboard Shortcuts",
            palette.header_brand(),
        )),
        Line::raw(""),
        help_line(palette, "↑ / ↓ or j / k", "Move selection up / down"),
        help_line(palette, "g / G", "Jump to top / bottom"),
        help_line(palette, "Space", "Toggle multi-select on current port"),
        help_line(palette, "c", "Clear multi-selection"),
        help_line(palette, "x / Enter", "Gracefully terminate (SIGTERM)"),
        help_line(palette, "X", "Force kill (SIGKILL, with confirmation)"),
        help_line(palette, "R", "Restart process in original directory"),
        help_line(palette, "o", "Open http://localhost:<port> in browser"),
        help_line(palette, "y", "Copy http://localhost:<port> to clipboard"),
        help_line(
            palette,
            "Mouse",
            "Click row to select / scroll wheel to move",
        ),
        help_line(
            palette,
            "/",
            "Filter by port, project, process, PID, or command",
        ),
        help_line(palette, "S / v", "Cycle sort column / reverse sort order"),
        help_line(palette, "s", "Toggle system/ignored background ports"),
        help_line(palette, "u", "Toggle UDP sockets"),
        help_line(
            palette,
            "Tab",
            "Cycle category filter (All / Dev / DB / Container)",
        ),
        help_line(
            palette,
            "t",
            "Cycle accent theme (Cyan / Emerald / Amber / Rose / Mono)",
        ),
        help_line(palette, "r", "Refresh port list immediately"),
        help_line(palette, "? / Esc", "Close this help dialog"),
        help_line(palette, "q / Ctrl+C", "Quit portonf"),
    ];

    let block = Block::default()
        .title(" Help ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.accent));

    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

fn help_line<'a>(palette: Palette, key: &'a str, desc: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {key:<16}"), palette.key_style()),
        Span::raw(desc),
    ])
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

fn truncate(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars > 1 {
        let prefix: String = s.chars().take(max_chars - 1).collect();
        format!("{prefix}…")
    } else {
        s.chars().take(max_chars).collect()
    }
}
