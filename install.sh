#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")"
cargo build --release

app=dev.dictator.Dictator
bin="$HOME/.local/bin/dictator"
binding="<Control><Alt>r"

desktop_entry() {
  cat <<ENTRY
[Desktop Entry]
Type=Application
Name=Dictator
Comment=Nahrávání řeči a přepis na text
Exec=$bin$1
Icon=$app
Terminal=false
Categories=Utility;AudioVideo;
ENTRY
}

pkill -x dictator || true
install -Dm755 target/release/dictator "$bin"
install -Dm644 "data/$app.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/$app.svg"
mkdir -p "$HOME/.local/share/applications" "$HOME/.config/autostart"
desktop_entry "" > "$HOME/.local/share/applications/$app.desktop"
desktop_entry " tray" > "$HOME/.config/autostart/$app.desktop"

desktop_dir=$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")
if [[ -d $desktop_dir && $desktop_dir != "$HOME" ]]; then
  install -m755 "$HOME/.local/share/applications/$app.desktop" "$desktop_dir/$app.desktop"
  gio set "$desktop_dir/$app.desktop" metadata::trusted true
fi

keys=org.gnome.settings-daemon.plugins.media-keys
path=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dictator/
list=$(gsettings get "$keys" custom-keybindings)
if [[ $list != *"'$path'"* ]]; then
  if [[ $list == "@as []" || $list == "[]" ]]; then
    list="['$path']"
  else
    list="${list%]}, '$path']"
  fi
  gsettings set "$keys" custom-keybindings "$list"
fi
gsettings set "$keys.custom-keybinding:$path" name "Dictator"
gsettings set "$keys.custom-keybinding:$path" command "$bin dictate"
gsettings set "$keys.custom-keybinding:$path" binding "$binding"

setsid -f "$bin" tray >/dev/null 2>&1
echo "Dictator installed: $binding records, transcribes and pastes"
if [[ ! -w /dev/uinput ]]; then
  echo "warning: /dev/uinput is not writable, transcripts will only be copied; see README.md" >&2
fi
