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

Press `t` to switch between donuts, a table, and both. Press `b` or `d` to switch the bars or donuts to a solid style. Press `q`, `Esc`, or `Ctrl+C` to quit.

## What It Shows

- One donut or table row per drive, refreshed every two seconds. Small windows show a plain list instead.
- APFS volumes that share a container share free space, so they appear as one drive.
- System volumes, simulator images, and anything else macOS hides from Finder are left out, as are network shares.
- Free space excludes purgeable files, so Finder may report more.
