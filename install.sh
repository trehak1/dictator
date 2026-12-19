#!/usr/bin/env bash
set -euo pipefail

repo=https://github.com/trehak1/dictator
app=dev.dictator.Dictator
bin="$HOME/.local/bin/dictator"
binding="<Control><Alt>r"
packages=(build-essential curl pipewire-bin libgtk-4-dev libgtk-4-media-gstreamer)

say() {
  if [[ -t 1 ]]; then
    printf '\033[1;31m●\033[0m %s\n' "$*"
  else
    printf '● %s\n' "$*"
  fi
}

packages_missing() {
  local plan
  plan=$(LC_ALL=C apt-get -s install "${packages[@]}" 2>&1) || return 0
  grep -q '^Inst ' <<<"$plan"
}

rust_is_recent() {
  local version
  version=$(rustc --version 2>/dev/null | cut -d' ' -f2) || return 1
  [[ -n $version ]] && printf '%s\n' 1.91 "$version" | sort -V -C
}

dependencies() {
  if ! command -v apt-get >/dev/null; then
    echo "Dictator installs on Ubuntu; elsewhere install GTK 4, its GStreamer media backend and Rust, then run install.sh from a clone" >&2
    exit 1
  fi
  if packages_missing; then
    say "Installing ${packages[*]}"
    sudo apt-get install -y "${packages[@]}"
  fi
  export PATH="$HOME/.cargo/bin:$PATH"
  if ! rust_is_recent; then
    say "Installing Rust"
    if command -v rustup >/dev/null; then
      rustup update stable
    else
      curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
    fi
  fi
}

download() {
  local cache="${XDG_CACHE_HOME:-$HOME/.cache}/dictator"
  say "Downloading Dictator"
  rm -rf "$cache/src"
  mkdir -p "$cache/src"
  curl -fsSL "$repo/archive/refs/heads/main.tar.gz" | tar -xz --strip-components=1 -C "$cache/src"
  export CARGO_TARGET_DIR="$cache/target"
  cd "$cache/src"
}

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

shortcut() {
  local keys=org.gnome.settings-daemon.plugins.media-keys
  local path=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dictator/
  local list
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
}

main() {
  dependencies
  local here
  here=$(dirname "${BASH_SOURCE[0]:-}")
  if [[ -n ${BASH_SOURCE[0]:-} && -f $here/data/$app.svg ]]; then
    cd "$here"
  else
    download
  fi

  say "Building, this takes a minute or two"
  cargo build --release --quiet

  say "Installing into ~/.local and binding Ctrl+Alt+R"
  pkill -x dictator || true
  install -Dm755 "${CARGO_TARGET_DIR:-target}/release/dictator" "$bin"
  install -Dm644 "data/$app.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/$app.svg"
  mkdir -p "$HOME/.local/share/applications" "$HOME/.config/autostart"
  desktop_entry "" > "$HOME/.local/share/applications/$app.desktop"
  desktop_entry " tray" > "$HOME/.config/autostart/$app.desktop"
  local desktop_dir
  desktop_dir=$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")
  if [[ -d $desktop_dir && $desktop_dir != "$HOME" ]]; then
    install -m755 "$HOME/.local/share/applications/$app.desktop" "$desktop_dir/$app.desktop"
    gio set "$desktop_dir/$app.desktop" metadata::trusted true
  fi
  shortcut
  setsid -f "$bin" tray >/dev/null 2>&1

  if [[ ! -w /dev/uinput ]]; then
    echo "warning: /dev/uinput is not writable, transcripts will only be copied; see $repo#install" >&2
  fi
  say "Dictator is ready: press Ctrl+Alt+R, talk, press it again and the text lands where your cursor is"
}

main "$@"
