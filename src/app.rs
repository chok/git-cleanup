use crate::branch::{Branch, BranchKind, Group};
use std::collections::HashMap;

/// Which panel is focused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Local,
    Remote,
}

/// What the app is currently showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// Main selection screen.
    Select,
    /// Confirmation before deleting.
    Confirm,
    /// Results after deletion.
    Results,
}

/// An item in the list: either a group header or a branch.
#[derive(Debug, Clone)]
pub enum ListItem {
    GroupHeader {
        group: Group,
        expanded: bool,
        count: usize,
    },
    BranchEntry {
        index: usize, // index into App::branches
    },
}

pub struct App {
    pub branches: Vec<Branch>,
    pub selected: Vec<bool>,
    pub panel: Panel,
    pub screen: Screen,

    // Flat list of items per panel, rebuilt when toggling expand.
    pub local_items: Vec<ListItem>,
    pub remote_items: Vec<ListItem>,

    // Cursor position per panel.
    pub local_cursor: usize,
    pub remote_cursor: usize,

    // Group expanded state.
    pub local_expanded: HashMap<Group, bool>,
    pub remote_expanded: HashMap<Group, bool>,

    // Deletion results: (branch_name, success).
    pub results: Vec<(String, bool)>,

    pub should_quit: bool,
}

impl App {
    pub fn new(branches: Vec<Branch>) -> Self {
        // Pre-select branches in Gone and Merged groups.
        let selected: Vec<bool> = branches
            .iter()
            .map(|b| b.group.selected_by_default() && !b.is_head)
            .collect();

        // All groups start expanded.
        let mut local_expanded = HashMap::new();
        let mut remote_expanded = HashMap::new();
        for g in Group::ALL {
            local_expanded.insert(g, true);
            remote_expanded.insert(g, true);
        }

        let mut app = App {
            branches,
            selected,
            panel: Panel::Local,
            screen: Screen::Select,
            local_items: Vec::new(),
            remote_items: Vec::new(),
            local_cursor: 0,
            remote_cursor: 0,
            local_expanded,
            remote_expanded,
            results: Vec::new(),
            should_quit: false,
        };
        app.rebuild_items();
        app
    }

    /// Rebuild the flat item lists from branches + expanded state.
    pub fn rebuild_items(&mut self) {
        self.local_items = build_items(&self.branches, BranchKind::Local, &self.local_expanded);
        self.remote_items = build_items(&self.branches, BranchKind::Remote, &self.remote_expanded);

        // Clamp cursors.
        if self.local_cursor >= self.local_items.len() && !self.local_items.is_empty() {
            self.local_cursor = self.local_items.len() - 1;
        }
        if self.remote_cursor >= self.remote_items.len() && !self.remote_items.is_empty() {
            self.remote_cursor = self.remote_items.len() - 1;
        }
    }

    pub fn active_items(&self) -> &[ListItem] {
        match self.panel {
            Panel::Local => &self.local_items,
            Panel::Remote => &self.remote_items,
        }
    }

    pub fn cursor(&self) -> usize {
        match self.panel {
            Panel::Local => self.local_cursor,
            Panel::Remote => self.remote_cursor,
        }
    }

    pub fn cursor_mut(&mut self) -> &mut usize {
        match self.panel {
            Panel::Local => &mut self.local_cursor,
            Panel::Remote => &mut self.remote_cursor,
        }
    }

    pub fn move_up(&mut self) {
        let c = self.cursor_mut();
        if *c > 0 {
            *c -= 1;
        }
    }

    pub fn move_down(&mut self) {
        let len = self.active_items().len();
        let c = self.cursor_mut();
        if *c + 1 < len {
            *c += 1;
        }
    }

    pub fn switch_panel(&mut self) {
        self.panel = match self.panel {
            Panel::Local => Panel::Remote,
            Panel::Remote => Panel::Local,
        };
    }

    /// Toggle selection of the item under cursor.
    pub fn toggle_selection(&mut self) {
        let items = match self.panel {
            Panel::Local => &self.local_items,
            Panel::Remote => &self.remote_items,
        };
        let cursor = self.cursor();
        if cursor >= items.len() {
            return;
        }

        match &items[cursor] {
            ListItem::BranchEntry { index } => {
                // Don't allow selecting HEAD or Active branches.
                let branch = &self.branches[*index];
                if !branch.is_head && branch.group != Group::Active {
                    self.selected[*index] = !self.selected[*index];
                }
            }
            ListItem::GroupHeader { .. } => {
                // Toggle expand/collapse on space for headers.
                self.toggle_group_expand();
            }
        }
    }

    /// Toggle all branches in the group under cursor (tab key).
    pub fn toggle_group(&mut self) {
        let items = match self.panel {
            Panel::Local => &self.local_items,
            Panel::Remote => &self.remote_items,
        };
        let cursor = self.cursor();
        if cursor >= items.len() {
            return;
        }

        // Find which group the cursor is in.
        let group = match &items[cursor] {
            ListItem::GroupHeader { group, .. } => *group,
            ListItem::BranchEntry { index } => self.branches[*index].group,
        };

        if group == Group::Active {
            return;
        }

        let kind = match self.panel {
            Panel::Local => BranchKind::Local,
            Panel::Remote => BranchKind::Remote,
        };

        // Check if all in group are selected → deselect all, otherwise select all.
        let group_indices: Vec<usize> = self
            .branches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.group == group && b.kind == kind && !b.is_head)
            .map(|(i, _)| i)
            .collect();

        let all_selected = group_indices.iter().all(|&i| self.selected[i]);
        for i in group_indices {
            self.selected[i] = !all_selected;
        }
    }

    /// Toggle expand/collapse of the group header under cursor.
    pub fn toggle_group_expand(&mut self) {
        let items = match self.panel {
            Panel::Local => &self.local_items,
            Panel::Remote => &self.remote_items,
        };
        let cursor = self.cursor();
        if cursor >= items.len() {
            return;
        }

        if let ListItem::GroupHeader { group, .. } = &items[cursor] {
            let group = *group;
            let expanded = match self.panel {
                Panel::Local => self.local_expanded.get_mut(&group).unwrap(),
                Panel::Remote => self.remote_expanded.get_mut(&group).unwrap(),
            };
            *expanded = !*expanded;
            self.rebuild_items();
        }
    }

    /// Get all selected branches.
    pub fn selected_branches(&self) -> Vec<&Branch> {
        self.branches
            .iter()
            .enumerate()
            .filter(|(i, _)| self.selected[*i])
            .map(|(_, b)| b)
            .collect()
    }

    pub fn selected_count(&self) -> usize {
        self.selected.iter().filter(|&&s| s).count()
    }

    pub fn enter_confirm(&mut self) {
        if self.selected_count() > 0 {
            self.screen = Screen::Confirm;
        }
    }

    pub fn cancel_confirm(&mut self) {
        self.screen = Screen::Select;
    }
}

fn build_items(
    branches: &[Branch],
    kind: BranchKind,
    expanded: &HashMap<Group, bool>,
) -> Vec<ListItem> {
    let mut items = Vec::new();

    for group in Group::ALL {
        let group_branches: Vec<usize> = branches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == kind && b.group == group)
            .map(|(i, _)| i)
            .collect();

        if group_branches.is_empty() {
            continue;
        }

        let is_expanded = expanded.get(&group).copied().unwrap_or(true);

        items.push(ListItem::GroupHeader {
            group,
            expanded: is_expanded,
            count: group_branches.len(),
        });

        if is_expanded {
            for idx in group_branches {
                items.push(ListItem::BranchEntry { index: idx });
            }
        }
    }

    items
}
