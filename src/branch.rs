use std::fmt;

/// Why a branch is a candidate for deletion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Gone,
    Merged,
    Stale,
    Orphan,
    Active,
}

impl Group {
    pub fn label(&self) -> &'static str {
        match self {
            Group::Gone => "Gone",
            Group::Merged => "Merged",
            Group::Stale => "Stale (>3 months)",
            Group::Orphan => "Orphan (no remote)",
            Group::Active => "Active",
        }
    }

    /// Whether branches in this group are selected by default.
    pub fn selected_by_default(&self) -> bool {
        matches!(self, Group::Gone | Group::Merged)
    }

    pub const ALL: [Group; 5] = [
        Group::Gone,
        Group::Merged,
        Group::Stale,
        Group::Orphan,
        Group::Active,
    ];
}

impl fmt::Display for Group {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchKind {
    Local,
    Remote,
}

impl fmt::Display for BranchKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BranchKind::Local => write!(f, "Local"),
            BranchKind::Remote => write!(f, "Remote"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Branch {
    pub name: String,
    pub kind: BranchKind,
    pub group: Group,
    pub ahead: usize,
    pub behind: usize,
    pub last_commit_days: u64,
    pub is_head: bool,
}

impl Branch {
    /// Human-readable age string.
    pub fn age_label(&self) -> String {
        let days = self.last_commit_days;
        if days == 0 {
            "today".to_string()
        } else if days == 1 {
            "1 day".to_string()
        } else if days < 30 {
            format!("{}d", days)
        } else if days < 365 {
            format!("{}mo", days / 30)
        } else {
            format!("{}y", days / 365)
        }
    }
}
