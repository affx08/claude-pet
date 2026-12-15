<p align="center">
  <img src="docs/media/hero.gif" width="800" alt="Clawd parachutes onto a desktop taskbar, lands, and waves">
</p>

<h1 align="center">Claude Pet</h1>

<p align="center">
  Clawd, the pixel crab from the Claude Code banner, living on your desktop.<br>
  It types while Claude works, naps when nothing's going on, and lets you answer Claude's questions without switching windows.
</p>

<p align="center">
  <a href="https://github.com/affx08/claude-pet/releases/latest"><img src="https://img.shields.io/github/v/release/affx08/claude-pet?color=D97757&label=release" alt="Latest release"></a>
  <img src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-262624" alt="macOS, Windows and Linux">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/affx08/claude-pet?color=262624" alt="MIT license"></a>
</p>

## Install

On macOS, with Homebrew:

```bash
brew install --cask affx08/tap/claude-pet
```

On Windows, with Scoop:

```powershell
scoop bucket add claude-pet https://github.com/affx08/claude-pet
scoop install claude-pet
```

Or with plain PowerShell:

```powershell
irm https://raw.githubusercontent.com/affx08/claude-pet/main/install.ps1 | iex
```

On Linux (any distro), or on macOS without Homebrew:

```bash
curl -fsSL https://raw.githubusercontent.com/affx08/claude-pet/main/install.sh | sh
```

The script installs the `.deb` on Debian and Ubuntu and the `.rpm` on Fedora and openSUSE. Everywhere else, Arch and CachyOS included, it puts the AppImage in `~/.local/bin` and adds it to your app menu. Run the same line with `sh -s -- uninstall` on the end to remove it.

