# Installing MoonNotes for an AI agent

These instructions are for an AI coding agent (Claude Code, Codex or another)
that a user asked to "install the MoonNotes skill and CLI". Follow the steps in
order and use the section for the agent you are. Ask the user before changing
their shell profile.

MoonNotes is a local-first notes app. Its documents are files on the user's
computer, and the `moonnotes` command reads and writes them. The `moonnotes` skill
teaches you to use that command. Install both: the skill does nothing without
the command.

## 1. Find or install the `moonnotes` command

Check first:

```sh
moonnotes --version
```

If it prints `moonnotes <version>`, go to step 2. Otherwise the command ships
inside the MoonNotes app:

- **macOS:** the app is at `/Applications/MoonNotes.app`. Ask the user to open
  MoonNotes and click **Settings › Agent › Install Command**
  (设置 › Agent › 安装命令行工具; called Agent Connector / 连接 Agent in 0.2.0), or link it yourself (no administrator password needed):

  ```sh
  mkdir -p ~/.local/bin
  ln -sf /Applications/MoonNotes.app/Contents/MacOS/moonnotes ~/.local/bin/moonnotes
  ```

  If `~/.local/bin` is not on `PATH`, ask the user before adding
  `export PATH="$HOME/.local/bin:$PATH"` to `~/.zprofile` (or their shell's
  profile), and use `~/.local/bin/moonnotes` in the meantime.
- **Windows:** the installer puts `moonnotes` on the user's `PATH`; open a new
  terminal. It is also at `%LOCALAPPDATA%\Programs\MoonNotes\moonnotes.exe`.
- **Linux:** `moonnotes` is in the package's `bin/` folder, beside `moonnotes`.
  Link it into a folder on `PATH`, e.g. `ln -sf <package>/bin/moonnotes ~/.local/bin/moonnotes`.

If MoonNotes is not installed, its app has no `moonnotes` inside, or `moonnotes
--version` is below 0.2.0 (versions without 连接 Agent / Agent Connector in
Settings, which also lack commands the skill uses), tell the user to update to
the latest MoonNotes from https://github.com/zaorenn/moonnotes and open it once, then continue.

## 2. Install the skill

The skill lives in this repository at `skills/moonnotes/`. Install it with the
[skills](https://github.com/vercel-labs/skills) CLI (needs Node.js 22.20 or
later). The flags below install for the user (`-g`) without questions (`-y`);
without `-y` it stops to ask, and without `-g` it installs into the current
folder only. Cloning the repository takes up to a minute or two.

### Claude Code

```sh
npx skills add zaorenn/moonnotes -g -a claude-code -y
```

This puts the skill in `~/.claude/skills/moonnotes/`.

### Codex

```sh
npx skills add zaorenn/moonnotes -g -a codex -y
```

This puts the skill in `~/.agents/skills/moonnotes/`. (Codex's own skill
installer, putting it in `~/.codex/skills/moonnotes/`, works too, but
`npx skills update` then leaves it out.)

### Other agents

```sh
npx skills add zaorenn/moonnotes -g -y
```

Add `-a <agent>` for your agent if the skills CLI knows it
(`npx skills add --help` lists them). Without Node.js, copy the folder
`skills/moonnotes/` from this repository into your agent's skills folder.

## 3. Check

```sh
moonnotes --version
moonnotes ls
```

`moonnotes ls` lists the folders MoonNotes has open. If it says there are none,
the user can name the folder their notes are in and `moonnotes folders add PATH`
puts it in MoonNotes's sidebar. Then tell the user it is installed, and that a
new session picks up the skill.
