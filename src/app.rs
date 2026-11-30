use std::cmp::Ordering;
use std::collections::HashSet;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ratatui::layout::Rect;
use ratatui::widgets::TableState;

use crate::config::{AppConfig, ThemeName};
use crate::model::{CategoryFilter, KillSignal, PortEntry, PortKey};
use crate::platform::PortScanner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Port,
    Memory,
    Cpu,
    Pid,
    Project,
}

impl SortBy {
    pub fn next(self) -> Self {
        match self {
            SortBy::Port => SortBy::Memory,
            SortBy::Memory => SortBy::Cpu,
            SortBy::Cpu => SortBy::Pid,
            SortBy::Pid => SortBy::Project,
            SortBy::Project => SortBy::Port,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortBy::Port => "Port",
            SortBy::Memory => "RAM",
            SortBy::Cpu => "CPU",
            SortBy::Pid => "PID",
            SortBy::Project => "Project",
        }
    }

    pub fn default_descending(self) -> bool {
        matches!(self, SortBy::Memory | SortBy::Cpu)
    }
}

#[derive(Debug, Clone)]
pub struct PendingKill {
    pub targets: Vec<PortEntry>,
    pub signal: KillSignal,
    pub includes_system: bool,
}

#[derive(Debug, Clone)]
pub struct StatusMessage {
    pub text: String,
    pub is_error: bool,
    pub created_at: Instant,
}

pub struct App {
    pub entries: Vec<PortEntry>,
    pub filtered_indices: Vec<usize>,
    pub table_state: TableState,
    pub table_area: Rect,
    pub marked: HashSet<PortKey>,
    pub show_system: bool,
    pub include_udp: bool,
    pub category_filter: CategoryFilter,
    pub sort_by: SortBy,
    pub sort_desc: bool,
    pub theme: ThemeName,
    pub ignore_ports: HashSet<u16>,
    pub ignore_processes: HashSet<String>,
    pub input_mode: InputMode,
    pub search_query: String,
    pub show_help: bool,
    pub pending_kill: Option<PendingKill>,
    pub pending_restart: Option<PortEntry>,
    pub status: Option<StatusMessage>,
    pub should_quit: bool,
    pub last_refresh: Instant,
}

impl App {
    pub fn new(show_system: bool, include_udp: bool, config: &AppConfig) -> Self {
        Self {
            entries: Vec::new(),
            filtered_indices: Vec::new(),
            table_state: TableState::default(),
            table_area: Rect::default(),
            marked: HashSet::new(),
            show_system,
            include_udp,
            category_filter: CategoryFilter::All,
            sort_by: SortBy::Port,
            sort_desc: false,
            theme: config.theme,
            ignore_ports: config.ignore_ports.iter().copied().collect(),
            ignore_processes: config.ignore_processes.iter().cloned().collect(),
            input_mode: InputMode::Normal,
            search_query: String::new(),
            show_help: false,
            pending_kill: None,
            pending_restart: None,
            status: None,
            should_quit: false,
            last_refresh: Instant::now(),
        }
    }

    pub fn refresh(&mut self, scanner: &mut dyn PortScanner) {
        let prev_key = self.selected_entry().map(|e| e.key());

        match scanner.scan_enriched(self.include_udp) {
            Ok(entries) => {
                // Prune any marked items that no longer exist
                let live_keys: HashSet<PortKey> = entries.iter().map(|e| e.key()).collect();
                self.marked.retain(|k| live_keys.contains(k));

                self.entries = entries;
                self.rebuild_filtered(prev_key);
                self.last_refresh = Instant::now();
            }
            Err(err) => {
                self.set_status(format!("Scan error: {err}"), true);
            }
        }
    }

    fn is_user_ignored(&self, entry: &PortEntry) -> bool {
        self.ignore_ports.contains(&entry.port)
            || self
                .ignore_processes
                .contains(&entry.process_name.to_lowercase())
    }

