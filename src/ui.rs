use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
    Frame,
};

use crate::app::{App, ListItem, Panel, Screen};
use crate::branch::{BranchKind, Group};

const CYAN: Color = Color::Cyan;
const GREEN: Color = Color::Green;
const RED: Color = Color::Red;
const YELLOW: Color = Color::Yellow;
const DIM: Color = Color::DarkGray;
const WHITE: Color = Color::White;
const MAGENTA: Color = Color::Magenta;

pub fn draw(frame: &mut Frame, app: &App) {
    match app.screen {
        Screen::Select => draw_select(frame, app),
        Screen::Confirm => draw_confirm(frame, app),
        Screen::Results => draw_results(frame, app),
    }
}

fn draw_select(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Overall layout: header + body + footer.
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Min(0),   // body
            Constraint::Length(3), // footer
        ])
        .split(area);

    draw_header(frame, layout[0], app);
    draw_panels(frame, layout[1], app);
    draw_footer(frame, layout[2]);
}

fn draw_header(frame: &mut Frame, area: Rect, app: &App) {
    let selected = app.selected_count();
    let title = Line::from(vec![
        Span::styled(" Git Cleanup ", Style::default().fg(CYAN).add_modifier(Modifier::BOLD)),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("{selected} selected"),
            Style::default().fg(if selected > 0 { GREEN } else { DIM }),
        ),
    ]);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(DIM))
        .title(title);
    frame.render_widget(block, area);
}

fn draw_panels(frame: &mut Frame, area: Rect, app: &App) {
    let panels = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    draw_branch_panel(frame, panels[0], app, Panel::Local);
    draw_branch_panel(frame, panels[1], app, Panel::Remote);
}

fn draw_branch_panel(frame: &mut Frame, area: Rect, app: &App, panel: Panel) {
    let is_active = app.panel == panel;
    let label = match panel {
        Panel::Local => " Local ",
        Panel::Remote => " Remote ",
    };

    let border_color = if is_active { CYAN } else { DIM };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            label,
            Style::default()
                .fg(if is_active { CYAN } else { WHITE })
                .add_modifier(if is_active { Modifier::BOLD } else { Modifier::empty() }),
        ));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let items = match panel {
        Panel::Local => &app.local_items,
        Panel::Remote => &app.remote_items,
    };
    let cursor = match panel {
        Panel::Local => app.local_cursor,
        Panel::Remote => app.remote_cursor,
    };

    // Name column width: panel width minus prefix (6) minus ahead/behind (10) minus age (6) minus padding (2).
    let name_width = (inner.width as usize).saturating_sub(24).max(10);

    if items.is_empty() {
        let msg = Paragraph::new(Line::from(Span::styled(
            "  No branches",
            Style::default().fg(DIM),
        )));
        frame.render_widget(msg, inner);
        return;
    }

    // Calculate scroll offset to keep cursor visible.
    let visible_height = inner.height as usize;
    let scroll_offset = if cursor >= visible_height {
        cursor - visible_height + 1
    } else {
        0
    };

    let lines: Vec<Line> = items
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(visible_height)
        .map(|(i, item)| render_item(app, item, i == cursor && is_active, name_width))
        .collect();

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_item(app: &App, item: &ListItem, is_cursor: bool, name_width: usize) -> Line<'static> {
    match item {
        ListItem::GroupHeader {
            group,
            expanded,
            count,
        } => {
            let arrow = if *expanded { "▾" } else { "▸" };
            let group_color = group_color(*group);

            // Count selected in this group.
            let label = format!("{arrow} {} ({count})", group.label());

            let style = Style::default()
                .fg(group_color)
                .add_modifier(Modifier::BOLD);

            let bg = if is_cursor {
                Style::default().bg(Color::DarkGray)
            } else {
                Style::default()
            };

            Line::styled(format!(" {label}"), style.patch(bg))
        }
        ListItem::BranchEntry { index } => {
            let branch = &app.branches[*index];
            let selected = app.selected[*index];

            let checkbox = if branch.is_head {
                Span::styled(" * ", Style::default().fg(GREEN).add_modifier(Modifier::BOLD))
            } else if branch.group == Group::Active {
                Span::styled("   ", Style::default())
            } else if selected {
                Span::styled(" ✓ ", Style::default().fg(GREEN))
            } else {
                Span::styled(" ○ ", Style::default().fg(DIM))
            };

            let name_style = if is_cursor {
                Style::default().fg(WHITE).bg(Color::DarkGray)
            } else if branch.is_head {
                Style::default().fg(GREEN).add_modifier(Modifier::BOLD)
            } else if selected {
                Style::default().fg(WHITE)
            } else {
                Style::default().fg(DIM)
            };

            // Build the ahead/behind and age info.
            let ahead_behind = format!("+{:<3} -{:<3}", branch.ahead, branch.behind);
            let age = branch.age_label();

            let mut spans = vec![
                Span::raw("   "),
                checkbox,
                Span::styled(
                    format!("{:<width$}", truncate(&branch.name, name_width), width = name_width),
                    name_style,
                ),
                Span::styled(
                    format!(" {ahead_behind}"),
                    Style::default().fg(
                        if branch.ahead > 0 { GREEN } else { DIM }
                    ),
                ),
                Span::styled(format!("  {age:>4}"), Style::default().fg(DIM)),
            ];

            if is_cursor {
                // Highlight the whole line subtly.
                for span in &mut spans {
                    span.style = span.style.bg(Color::DarkGray);
                }
            }

            Line::from(spans)
        }
    }
}

