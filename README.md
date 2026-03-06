# git-cleanup

A TUI tool to clean up stale git branches. Detects gone, merged, stale, and orphan branches and lets you delete them interactively.

![Rust](https://img.shields.io/badge/Rust-1.70%2B-orange)

## Install

### From source (recommended)

```bash
cargo install --path .
```

This installs the binary to `~/.cargo/bin/git-cleanup`.

### Manual

```bash
cargo build --release
sudo cp target/release/git-cleanup /usr/local/bin/git-cleanup
```

## Usage

### Default mode

Same behavior as a simple prune script: fetches remotes, finds branches whose remote tracking branch is gone, and deletes them after confirmation.

```bash
git-cleanup
```

Skip confirmation with `--yes`:

```bash
git-cleanup --yes
```

### Interactive mode

Full-screen TUI with branch selection, grouping, and ahead/behind info.

```bash
git-cleanup -i
```

#### Controls

| Key | Action |
|-----|--------|
| `j` / `k` or `Up` / `Down` | Navigate |
| `Space` | Toggle branch selection |
| `Tab` | Toggle all branches in a group |
| `h` / `l` or `Left` / `Right` | Switch between Local / Remote panels |
| `Enter` | Confirm deletion |
| `q` / `Esc` | Quit |

#### Branch groups

Branches are classified into groups (a branch appears in only one):

| Group | Meaning | Selected by default |
|-------|---------|:-------------------:|
| **Gone** | Remote tracking branch was deleted | Yes |
| **Merged** | Already merged into main/master | Yes |
| **Stale** | No commits in over 3 months | No |
| **Orphan** | Local branch never pushed to a remote | No |
| **Active** | Recent activity, not merged | No (not selectable) |

Each branch shows `+ahead -behind` relative to main and its age.

## Requirements

- Rust 1.70+
- Git CLI (used for fetch and remote branch deletion)
- A repository with a `main` or `master` branch

## License

MIT
