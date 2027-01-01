# hdspace

Your hard drives, in HD: live donut charts and usage bars, right in the terminal.

## Requirements

- macOS
- Rust 1.88 or newer
- A terminal with 24-bit color

## Usage

Run it from the project folder:

```shell
cargo run --release
```

Install it as a command you can run from anywhere:

```shell
cargo install --path .
```

Press `t` to switch between donuts, a table, and both. Press `b` or `d` to change how the bars or donuts are drawn. Press `q`, `Esc`, or `Ctrl+C` to quit.

## Options

Start with donuts and the table together, both in the solid style:

```shell
hdspace --view both --bars solid --donuts solid
```

| Option | Key | Values |
| --- | --- | --- |
| `-t`, `--view` | `t` | `donuts` (default), `table`, `both` |
| `-b`, `--bars` | `b` | `hash` (default), `solid` |
| `-d`, `--donuts` | `d` | `dots` (default), `solid`, `smooth` |

The `smooth` donuts are images, so they need iTerm2 or WezTerm, outside of tmux. Other terminals show dots instead.

## What It Shows

- One donut or table row per drive, refreshed every two seconds. Small windows show a plain list instead.
- APFS volumes that share a container share free space, so they appear as one drive.
- System volumes, simulator images, and anything else macOS hides from Finder are left out, as are network shares.
- Free space excludes purgeable files, so Finder may report more.