You can also download a file from the [latest release](https://github.com/affx08/claude-pet/releases/latest) yourself.

Once Clawd shows up, right-click it and pick **Connect to Claude Code**.

## What it does

### Works while Claude works

<img src="docs/media/working.gif" width="800" alt="Clawd types on a pixel laptop while the speech bubble shows Reading README.md, Editing main.rs and Running a command, then throws confetti">

When Claude starts on a task, Clawd pulls out a laptop, and its speech bubble shows each tool call as it happens, like the file Claude is reading or the command it's running. A step that runs longer than 20 seconds gets a timer. When the task finishes you get confetti and a short chime.

### Keeps track of every project

<img src="docs/media/projects.gif" width="800" alt="The bubble alternates between web and api, a click opens a list of all three projects, two of them start asking questions, and the card shows one tab per project">

Run Claude Code in as many projects as you like; one Clawd keeps an eye on all of them. While several are busy, the bubble takes turns showing each project's name and what it's doing, and each project keeps the same color everywhere. Click the bubble for the full list, with every project's current step and how long it's been at it. Long builds and test runs count as busy for up to 30 minutes, so they don't drop off the list.

If more than one project needs you at the same time, the card gets a tab for each, and you can answer them in whatever order you like. Clicking a project marked "needs you" in the list takes you straight to its question.

### Answers Claude for you

<img src="docs/media/prompt.gif" width="800" alt="Clawd jumps and asks for input; a card shows Claude's question with options, the cursor clicks SQLite, and Clawd says SQLite it is">

When Claude needs you, Clawd jumps up and a card opens beside it. The card is styled like Claude Code's own picker and covers everything the terminal would ask you:

- questions, with clickable options, multi-select, and a "Type something" row for your own answer
- permission prompts, where you see the exact command, diff or URL before answering yes, "yes, don't ask again", or no (optionally with a note telling Claude what to do instead)
- plans, which you can approve with edits auto-accepted, approve while reviewing each edit, or send back with feedback

<img src="docs/media/cards.png" width="800" alt="A permission card for npm run build and a plan card for adding a dark theme, side by side">

Number keys pick an option, Enter sends, and Esc hands the question back to the terminal. The card doesn't take focus when it opens, so it won't swallow whatever you're typing in another window.

### Has a life of its own

<img src="docs/media/tricks.gif" width="800" alt="Six Clawds doing tricks: yawning, jumping jacks, squats with dumbbells, a backflip, dancing and napping">

Clawd breathes, blinks, and watches your cursor. Every so often it does something on its own: a stretch, a yawn, jumping jacks, squats with tiny dumbbells, a backflip, a dance, a sneeze, or a walk along the bottom of the screen. After a few quiet minutes it falls asleep (sooner late at night) and wakes up when Claude gets busy again.

You can drag it anywhere. Let go in mid-air and it opens a parachute; throw it and it tumbles and bounces off the screen edges first. Click it for hearts, click four times fast for a spin, or rub the cursor back and forth over it to pet it. If you'd rather it stayed exactly where you put it, turn off gravity in the menu.

Right-click Clawd, or use the tray icon, for tricks, naps, gravity, sound, size, start at login, and connecting or disconnecting Claude Code.

To get it out of the way, right-click and choose Hide, then pick 15 minutes, 30 minutes, 1 hour, 2 hours, or until you bring it back. It reappears on its own when the time is up. To bring it back sooner, choose Show Clawd from the tray icon's menu (the system tray on Windows, the menu bar on macOS, the status area on Linux), click the tray icon, or open the app again. Questions from Claude still show up while it's hidden.

## How it connects

**Connect to Claude Code** adds [hooks](https://docs.claude.com/en/docs/claude-code/hooks) to `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR/settings.json` if you set that variable). It backs the file up first and leaves your own hooks alone, and **Disconnect** removes only the pet's entries. Each hook is a `curl` call to `127.0.0.1:47823`, so nothing leaves your machine. curl already ships with macOS, Windows 10 and later, Linux, and Git Bash.

If the pet isn't running, the hooks fail within milliseconds and Claude Code carries on as usual. A question waits in the card for up to 10 minutes, and if you press Esc in Claude Code the card closes. To answer everything in the terminal and keep Clawd only for company, untick **Answer Claude prompts in the pet**.

It works wherever Claude Code reads that settings file: the CLI, the Code tab in the Claude desktop app, and the VS Code and JetBrains extensions. Chats on claude.ai and in the desktop app's chat tab have no hooks, so Clawd can't see them.

## Platform notes

On Linux, Clawd runs under X11 and on Wayland desktops such as GNOME, KDE, Hyprland and Sway. On Wayland it goes through XWayland, because Wayland doesn't let an app move its own window and the parachute depends on that. A `GDK_BACKEND` you've set yourself is respected. GNOME needs the AppIndicator extension to show the tray icon. If Clawd ever shows up as a blank or black box (reported with some NVIDIA drivers), start it with `WEBKIT_DISABLE_DMABUF_RENDERER=1 claude-pet`.

On macOS it stays out of the Dock; use the menu bar icon or right-click Clawd. On Windows the window lets clicks through everywhere except on Clawd.

The builds aren't code-signed yet. Homebrew and the install scripts take care of that. If you install a downloaded file by hand on macOS, right-click the app and choose Open the first time. On Windows, when SmartScreen warns, click More info and then Run anyway.

## Build from source

You need [Rust](https://rustup.rs), Node 18 or newer, and on Linux the development packages for `webkit2gtk-4.1`, `libappindicator3` (or `libayatana-appindicator3`), and `librsvg2`.

```bash
npm install
npm run dev      # run it
npm run build    # installers land in src-tauri/target/release/bundle
cd src-tauri && cargo test
```

The pet and the card are plain HTML, CSS and SVG in `src/`. They also run in an ordinary browser in a demo mode, so you can work on the art without building the app: open `src/pet.html` and try `api.emit('mood', { state: 'working', label: 'Editing' })` or `play('backflip')` in the console. The Rust side is in `src-tauri/src/`. `main.rs` handles the windows, tray and menu; `server.rs` is the endpoint the hooks call; `bridge.rs` tracks each session and turns hook events into moods and card answers into hook replies; `hooks.rs` edits settings.json. The project list is `src/sessions.html`, and it shares `src/card.css` with the prompt card.

The clips on this page are recordings of the real pet and card. `docs/media/stage.html` scripts each scene, and `npm run media` records them with headless Chromium and ffmpeg, so they can be redone whenever the art changes.

To cut a release, push a tag like `v0.2.1`. GitHub Actions builds for macOS (Apple Silicon and Intel), Windows, and Linux (x64 and ARM), attaches everything to the release, and updates the Scoop manifest.

---

Claude Pet is a fan project and isn't made or endorsed by Anthropic. Clawd and Claude belong to Anthropic; the pixel art here is redrawn from the Claude Code terminal banner. The code is MIT licensed.
