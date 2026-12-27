<p align="center">
  <img src="data/dev.dictator.Dictator.svg" width="96" alt="">
</p>

<h1 align="center">Dictator</h1>

<p align="center">
  Talk instead of typing. A small tray app for GNOME and macOS that records your voice, transcribes it with
  OpenAI and pastes the text wherever your cursor is.
</p>

```sh
curl -fsSL https://raw.githubusercontent.com/trehak1/dictator/main/install.sh | bash
```

<p align="center">
  <img src="assets/screenshot.png" width="560" alt="Dictator window: recording in progress above a list of recordings with their transcripts">
</p>

## Features

- **Hotkey dictation**: press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd> (<kbd>⌃</kbd><kbd>⌥</kbd><kbd>R</kbd> on
  a Mac), speak, press it again. The transcript is pasted into the focused window, terminals included.
- **Tray icon**: record, stop and transcribe, or discard from the top bar or the menu bar. The icon shows when it
  is recording or transcribing.
- **History**: every recording stays playable, with its transcript right below it, ready to copy or to
  transcribe again.
- **Web interface**: dictate from a browser on another computer or a phone, over HTTPS and behind a login. Without a
  desktop, on a server or a virtual machine, Dictator runs with the web interface alone.
- **Any language**: `gpt-transcribe` detects the language on its own, and diacritics survive the paste.
- **Small**: one Rust binary on GTK 4, or on AppKit on a Mac, that runs only while you are logged in.

## Install

### macOS

The one-liner at the top installs `Dictator.app` for Apple silicon and Intel into `/Applications` (into
`~/Applications` when you cannot write to `/Applications`) and starts it. Run it again to update. Dictator needs
macOS 13 or newer, lives in the menu bar and opens at login.

The first dictation asks for the microphone, the first paste for Accessibility in System Settings → Privacy &
Security, which pressing <kbd>⌘</kbd><kbd>V</kbd> in other apps needs. Without it Dictator only copies the
transcript. The app is signed ad hoc, not by Apple, so macOS asks for both again after an update.

The [zip](https://github.com/trehak1/dictator/releases/latest/download/Dictator-macos.zip) from the releases works
too, but a zip downloaded in a browser is quarantined: open the app once, then allow it in System Settings →
Privacy & Security → Open Anyway. To build the app yourself, run `macos/bundle.sh` on a Mac with Rust and the
Xcode Command Line Tools.

### Debian package

```sh
curl -fsSLo /tmp/dictator.deb https://github.com/trehak1/dictator/releases/latest/download/dictator_amd64.deb
sudo apt install /tmp/dictator.deb
```

For Ubuntu 24.04 and newer. The package also lets the logged-in user write to `/dev/uinput`, which the paste
needs. Start Dictator once from the app grid; from then on it starts with your session.

### From source

On Ubuntu the one-liner at the top installs the build dependencies with `apt` (asking for `sudo` only when
something is missing), installs Rust with rustup if yours is missing or older than 1.91, builds Dictator from
source in `~/.cache/dictator`, installs it into `~/.local`, adds it to the desktop and starts it. Run it again to
update, or run `./install.sh` from a clone.

The paste needs write access to `/dev/uinput`. Without it Dictator only copies the transcript; grant it to the
logged-in user and log in again:

```sh
echo 'KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"' \
  | sudo tee /etc/udev/rules.d/60-dictator-uinput.rules
```

### First start

On GNOME Dictator binds <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>; change or remove it in Settings → Keyboard →
Custom Shortcuts and Dictator leaves it that way. On a Mac <kbd>⌃</kbd><kbd>⌥</kbd><kbd>R</kbd> is fixed.

Dictator asks for your [OpenAI API key](https://platform.openai.com/api-keys), checks it and stores it in
`~/.config/dictator/openai-api-key` (`~/Library/Application Support/Dictator/openai-api-key` on a Mac), readable
only by you. Without a stored key it uses `OPENAI_API_KEY` from the environment or from an
`export OPENAI_API_KEY=…` line in `~/.bashrc` (`~/.zshrc`, `~/.zprofile` or `~/.bash_profile` on a Mac).

Dictator is built and tested on Ubuntu 26.04 with GNOME 50 on Wayland. It needs the AppIndicator extension (on by
default in Ubuntu) and PipeWire.

### Without a desktop

When Dictator finds no display, it skips the tray and serves only the [web interface](#web-interface). The one-liner
at the top then installs it as a systemd user service that starts at boot. With the Debian package, turn the service
on yourself:

```sh
systemctl --user enable --now dictator
loginctl enable-linger
```

## Usage

| Action                                                         | What it does                                                  |
| -------------------------------------------------------------- | ------------------------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>R</kbd>, <kbd>⌃</kbd><kbd>⌥</kbd><kbd>R</kbd> | start recording; press again to stop, transcribe and paste |
| click the tray icon                                            | menu: record, stop and transcribe, discard, open window, API key, web interface, quit |
| double-click the tray icon (GNOME)                             | start or stop recording                                       |
| middle-click the tray icon (GNOME)                             | open the window                                               |
| key button in the window                                       | change or remove the API key                                  |

On GNOME `dictator` opens the window, `dictator tray` starts only the tray icon and `dictator dictate` is what the
hotkey runs. On a Mac opening Dictator again shows the window. The user interface is in Czech.

### Web interface

While Dictator runs, it also listens on `https://<your computer>:3428`. **Webové rozhraní…** in the tray menu shows
the address, the name and the password. The first start makes up a random password; change it in the settings on the
page. A browser stays logged in for a year, or until the login changes. Without a desktop the login is in
`~/.config/dictator/web-login.json`.

The page records with the microphone of the computer you open it on, puts the transcript into its clipboard and shows
the same history as the window. Browsers allow the microphone only over HTTPS, so Dictator makes its own certificate
and the browser warns about it on the first visit. To use another one, replace `web-cert.pem` and `web-key.pem` in
`~/.config/dictator/` and restart Dictator. On a Mac these files are in `~/Library/Application Support/Dictator/`.

## How it works

1. `pw-record` records 16 kHz mono FLAC into `~/.local/share/dictator/`; on a Mac AVFoundation records it into
   `~/Library/Application Support/Dictator/`. The web page records in the browser and uploads 16 kHz mono WAV.
2. The recording goes to OpenAI's `/v1/audio/transcriptions` with the `gpt-transcribe` model, and the
   transcript is saved next to it as a `.txt` file.
3. For hotkey dictation the text goes to both the clipboard and the primary selection, and a virtual uinput
   keyboard presses <kbd>Shift</kbd>+<kbd>Insert</kbd>, the one paste shortcut that works in GTK, Qt,
   Electron and browser apps as well as in terminals. On a Mac it goes to the clipboard and Dictator presses
   <kbd>⌘</kbd><kbd>V</kbd>.

## Uninstall

On a Mac quit Dictator from its menu and move `Dictator.app` to the Bin. Your key and recordings stay in
`~/Library/Application Support/Dictator/`.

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

Then remove the Dictator shortcut in Settings → Keyboard → Custom Shortcuts. If Dictator ran as a service, also run
`systemctl --user disable --now dictator` and delete `~/.config/systemd/user/dictator.service`. Your key and web login
stay in `~/.config/dictator/` and the recordings in `~/.local/share/dictator/`.

## License

Public domain, see [The Unlicense](LICENSE).
