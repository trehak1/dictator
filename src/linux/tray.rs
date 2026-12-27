use async_channel::Sender;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{MenuItem, ToolTip};

use super::app::Command;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,
    Recording,
    Transcribing,
}

pub struct Tray {
    pub state: TrayState,
    commands: Sender<Command>,
}

impl Tray {
    pub fn spawn(commands: Sender<Command>) -> Result<Handle<Tray>, ksni::Error> {
        Tray {
            state: TrayState::Idle,
            commands,
        }
        .assume_sni_available(true)
        .spawn()
    }

    fn send(&self, command: Command) {
        let _ = self.commands.try_send(command);
    }
}

fn item(label: &str, icon: &str, command: Command) -> MenuItem<Tray> {
    StandardItem {
        label: label.into(),
        icon_name: icon.into(),
        activate: Box::new(move |tray: &mut Tray| tray.send(command.clone())),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "dictator".into()
    }

    fn title(&self) -> String {
        "Dictator".into()
    }

    fn icon_name(&self) -> String {
        match self.state {
            TrayState::Idle => "audio-input-microphone-symbolic",
            TrayState::Recording => "media-record-symbolic",
            TrayState::Transcribing => "content-loading-symbolic",
        }
        .into()
    }

    fn tool_tip(&self) -> ToolTip {
        let title = match self.state {
            TrayState::Idle => "Dictator",
            TrayState::Recording => "Dictator: nahrávám",
            TrayState::Transcribing => "Dictator: přepisuji",
        };
        ToolTip {
            title: title.into(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::Toggle);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.send(Command::ShowWindow(ksni::current_xdg_activation_token()));
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items = if self.state == TrayState::Recording {
            vec![
                item("Stop a přepsat", "media-playback-stop-symbolic", Command::Stop),
                item("Zahodit", "edit-delete-symbolic", Command::Discard),
            ]
        } else {
            vec![item("Nahrávat", "media-record-symbolic", Command::Record)]
        };
        items.extend([
            MenuItem::Separator,
            item("Otevřít okno", "view-list-symbolic", Command::ShowWindow(None)),
            item("OpenAI API klíč…", "dialog-password-symbolic", Command::ApiKey(None)),
            item("Webové rozhraní…", "network-server-symbolic", Command::Web),
            item("Ukončit", "application-exit-symbolic", Command::Quit),
        ]);
        items
    }
}
