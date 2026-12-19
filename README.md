<p align="center">
  <img src="data/dev.dictator.Dictator.svg" width="96" alt="">
</p>

<h1 align="center">Dictator</h1>

<p align="center">
  Talk instead of typing. A small GNOME tray app that records your voice, transcribes it with OpenAI
  and pastes the text wherever your cursor is.
</p>

```sh
curl -fsSL https://raw.githubusercontent.com/trehak1/dictator/main/install.sh | bash
```

<p align="center">
  <img src="assets/screenshot.png" width="560" alt="Dictator window: recording in progress above a list of recordings with their transcripts">
</p>

## Features

- **Hotkey dictation**: press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>, speak, press it again. The transcript
  is pasted into the focused window, terminals included.
- **Tray icon**: record, stop and transcribe, or discard from the top bar. The icon shows when it is recording
  or transcribing.
- **History**: every recording stays playable, with its transcript right below it, ready to copy or to
  transcribe again.
- **Any language**: `gpt-transcribe` detects the language on its own, and diacritics survive the paste.
- **Small**: one Rust binary on GTK 4 that runs only while you are logged in.

## Install

### Debian package

```sh
curl -fsSLo /tmp/dictator.deb https://github.com/trehak1/dictator/releases/latest/download/dictator_amd64.deb
sudo apt install /tmp/dictator.deb
```

For Ubuntu 24.04 and newer. The package also lets the logged-in user write to `/dev/uinput`, which the paste
needs. Start Dictator once from the app grid; from then on it starts with your session.

### From source

The one-liner at the top installs the build dependencies with `apt` (asking for `sudo` only when something is
missing), installs Rust with rustup if yours is missing or older than 1.91, builds Dictator from source in
`~/.cache/dictator`, installs it into `~/.local`, adds it to the desktop and starts it. Run it again to update,
or run `./install.sh` from a clone.

The paste needs write access to `/dev/uinput`. Without it Dictator only copies the transcript; grant it to the
logged-in user and log in again:

```sh
echo 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' \
  | sudo tee /etc/udev/rules.d/60-dictator-uinput.rules
```

### First start

Dictator binds <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>; change or remove it in Settings → Keyboard → Custom
Shortcuts and Dictator leaves it that way. It asks for your
[OpenAI API key](https://platform.openai.com/api-keys), checks it and stores it in
`~/.config/dictator/openai-api-key`, readable only by you. Without a stored key it uses `OPENAI_API_KEY` from the
environment or from an `export OPENAI_API_KEY=…` line in `~/.bashrc`.

Dictator is built and tested on Ubuntu 26.04 with GNOME 50 on Wayland. It needs the AppIndicator extension (on by
default in Ubuntu) and PipeWire.

## Usage

| Action                                       | What it does                                                  |
| -------------------------------------------- | ------------------------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>  | start recording; press again to stop, transcribe and paste    |
| click the tray icon                          | menu: record, stop and transcribe, discard, open window, API key, quit |
| double-click the tray icon                   | start or stop recording                                       |
| middle-click the tray icon                   | open the window                                               |
| key button in the window                     | change or remove the API key                                  |

`dictator` opens the window, `dictator tray` starts only the tray icon and `dictator dictate` is what the
hotkey runs. The user interface is in Czech.

## How it works

1. `pw-record` records 16 kHz mono FLAC into `~/.local/share/dictator/`.
2. The recording goes to OpenAI's `/v1/audio/transcriptions` with the `gpt-transcribe` model, and the
   transcript is saved next to it as a `.txt` file.
3. For hotkey dictation the text goes to both the clipboard and the primary selection, and a virtual uinput
   keyboard presses <kbd>Shift</kbd>+<kbd>Insert</kbd>, the one paste shortcut that works in GTK, Qt,
   Electron and browser apps as well as in terminals.

## Uninstall

The Debian package: `sudo apt remove dictator`. A source install:

```sh
pkill -x dictator
rm -rf ~/.local/bin/dictator \
  ~/.local/share/applications/dev.dictator.Dictator.desktop \
  ~/.local/share/icons/hicolor/scalable/apps/dev.dictator.Dictator.svg \
  ~/.config/autostart/dev.dictator.Dictator.desktop \
  "$(xdg-user-dir DESKTOP)/dev.dictator.Dictator.desktop" \
  ~/.cache/dictator
```

Then remove the Dictator shortcut in Settings → Keyboard → Custom Shortcuts. Your key stays in
`~/.config/dictator/` and the recordings in `~/.local/share/dictator/`.

## License

Public domain, see [The Unlicense](LICENSE).
