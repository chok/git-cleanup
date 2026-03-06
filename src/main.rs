mod app;
mod branch;
mod event;
mod git;
mod ui;

use clap::Parser;
use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;

use crate::branch::{BranchKind, Group};

#[derive(Parser)]
#[command(name = "git-cleanup", about = "Clean up stale git branches")]
struct Cli {
    /// Launch interactive TUI mode.
    #[arg(short, long)]
    interactive: bool,

    /// Skip confirmation in default mode.
    #[arg(long)]
    yes: bool,
}

fn main() {
    let cli = Cli::parse();

    if cli.interactive {
        if let Err(e) = run_interactive() {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    } else {
        if let Err(e) = run_default(cli.yes) {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

// ──────────────────────────────────────────────
// Default mode: same behavior as the old bash script.
// ──────────────────────────────────────────────

fn run_default(auto_yes: bool) -> Result<(), String> {
    let repo = git::open_repo()?;

    println!();
    println!("\x1b[1m🧹 Git Branch Cleanup\x1b[0m");
    println!("\x1b[2m─────────────────────────────\x1b[0m");
    println!();

    print!("\x1b[36mℹ\x1b[0m  Fetching remotes...");
    git::fetch_and_prune(&repo)?;
    println!("\r\x1b[32m✔\x1b[0m  Remotes up to date.    ");
    println!();

    let branches = git::list_branches(&repo)?;
    let gone: Vec<&branch::Branch> = branches
        .iter()
        .filter(|b| b.group == Group::Gone && b.kind == BranchKind::Local)
        .collect();

    if gone.is_empty() {
        println!("\x1b[32m✔\x1b[0m  No stale branches. Everything is clean!");
        println!();
        return Ok(());
    }

    println!(
        "\x1b[33m⚠\x1b[0m  Found \x1b[1m{}\x1b[0m\x1b[33m stale branch(es):\x1b[0m",
        gone.len()
    );
    println!();
    for b in &gone {
        println!("    \x1b[31m●\x1b[0m  \x1b[1m{}\x1b[0m", b.name);
    }
    println!();

    if !auto_yes {
        eprint!("\x1b[33m?\x1b[0m  Delete all? \x1b[2m[y/N]\x1b[0m ");
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
        if !answer.trim().eq_ignore_ascii_case("y") {
            println!();
            println!("\x1b[36mℹ\x1b[0m  Aborted. No branches were deleted.");
            println!();
            return Ok(());
        }
        println!();
    }

    let mut deleted = 0;
    let mut failed = 0;
    for b in &gone {
        match git::delete_local_branch(&repo, &b.name) {
            Ok(_) => {
                println!("\x1b[32m✔\x1b[0m  Deleted \x1b[1m{}\x1b[0m", b.name);
                deleted += 1;
            }
            Err(e) => {
                println!("\x1b[31m✖\x1b[0m  Failed to delete \x1b[1m{}\x1b[0m: {e}", b.name);
                failed += 1;
            }
        }
    }

    println!();
    println!("\x1b[2m─────────────────────────────\x1b[0m");
    if failed == 0 {
        println!("  \x1b[32m✨ {deleted} branch(es) deleted.\x1b[0m");
    } else {
        println!("  \x1b[32m✔ {deleted} deleted\x1b[0m / \x1b[31m✖ {failed} failed\x1b[0m");
    }
    println!();

    Ok(())
}

// ──────────────────────────────────────────────
// Interactive TUI mode.
// ──────────────────────────────────────────────

fn run_interactive() -> Result<(), String> {
    let repo = git::open_repo()?;
    git::fetch_and_prune(&repo)?;
    let branches = git::list_branches(&repo)?;

    let mut app = app::App::new(branches);

    // Setup terminal.
    enable_raw_mode().map_err(|e| e.to_string())?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).map_err(|e| e.to_string())?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;

    // Main loop.
    let result = run_tui_loop(&mut terminal, &mut app, &repo);

    // Restore terminal.
    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
    terminal.show_cursor().ok();

    result
}

fn run_tui_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut app::App,
    repo: &git2::Repository,
) -> Result<(), String> {
    loop {
        terminal
            .draw(|frame| ui::draw(frame, app))
            .map_err(|e| e.to_string())?;

        if app.should_quit {
            break;
        }

        event::handle_events(app, repo).map_err(|e| e.to_string())?;
    }
    Ok(())
}
