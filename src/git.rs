use chrono::Utc;
use git2::{BranchType, Repository};
use std::collections::HashSet;

use crate::branch::{Branch, BranchKind, Group};

const STALE_THRESHOLD_DAYS: u64 = 90;

/// Open the repository at the current directory (or any parent).
pub fn open_repo() -> Result<Repository, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("Cannot get cwd: {e}"))?;
    Repository::discover(&cwd).map_err(|e| format!("Not a git repository: {e}"))
}

/// Fetch all remotes with prune via git CLI (handles SSH auth properly).
pub fn fetch_and_prune(repo: &Repository) -> Result<(), String> {
    let workdir = repo
        .workdir()
        .ok_or("Bare repository not supported")?;

    let output = std::process::Command::new("git")
        .args(["fetch", "--all", "--prune", "--quiet"])
        .current_dir(workdir)
        .output()
        .map_err(|e| format!("Failed to run git fetch: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git fetch failed: {stderr}"));
    }
    Ok(())
}

/// Find the main branch OID (tries main, then master).
fn find_main_oid(repo: &Repository) -> Result<git2::Oid, String> {
    for name in &["main", "master"] {
        if let Ok(branch) = repo.find_branch(name, BranchType::Local) {
            if let Some(oid) = branch.get().target() {
                return Ok(oid);
            }
        }
    }
    Err("No main or master branch found".to_string())
}

/// Collect all branches, classify them, compute ahead/behind.
pub fn list_branches(repo: &Repository) -> Result<Vec<Branch>, String> {
    let main_oid = find_main_oid(repo)?;
    let head = repo.head().ok().and_then(|h| h.shorthand().map(String::from));
    let now = Utc::now().timestamp() as u64;

    // Collect remote branch names to detect "gone" locals.
    let remote_refs: HashSet<String> = repo
        .branches(Some(BranchType::Remote))
        .map_err(|e| e.to_string())?
        .filter_map(|b| b.ok())
        .filter_map(|(b, _)| b.name().ok().flatten().map(String::from))
        .collect();

    let mut branches = Vec::new();

    // --- Local branches ---
    for entry in repo.branches(Some(BranchType::Local)).map_err(|e| e.to_string())? {
        let (branch, _) = entry.map_err(|e| e.to_string())?;
        let name = match branch.name().ok().flatten() {
            Some(n) => n.to_string(),
            None => continue,
        };

        // Skip main/master branches entirely.
        if name == "main" || name == "master" {
            continue;
        }

        let is_head = head.as_deref() == Some(&name);

        let tip = match branch.get().target() {
            Some(oid) => oid,
            None => continue,
        };

        // Ahead/behind relative to main.
        let (ahead, behind) = if tip == main_oid {
            (0, 0)
        } else {
            repo.graph_ahead_behind(tip, main_oid).unwrap_or((0, 0))
        };

        // Last commit time.
        let last_commit_days = repo
            .find_commit(tip)
            .ok()
            .map(|c| {
                let commit_time = c.time().seconds() as u64;
                (now.saturating_sub(commit_time)) / 86400
            })
            .unwrap_or(0);

        // Classify: Gone > Merged > Stale > Orphan > Active
        let group = classify_local(
            &branch,
            &remote_refs,
            tip,
            main_oid,
            last_commit_days,
            repo,
        );

        branches.push(Branch {
            name,
            kind: BranchKind::Local,
            group,
            ahead,
            behind,
            last_commit_days,
            is_head,
        });
    }

    // --- Remote branches ---
    for entry in repo.branches(Some(BranchType::Remote)).map_err(|e| e.to_string())? {
        let (branch, _) = entry.map_err(|e| e.to_string())?;
        let name = match branch.name().ok().flatten() {
            Some(n) => n.to_string(),
            None => continue,
        };

        // Skip HEAD pointers and main/master branches.
        if name.ends_with("/HEAD") || name.ends_with("/main") || name.ends_with("/master") {
            continue;
        }

        let tip = match branch.get().target() {
            Some(oid) => oid,
            None => continue,
        };

        let (ahead, behind) = if tip == main_oid {
            (0, 0)
        } else {
            repo.graph_ahead_behind(tip, main_oid).unwrap_or((0, 0))
        };

        let last_commit_days = repo
            .find_commit(tip)
            .ok()
            .map(|c| {
                let commit_time = c.time().seconds() as u64;
                (now.saturating_sub(commit_time)) / 86400
            })
            .unwrap_or(0);

        let group = classify_remote(tip, main_oid, last_commit_days, repo);

        branches.push(Branch {
            name,
            kind: BranchKind::Remote,
            group,
            ahead,
            behind,
            last_commit_days,
            is_head: false,
        });
    }

    // Sort by group priority, then name.
    branches.sort_by(|a, b| a.group.cmp(&b.group).then(a.name.cmp(&b.name)));

    Ok(branches)
}

