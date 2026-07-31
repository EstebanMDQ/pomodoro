# Pomodoro

A Pomodoro timer that lives in the macOS menu bar or the Linux system tray, and
logs every work and rest period to a monthly CSV file.

No window, no database. The tray icon is the whole interface, and the CSV is the
storage rather than an export of it.

## What it does

- Start a 25 minute work period or a 5 minute rest period from the tray menu.
- Pause, resume, or stop the current period.
- Name the current task at any time, running or not, via **Rename task…**. The
  name is sticky across periods and survives a restart.
- Every finished period is appended to `sessions-YYYY-MM.csv`, including ones
  stopped early, which are flagged `aborted`.
- On macOS the remaining time and task name appear next to the menu bar icon.

The tomato icon shows the state on its own - outline when idle, solid while
working, a crescent while resting, pause bars when paused - because many Linux
desktops render no text next to a tray icon.

## The log

`sessions-YYYY-MM.csv` lives in the platform application data directory:

| Platform | Location |
| --- | --- |
| macOS | `~/Library/Application Support/com.informalthinkers.pomodoro/` |
| Linux | `~/.local/share/com.informalthinkers.pomodoro/` |

Reach it from the tray with **Open this month's CSV** or **Reveal data folder**.

| Column | Meaning |
| --- | --- |
| `started_at` | RFC 3339, with the local UTC offset |
| `ended_at` | RFC 3339, with the local UTC offset |
| `kind` | `work` or `rest` |
| `name` | Task name, or `Work` / `Rest` when unnamed |
| `status` | `completed` or `aborted` |
| `duration_seconds` | Time actually spent running, excluding pauses |
| `paused_seconds` | Time spent paused |

Two things worth knowing about the numbers:

- **`duration_seconds` is the measure of work, not `ended_at - started_at`.** A
  pomodoro paused over lunch spans an hour of wall clock but is 25 minutes of
  work. `paused_seconds` accounts for the difference, so the columns reconcile.
- **Periods are filed by start time.** One that begins at 23:50 on the last day
  of a month is recorded in that month's file, so a past month's file is final.

Files are appended to and never rewritten, so editing one in a spreadsheet is
fine.

## Requirements

**macOS** works out of the box.

**Linux** needs a system tray, which is not a given:

```sh
# Debian / Ubuntu
sudo apt install libayatana-appindicator3-1
```

**GNOME ships no system tray.** Install the
[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)
shell extension, or the icon will not appear at all. KDE, XFCE, and Cinnamon
work without extra steps.

If the icon is missing, start the app with `--window` to get a window you can
quit from - without a tray icon and without that flag, the app has no visible
interface.

## Development

```sh
npm install
npm run tauri dev        # run it
npm run tauri build      # build a distributable bundle

cd src-tauri
cargo test               # no GUI needed
cargo clippy
```

Regenerate the tray icons after editing their geometry:

```sh
python3 scripts/gen_icons.py
```

See `CLAUDE.md` for the architecture and the constraints behind it, and
`openspec/` for the specifications.