fn group_color(group: Group) -> Color {
    match group {
        Group::Gone => RED,
        Group::Merged => GREEN,
        Group::Stale => YELLOW,
        Group::Orphan => MAGENTA,
        Group::Active => CYAN,
    }
}

fn draw_footer(frame: &mut Frame, area: Rect) {
    let keys = vec![
        ("↑↓", "navigate"),
        ("␣", "toggle"),
        ("Tab", "toggle group"),
        ("←→", "panel"),
        ("⏎", "delete"),
        ("q", "quit"),
    ];

    let spans: Vec<Span> = keys
        .into_iter()
        .flat_map(|(key, desc)| {
            vec![
                Span::styled(format!(" {key} "), Style::default().fg(CYAN).add_modifier(Modifier::BOLD)),
                Span::styled(format!("{desc}  "), Style::default().fg(DIM)),
            ]
        })
        .collect();

    let line = Line::from(spans);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(DIM));
    let paragraph = Paragraph::new(line).block(block);
    frame.render_widget(paragraph, area);
}

fn draw_confirm(frame: &mut Frame, app: &App) {
    let area = frame.area();

    // Dim background.
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(DIM))
        .title(Span::styled(
            " Git Cleanup ",
            Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
        ));
    frame.render_widget(block, area);

    // Center a dialog.
    let selected = app.selected_branches();
    let dialog_height = (selected.len() + 6).min(area.height as usize) as u16;
    let dialog_width = 60.min(area.width.saturating_sub(4));
    let dialog = centered_rect(dialog_width, dialog_height, area);

    frame.render_widget(Clear, dialog);

    let border = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(RED))
        .title(Span::styled(
            format!(" Delete {} branch(es)? ", selected.len()),
            Style::default().fg(RED).add_modifier(Modifier::BOLD),
        ));

    let inner = border.inner(dialog);
    frame.render_widget(border, dialog);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::raw(""));

    for branch in &selected {
        let kind_label = match branch.kind {
            BranchKind::Local => "local",
            BranchKind::Remote => "remote",
        };
        lines.push(Line::from(vec![
            Span::styled("  ● ", Style::default().fg(RED)),
            Span::styled(branch.name.clone(), Style::default().fg(WHITE)),
            Span::styled(format!("  ({kind_label})"), Style::default().fg(DIM)),
        ]));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(vec![
        Span::styled("  y ", Style::default().fg(GREEN).add_modifier(Modifier::BOLD)),
        Span::styled("confirm  ", Style::default().fg(DIM)),
        Span::styled("  n ", Style::default().fg(RED).add_modifier(Modifier::BOLD)),
        Span::styled("cancel", Style::default().fg(DIM)),
    ]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn draw_results(frame: &mut Frame, app: &App) {
    let area = frame.area();

    let dialog_height = (app.results.len() + 6).min(area.height as usize) as u16;
    let dialog_width = 60.min(area.width.saturating_sub(4));
    let dialog = centered_rect(dialog_width, dialog_height, area);

    frame.render_widget(Clear, dialog);

    let succeeded = app.results.iter().filter(|(_, ok)| *ok).count();
    let failed = app.results.len() - succeeded;

    let title = if failed == 0 {
        Span::styled(
            format!(" ✓ {succeeded} deleted "),
            Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(" {succeeded} deleted / {failed} failed "),
            Style::default().fg(YELLOW).add_modifier(Modifier::BOLD),
        )
    };

    let border = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if failed == 0 { GREEN } else { YELLOW }))
        .title(title);

    let inner = border.inner(dialog);
    frame.render_widget(border, dialog);

    let mut lines: Vec<Line> = vec![Line::raw("")];
    for (name, ok) in &app.results {
        let (icon, color) = if *ok { ("✓", GREEN) } else { ("✖", RED) };
        lines.push(Line::from(vec![
            Span::styled(format!("  {icon} "), Style::default().fg(color)),
            Span::styled(name.clone(), Style::default().fg(WHITE)),
        ]));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "  Press any key to exit",
        Style::default().fg(DIM),
    )));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let x = area.x + (area.width.saturating_sub(width)) / 2;
    let y = area.y + (area.height.saturating_sub(height)) / 2;
    Rect::new(x, y, width.min(area.width), height.min(area.height))
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}…", &s[..max_len - 1])
    }
}
