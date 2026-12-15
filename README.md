<p align="center"><img src="src-tauri/icons/128x128@2x.png" width="160" alt="Clawd, the Claude Code mascot"></p>

<h1 align="center">Claude Pet</h1>

<p align="center">Clawd, the little pixel mascot from the Claude Code banner, living on your desktop and keeping you company while Claude works.<br>
macOS · Windows · Linux. Built with Tauri (Rust) on the system webview: a fraction of an Electron app's memory, near-zero CPU when idle.</p>

---

## What it does

**It reacts to Claude**
- 💻 **Claude working** → Clawd types on a tiny pixel laptop, and a speech bubble with a blinking terminal cursor says what Claude is doing ("Editing main.rs", "Running a command").
- ✋ **Claude needs you** → it jumps and waves, and a card pops up next to it so you can answer without switching windows.
- 🎉 **Task done** → confetti, a happy dance and a soft chime.
- 😴 **Nothing going on** → after a few minutes it yawns and falls asleep (sooner late at night), breathing slowly with floating Zzz.
- Several Claude sessions at once are tracked together, and the menu shows how many are working.

**Answer Claude from the pet.** A small card styled like Claude Code's own terminal picker (`❯` rows, `[x]` checkboxes, keycaps) handles everything that normally waits in the terminal:
- **Questions** (`AskUserQuestion`): every option is clickable, multi-select works, and a "Type something" row takes your own answer.
- **Permission prompts**: see the command, diff or URL, then pick **Yes**, **Yes, don't ask again** or **No** (optionally saying what to do instead).
- **Plans** (`ExitPlanMode`): read the plan, then **Yes, auto-accept edits**, **Yes, ask per edit**, or **Keep planning** with feedback.
- Keyboard: number keys pick, Enter sends, Esc hands it back to the terminal. The card never steals focus while you're typing elsewhere.

**It's alive**
- Everything is pixel art, including the parachute, dumbbells, hearts, sparkles and Zzz.
- Breathes, blinks, and its eyes follow your cursor.
- Does random things on its own: yawns, stretches, jumping jacks, squats with dumbbells, spins, backflips, dances, sneezes, waves, looks around, walks along the bottom of the screen, and says little things.
- **Drag it anywhere.** Let go in mid-air and it opens a parachute and drifts down. Throw it and it tumbles, bounces off the screen edges, then pulls the chute.
- Click it for hearts, double-click for excitement, click four times for a spin. Rub the cursor over it to pet it (it purrs).
- Turn gravity off in the menu and it stays wherever you put it.

**Menu** (right-click the pet or use the tray icon): tricks, nap/wake, gravity, sounds, size (Small → Huge), start at login, connect/disconnect Claude Code, hide for 30 minutes.

## Install

Download the file for your system from [**Releases**](../../releases/latest):

| System | File |
|---|---|
| macOS (Apple Silicon / Intel) | `Claude.Pet_x.y.z_aarch64.dmg` / `_x64.dmg` |
| Windows | `.msi` or `-setup.exe` |
| Linux (any distro) | `.AppImage` (`chmod +x` it and run) |
| Debian / Ubuntu | `.deb` |
| Fedora / openSUSE | `.rpm` |

The builds are not code-signed yet. **macOS**: right-click the app → Open the first time. **Windows**: SmartScreen → More info → Run anyway.

Then **right-click the pet → Connect to Claude Code**. That's it.

## How it connects

"Connect to Claude Code" adds [hooks](https://docs.claude.com/en/docs/claude-code/hooks) to `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR/settings.json`). A backup is saved next to it first, your own hooks are kept, and **Disconnect** removes only the pet's entries. Each hook is a `curl` call to `127.0.0.1:47823`, so nothing leaves your machine, and curl already ships with macOS, Windows 10+, Linux and Git Bash.

- If the pet isn't running, the hooks fail silently in milliseconds and Claude Code behaves exactly as before.
- Permission prompts and questions wait in the pet's card for up to 10 minutes. Press **Answer in terminal** (or Esc) to get the normal terminal prompt back. If you press Esc in Claude Code instead, the card disappears.
- To answer everything in the terminal as usual and keep the pet just for fun, untick **Answer Claude prompts in the pet**.

This works everywhere Claude Code runs and reads `~/.claude/settings.json`: the CLI, the Code tab in the Claude desktop app, and the VS Code and JetBrains extensions. The claude.ai chat (web and desktop) has no hook system, so the pet can't see those chats.

## Platform notes

- **Linux**: works on X11 and on Wayland (GNOME, KDE, Hyprland, Sway…). On Wayland the pet runs through XWayland, because native Wayland doesn't let apps move their own windows, and walking and parachuting need that. If `GDK_BACKEND` is already set, it's respected. For the tray icon on GNOME, install the AppIndicator extension.
- **macOS**: the pet has no Dock icon. Use the menu-bar icon or right-click the pet.
- **Windows**: transparent and click-through. Only the pet itself catches the mouse.

## Build from source

You need [Rust](https://rustup.rs), Node 18+, and on Linux: `webkit2gtk-4.1`, `libappindicator3` (or `libayatana-appindicator3`) and `librsvg2` dev packages.

```bash
npm install
npm run dev      # run it
npm run build    # installers in src-tauri/target/release/bundle
cd src-tauri && cargo test
```

To tweak the look without building anything, open `src/pet.html` in a browser. It runs in a demo mode; try `api.emit('mood', {state: 'working', label: 'Editing'})` or `play('backflip')` in the console.

Layout: `src/` holds the pet and card (plain HTML/CSS/JS, SVG sprite). `src-tauri/src/` holds `main.rs` (windows, tray, menu), `server.rs` (the hook endpoint), `bridge.rs` (hook events → mood, answers → hook replies) and `hooks.rs` (editing settings.json safely).

## Releasing

Push a tag like `v0.1.1`. GitHub Actions builds macOS (arm64 + x64), Windows, and Linux (x64 + arm64) and attaches them to a release.

---

A fan-made project; not affiliated with or endorsed by Anthropic. Clawd and Claude are Anthropic's; the pixel art here is redrawn from the Claude Code terminal banner. Code is MIT licensed.
