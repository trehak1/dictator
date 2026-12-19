<p align="center">
  <img src="data/dev.dictator.Dictator.svg" width="96" alt="">
</p>

<h1 align="center">Dictator</h1>

<p align="center">
  Talk instead of typing. A small GNOME tray app that records your voice, transcribes it with OpenAI
  and pastes the text wherever your cursor is.
</p>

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

## Requirements

- Ubuntu with GNOME on Wayland and the AppIndicator extension (on by default in Ubuntu); built and tested on
  Ubuntu 26.04 with GNOME 50
- PipeWire, for `pw-record`
- write access to `/dev/uinput`, for the virtual keyboard that presses the paste shortcut
- an OpenAI API key in `OPENAI_API_KEY`: in the environment, or as an `export OPENAI_API_KEY=…` line in
  `~/.bashrc`, which Dictator reads because apps started by GNOME never load it
- Rust 1.91 or newer

## Install

```sh
sudo apt install libgtk-4-dev libgtk-4-media-gstreamer
./install.sh
```

`install.sh` builds the release binary into `~/.local/bin/dictator`, adds Dictator to the app grid and the
desktop, starts it with your session, binds <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> and starts the tray app.

If `/dev/uinput` is not writable for you, Dictator only copies the transcript. Grant it to the logged-in user
and log in again:

```sh
echo 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' \
  | sudo tee /etc/udev/rules.d/60-dictator-uinput.rules
```

## Usage

| Action                                       | What it does                                                  |
| -------------------------------------------- | ------------------------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>  | start recording; press again to stop, transcribe and paste    |
| click the tray icon                          | menu: record, stop and transcribe, discard, open window, quit |
| double-click the tray icon                   | start or stop recording                                       |
| middle-click the tray icon                   | open the window                                               |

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

```sh
pkill -x dictator
rm ~/.local/bin/dictator \
  ~/.local/share/applications/dev.dictator.Dictator.desktop \
  ~/.local/share/icons/hicolor/scalable/apps/dev.dictator.Dictator.svg \
  ~/.config/autostart/dev.dictator.Dictator.desktop \
  "$(xdg-user-dir DESKTOP)/dev.dictator.Dictator.desktop"
```

Then remove the Dictator shortcut in Settings → Keyboard → Custom Shortcuts. Recordings stay in
`~/.local/share/dictator/`.