    pub fn rebuild_filtered(&mut self, preserve_key: Option<PortKey>) {
        let query = self.search_query.trim().to_lowercase();

        let mut indices: Vec<usize> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                if (entry.is_system || self.is_user_ignored(entry)) && !self.show_system {
                    return false;
                }
                if !entry.is_system && !self.category_filter.matches(entry.category) {
                    return false;
                }
                if entry.is_system && self.category_filter != CategoryFilter::All {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                entry.port.to_string().contains(&query)
                    || entry.pid.to_string().contains(&query)
                    || entry.process_name.to_lowercase().contains(&query)
                    || entry.display_project().to_lowercase().contains(&query)
                    || entry.command.to_lowercase().contains(&query)
                    || entry.user.to_lowercase().contains(&query)
            })
            .map(|(idx, _)| idx)
            .collect();

        let sort_by = self.sort_by;
        let sort_desc = self.sort_desc;
        indices.sort_by(|&a_idx, &b_idx| {
            let a = &self.entries[a_idx];
            let b = &self.entries[b_idx];
            let ord = match sort_by {
                SortBy::Port => a.port.cmp(&b.port),
                SortBy::Memory => a.memory_bytes.cmp(&b.memory_bytes),
                SortBy::Cpu => a
                    .cpu_percent
                    .partial_cmp(&b.cpu_percent)
                    .unwrap_or(Ordering::Equal),
                SortBy::Pid => a.pid.cmp(&b.pid),
                SortBy::Project => a
                    .display_project()
                    .to_lowercase()
                    .cmp(&b.display_project().to_lowercase()),
            };
            let ordered = if sort_desc { ord.reverse() } else { ord };
            ordered
                .then_with(|| a.port.cmp(&b.port))
                .then_with(|| a.pid.cmp(&b.pid))
        });

        self.filtered_indices = indices;

        if self.filtered_indices.is_empty() {
            self.table_state.select(None);
            return;
        }

        if let Some(target_key) = preserve_key {
            if let Some(pos) = self
                .filtered_indices
                .iter()
                .position(|&idx| self.entries[idx].key() == target_key)
            {
                self.table_state.select(Some(pos));
                return;
            }
        }

