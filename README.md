# hdspace

Your hard drives, in HD: live donut charts and usage bars, right in the terminal.

![hdspace showing each drive as a donut chart](assets/screenshot.png)

## Requirements

- macOS
- A terminal with 24-bit color

## Install

Install hdspace with Homebrew, which builds it from source:

```shell
brew install thequietmind/tap/hdspace
```

## Usage

Start hdspace:

```shell
hdspace
```

Press `t` to switch between donuts, a table, and both. Press `b` or `d` to change how the bars or donuts are drawn. Press `q`, `Esc`, or `Ctrl+C` to quit.

## Options

Start with only the table, with `duf`-style bars:

```shell
hdspace --view table --bars hash
```

| Option | Key | Values |
| --- | --- | --- |
| `-t`, `--view` | `t` | `both` (default), `donuts`, `table` |
| `-b`, `--bars` | `b` | `solid` (default), `hash` |
| `-d`, `--donuts` | `d` | `smooth` (default), `dots`, `solid` |
| `--background` | | `black` (default), `terminal` (your terminal's own background) |

The `smooth` donuts are images, so they need iTerm2 or WezTerm, outside of tmux. Other terminals show dots instead.

## What It Shows

- One donut or table row per drive, refreshed every two seconds. Windows too small for both show only the table, and very small ones show a plain list.
- APFS volumes that share a container share free space, so they appear as one drive.
- System volumes, simulator images, and anything else macOS hides from Finder are left out, as are network shares.
- Free space excludes purgeable files, so Finder may report more.

## Build from Source

Building needs Rust 1.88 or newer. Run hdspace from the project folder:

```shell
cargo run --release
```

Install your own build as a command you can run from anywhere:

```shell
cargo install --path .
```

## License

[MIT](LICENSE)
