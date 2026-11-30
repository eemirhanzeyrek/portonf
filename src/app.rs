use std::collections::HashSet;
use std::time::{Duration, Instant};

use ratatui::widgets::TableState;

use crate::model::{CategoryFilter, KillSignal, PortEntry, PortKey};
use crate::platform::PortScanner;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    Normal,
    Search,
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
    pub marked: HashSet<PortKey>,
    pub show_system: bool,
    pub include_udp: bool,
    pub category_filter: CategoryFilter,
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
    pub fn new(show_system: bool, include_udp: bool) -> Self {
        Self {
            entries: Vec::new(),
            filtered_indices: Vec::new(),
            table_state: TableState::default(),
            marked: HashSet::new(),
            show_system,
            include_udp,
            category_filter: CategoryFilter::All,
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

    pub fn rebuild_filtered(&mut self, preserve_key: Option<PortKey>) {
        let query = self.search_query.trim().to_lowercase();

        self.filtered_indices = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                if entry.is_system && !self.show_system {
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
            self.entries.iter().filter(|e| e.is_system).count()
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
