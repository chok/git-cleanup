use crossterm::event::{self, Event, KeyCode, KeyModifiers};

use crate::app::{App, Screen};
use crate::branch::BranchKind;
use crate::git;

/// Poll for a key event and update app state. Returns true if a redraw is needed.
pub fn handle_events(app: &mut App, repo: &git2::Repository) -> std::io::Result<bool> {
    if !event::poll(std::time::Duration::from_millis(50))? {
        return Ok(false);
    }

    let Event::Key(key) = event::read()? else {
        return Ok(false);
    };

    // Ignore key release events (Windows compatibility).
    if key.kind != crossterm::event::KeyEventKind::Press {
        return Ok(false);
    }

    match app.screen {
        Screen::Select => handle_select(app, key.code, key.modifiers),
        Screen::Confirm => handle_confirm(app, key.code, repo),
        Screen::Results => {
            // Any key exits.
            app.should_quit = true;
        }
    }

    Ok(true)
}

fn handle_select(app: &mut App, code: KeyCode, modifiers: KeyModifiers) {
    match code {
        KeyCode::Char('q') | KeyCode::Esc => app.should_quit = true,
        KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => app.should_quit = true,

        KeyCode::Up | KeyCode::Char('k') => app.move_up(),
        KeyCode::Down | KeyCode::Char('j') => app.move_down(),

        KeyCode::Left | KeyCode::Char('h') => app.switch_panel(),
        KeyCode::Right | KeyCode::Char('l') => app.switch_panel(),

        KeyCode::Char(' ') => app.toggle_selection(),
        KeyCode::Tab => app.toggle_group(),

        KeyCode::Enter => app.enter_confirm(),

        _ => {}
    }
}

fn handle_confirm(app: &mut App, code: KeyCode, repo: &git2::Repository) {
    match code {
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            execute_deletions(app, repo);
            app.screen = Screen::Results;
        }
        _ => {
            app.cancel_confirm();
        }
    }
}

fn execute_deletions(app: &mut App, repo: &git2::Repository) {
    let selected: Vec<(String, BranchKind)> = app
        .branches
        .iter()
        .enumerate()
        .filter(|(i, _)| app.selected[*i])
        .map(|(_, b)| (b.name.clone(), b.kind))
        .collect();

    for (name, kind) in selected {
        let result = match kind {
            BranchKind::Local => git::delete_local_branch(repo, &name),
            BranchKind::Remote => git::delete_remote_branch(&name),
        };
        app.results.push((name, result.is_ok()));
    }
}