        let next_idx = self
            .table_state
            .selected()
            .map(|i| i.min(self.filtered_indices.len() - 1))
            .unwrap_or(0);
        self.table_state.select(Some(next_idx));
    }

    pub fn selected_entry(&self) -> Option<&PortEntry> {
        let row = self.table_state.selected()?;
        let &idx = self.filtered_indices.get(row)?;
        self.entries.get(idx)
    }

    pub fn hidden_system_count(&self) -> usize {
        if self.show_system {
            0
        } else {
            self.entries
                .iter()
                .filter(|e| e.is_system || self.is_user_ignored(e))
                .count()
        }
    }

    pub fn select_next(&mut self) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let next = match self.table_state.selected() {
            Some(i) if i + 1 < self.filtered_indices.len() => i + 1,
            Some(_) => 0,
            None => 0,
        };
        self.table_state.select(Some(next));
    }

    pub fn select_prev(&mut self) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let prev = match self.table_state.selected() {
            Some(0) | None => self.filtered_indices.len() - 1,
            Some(i) => i - 1,
        };
        self.table_state.select(Some(prev));
    }

    pub fn select_first(&mut self) {
        if !self.filtered_indices.is_empty() {
            self.table_state.select(Some(0));
        }
    }

    pub fn select_last(&mut self) {
        if !self.filtered_indices.is_empty() {
            self.table_state
                .select(Some(self.filtered_indices.len() - 1));
        }
    }

    pub fn toggle_mark_current(&mut self) {
        if let Some(key) = self.selected_entry().map(|e| e.key()) {
            if !self.marked.remove(&key) {
                self.marked.insert(key);
            }
            self.select_next();
        }
    }

    pub fn clear_marks(&mut self) {
        self.marked.clear();
    }

    pub fn toggle_system(&mut self) {
        let key = self.selected_entry().map(|e| e.key());
        self.show_system = !self.show_system;
        self.rebuild_filtered(key);
    }

    pub fn toggle_udp(&mut self, scanner: &mut dyn PortScanner) {
        self.include_udp = !self.include_udp;
        self.refresh(scanner);
    }

    pub fn cycle_category(&mut self) {
        let key = self.selected_entry().map(|e| e.key());
        self.category_filter = self.category_filter.next();
        self.rebuild_filtered(key);
    }

    pub fn cycle_sort(&mut self) {
        let key = self.selected_entry().map(|e| e.key());
        self.sort_by = self.sort_by.next();
        self.sort_desc = self.sort_by.default_descending();
        self.rebuild_filtered(key);
        let dir = if self.sort_desc { "desc" } else { "asc" };
        self.set_status(format!("Sorted by {} ({dir})", self.sort_by.label()), false);
    }

    pub fn reverse_sort(&mut self) {
        let key = self.selected_entry().map(|e| e.key());
        self.sort_desc = !self.sort_desc;
        self.rebuild_filtered(key);
        let dir = if self.sort_desc { "desc" } else { "asc" };
        self.set_status(format!("Sorted by {} ({dir})", self.sort_by.label()), false);
    }

    pub fn cycle_theme(&mut self) {
        self.theme = self.theme.next();
        self.set_status(format!("Theme: {}", self.theme.label()), false);
    }

    /// Open `http://localhost:<port>` for the highlighted entry in the OS default browser.
    pub fn open_selected_in_browser(&mut self) {
        let Some(port) = self.selected_entry().map(|e| e.port) else {
            return;
        };
        let url = format!("http://localhost:{port}");

        let result = {
            #[cfg(target_os = "macos")]
            {
                Command::new("open")
                    .arg(&url)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            }
            #[cfg(target_os = "linux")]
            {
                Command::new("xdg-open")
                    .arg(&url)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            }
            #[cfg(target_os = "windows")]
            {
                Command::new("cmd")
                    .args(["/C", "start", "", &url])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            }
        };

        match result {
            Ok(_) => self.set_status(format!("Opened {url} in browser"), false),
            Err(err) => self.set_status(format!("Failed to open browser: {err}"), true),
        }
    }

    /// Select a table row based on a mouse click's terminal Y coordinate.
    pub fn select_at_mouse_row(&mut self, mouse_col: u16, mouse_row: u16) {
        if self.filtered_indices.is_empty() {
            return;
        }
        let area = self.table_area;
        if mouse_col < area.x || mouse_col >= area.x + area.width {
            return;
        }
        // Row 0 of data starts after top border (1) + header row (1)
        let data_start_y = area.y.saturating_add(2);
        let data_end_y = area.y.saturating_add(area.height.saturating_sub(1));
        if mouse_row < data_start_y || mouse_row >= data_end_y {
            return;
        }
        let relative = (mouse_row - data_start_y) as usize;
        let idx = self.table_state.offset() + relative;
        if idx < self.filtered_indices.len() {
            self.table_state.select(Some(idx));
        }
    }

    /// Copy `http://localhost:<port>` for the highlighted entry to the OS clipboard.
    pub fn copy_selected_url(&mut self) {
        let Some(port) = self.selected_entry().map(|e| e.port) else {
            return;
        };
        let url = format!("http://localhost:{port}");

        match copy_to_clipboard(&url) {
            Ok(()) => self.set_status(format!("Copied {url} to clipboard"), false),
            Err(err) => self.set_status(format!("Clipboard copy failed: {err}"), true),
        }
    }

    /// Initiate kill flow for either all marked entries or the currently highlighted entry.
    pub fn request_kill(&mut self, signal: KillSignal, scanner: &mut dyn PortScanner) {
        let targets: Vec<PortEntry> = if !self.marked.is_empty() {
            self.entries
                .iter()
                .filter(|e| self.marked.contains(&e.key()))
                .cloned()
                .collect()
        } else if let Some(entry) = self.selected_entry() {
            vec![entry.clone()]
        } else {
            return;
        };

        if targets.is_empty() {
            return;
        }

        let includes_system = targets
            .iter()
            .any(|t| t.is_system || t.user == "root" || t.user.starts_with('_'));

        // Always confirm on ForceKill (SIGKILL), multi-kill, or system/root processes.
        if signal == KillSignal::ForceKill || targets.len() > 1 || includes_system {
            self.pending_kill = Some(PendingKill {
                targets,
                signal,
                includes_system,
            });
        } else {
            self.execute_kill(&targets, signal, scanner);
        }
    }

    pub fn confirm_pending_kill(&mut self, scanner: &mut dyn PortScanner) {
        if let Some(pending) = self.pending_kill.take() {
            self.execute_kill(&pending.targets, pending.signal, scanner);
        }
    }

    pub fn cancel_pending_kill(&mut self) {
        self.pending_kill = None;
    }

    /// Request restarting the currently highlighted developer process (with confirmation).
    pub fn request_restart(&mut self) {
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };

        if !entry.is_restartable() {
            self.set_status(
                format!(
                    "Cannot restart {} (PID {}): system, container, or missing cwd/command",
                    entry.process_name, entry.pid
                ),
                true,
            );
            return;
        }

        self.pending_restart = Some(entry);
    }

    pub fn confirm_pending_restart(&mut self, scanner: &mut dyn PortScanner) {
        let Some(entry) = self.pending_restart.take() else {
            return;
        };

        match scanner.restart_process(&entry) {
            Ok(new_pid) => {
                self.set_status(
                    format!(
                        "Restarted {} (old PID {} -> new PID {})",
                        entry.display_project(),
                        entry.pid,
                        new_pid
                    ),
                    false,
                );
                self.refresh(scanner);
            }
            Err(err) => {
                self.set_status(format!("Restart failed: {err}"), true);
            }
        }
    }

    pub fn cancel_pending_restart(&mut self) {
        self.pending_restart = None;
    }

    fn execute_kill(
        &mut self,
        targets: &[PortEntry],
        signal: KillSignal,
        scanner: &mut dyn PortScanner,
    ) {
        // Deduplicate PIDs so a process listening on multiple selected ports is signaled once.
        let mut seen_pids = HashSet::new();
        let mut ok_count = 0usize;
        let mut errors: Vec<String> = Vec::new();

        for target in targets {
            if !seen_pids.insert(target.pid) {
                continue;
            }
            match scanner.kill_process(target.pid, signal) {
                Ok(()) => ok_count += 1,
                Err(err) => errors.push(err.to_string()),
            }
        }

        self.marked.clear();

        if errors.is_empty() {
            if ok_count == 1 {
                let t = &targets[0];
                self.set_status(
                    format!(
                        "Sent {} to {} (PID {}) on port {}",
                        signal.name(),
                        t.process_name,
                        t.pid,
                        t.port
                    ),
                    false,
                );
            } else {
                self.set_status(
                    format!("Sent {} to {ok_count} processes", signal.name()),
                    false,
                );
            }
        } else if ok_count > 0 {
            self.set_status(
                format!(
                    "Signaled {ok_count} process(es), {} failed: {}",
                    errors.len(),
                    errors[0]
                ),
                true,
            );
        } else {
            self.set_status(errors[0].clone(), true);
        }

        // Brief refresh to reflect exited processes
        self.refresh(scanner);
    }

    pub fn set_status(&mut self, text: String, is_error: bool) {
        self.status = Some(StatusMessage {
            text,
            is_error,
            created_at: Instant::now(),
        });
    }

    pub fn clear_expired_status(&mut self) {
        if let Some(ref status) = self.status {
            if status.created_at.elapsed() > Duration::from_secs(5) {
                self.status = None;
            }
        }
    }
}

fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let candidates: &[(&str, &[&str])] = &[("pbcopy", &[])];

    #[cfg(target_os = "linux")]
    let candidates: &[(&str, &[&str])] = &[
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];

    #[cfg(target_os = "windows")]
    let candidates: &[(&str, &[&str])] = &[("clip", &[])];

    let mut last_err =
        std::io::Error::new(std::io::ErrorKind::NotFound, "No clipboard utility found");

    for (cmd, args) in candidates {
        match Command::new(cmd)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(text.as_bytes())?;
                }
                let status = child.wait()?;
                if status.success() {
                    return Ok(());
                }
                last_err = std::io::Error::other(format!("{cmd} exited with {status}"));
            }
            Err(err) => last_err = err,
        }
    }

    Err(last_err)
}