fn classify_local(
    branch: &git2::Branch,
    _remote_refs: &HashSet<String>,
    tip: git2::Oid,
    main_oid: git2::Oid,
    last_commit_days: u64,
    repo: &Repository,
) -> Group {
    // Gone: has upstream config but the remote ref no longer exists.
    let has_upstream = branch.upstream().is_ok();
    if !has_upstream {
        // Check if the branch ever had an upstream by looking at config.
        let name = branch.name().ok().flatten().unwrap_or("");
        let config_key = format!("branch.{name}.remote");
        let had_remote = repo
            .config()
            .ok()
            .and_then(|c| c.get_string(&config_key).ok())
            .is_some();
        if had_remote {
            return Group::Gone;
        }
    } else {
        // Upstream exists in config; check if the remote ref is still there.
        // If upstream() succeeded, the ref still exists — not gone.
    }

    // Merged: branch tip is ancestor of main (or same commit).
    if tip == main_oid {
        return Group::Merged;
    }
    if repo.graph_descendant_of(main_oid, tip).unwrap_or(false) {
        return Group::Merged;
    }

    // Stale: no recent commits.
    if last_commit_days > STALE_THRESHOLD_DAYS {
        return Group::Stale;
    }

    // Orphan: local without any upstream.
    if !has_upstream {
        let name = branch.name().ok().flatten().unwrap_or("");
        let config_key = format!("branch.{name}.remote");
        let had_remote = repo
            .config()
            .ok()
            .and_then(|c| c.get_string(&config_key).ok())
            .is_some();
        if !had_remote {
            return Group::Orphan;
        }
    }

    Group::Active
}

fn classify_remote(
    tip: git2::Oid,
    main_oid: git2::Oid,
    last_commit_days: u64,
    repo: &Repository,
) -> Group {
    // Merged into main.
    if tip == main_oid || repo.graph_descendant_of(main_oid, tip).unwrap_or(false) {
        return Group::Merged;
    }

    if last_commit_days > STALE_THRESHOLD_DAYS {
        return Group::Stale;
    }

    Group::Active
}

/// Delete a local branch by name. Uses force delete (-D).
pub fn delete_local_branch(repo: &Repository, name: &str) -> Result<(), String> {
    let mut branch = repo
        .find_branch(name, BranchType::Local)
        .map_err(|e| format!("Branch '{name}' not found: {e}"))?;
    branch
        .delete()
        .map_err(|e| format!("Failed to delete '{name}': {e}"))
}

/// Delete a remote branch (git push origin --delete <branch>).
/// We shell out for this because git2 doesn't make this straightforward.
pub fn delete_remote_branch(name: &str) -> Result<(), String> {
    // name is like "origin/feature/foo" — split into remote and branch.
    let (remote, branch) = name
        .split_once('/')
        .ok_or_else(|| format!("Invalid remote branch name: {name}"))?;

    let status = std::process::Command::new("git")
        .args(["push", remote, "--delete", branch])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|e| format!("Failed to run git push: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err(format!("git push {remote} --delete {branch} failed"))
    }
}
