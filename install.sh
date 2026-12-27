#!/usr/bin/env bash
set -euo pipefail

repo=https://github.com/trehak1/dictator
app=dev.dictator.Dictator
bin="$HOME/.local/bin/dictator"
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

launcher() {
  sed "s|^Exec=dictator|Exec=\"$bin\"|" "data/$1"
}

install_service() {
  local units="$HOME/.config/systemd/user"
  mkdir -p "$units"
  sed "s|^ExecStart=/usr/bin/dictator|ExecStart=\"$bin\"|" data/dictator.service > "$units/dictator.service"
  systemctl --user daemon-reload
  systemctl --user enable --quiet dictator
  systemctl --user restart dictator
  loginctl enable-linger
  say "Dictator runs without a desktop at https://$(hostname -I | cut -d' ' -f1):3428, the login is in ~/.config/dictator/web-login.json"
}

install_mac() {
  local apps=/Applications
  [[ -w $apps ]] || apps="$HOME/Applications"
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  say "Downloading Dictator"
  curl -fsSL "$repo/releases/latest/download/Dictator-macos.zip" -o "$tmp/Dictator.zip"
  ditto -x -k "$tmp/Dictator.zip" "$tmp"

  if pgrep -x dictator >/dev/null; then
    osascript -e "tell application id \"$app\" to quit" >/dev/null 2>&1 || pkill -x dictator || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      pgrep -x dictator >/dev/null || break
      sleep 0.5
    done
  fi
  if [[ -d $apps/Dictator.app ]]; then
    # The new build has another signature, so permissions granted to the old one no longer apply.
    tccutil reset Accessibility "$app" >/dev/null 2>&1 || true
    tccutil reset Microphone "$app" >/dev/null 2>&1 || true
  fi

  say "Installing into $apps"
  mkdir -p "$apps"
  rm -rf "$apps/Dictator.app"
  mv "$tmp/Dictator.app" "$apps/"
  open "$apps/Dictator.app"
  say "Dictator is in the menu bar: press ⌃⌥R, talk, press it again and the text lands where your cursor is"
}

main() {
  if [[ $(uname -s) == Darwin ]]; then
    install_mac
    return
  fi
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

  say "Installing into ~/.local"
  pkill -x dictator || true
  install -Dm755 "${CARGO_TARGET_DIR:-target}/release/dictator" "$bin"
  if [[ -z ${DISPLAY:-}${WAYLAND_DISPLAY:-} ]]; then
    install_service
    return
  fi
  install -Dm644 "data/$app.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/$app.svg"
  mkdir -p "$HOME/.local/share/applications" "$HOME/.config/autostart"
  launcher "$app.desktop" > "$HOME/.local/share/applications/$app.desktop"
  launcher autostart.desktop > "$HOME/.config/autostart/$app.desktop"
  local desktop_dir
  desktop_dir=$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")
  if [[ -d $desktop_dir && $desktop_dir != "$HOME" ]]; then
    install -m755 "$HOME/.local/share/applications/$app.desktop" "$desktop_dir/$app.desktop"
    gio set "$desktop_dir/$app.desktop" metadata::trusted true
  fi
  setsid -f "$bin" tray >/dev/null 2>&1

  if [[ ! -w /dev/uinput ]]; then
    echo "warning: /dev/uinput is not writable, transcripts will only be copied; see $repo#install" >&2
  fi
  say "Dictator is ready: press Ctrl+Alt+R, talk, press it again and the text lands where your cursor is"
}

main "$@"
