mod app;
mod key_dialog;
mod paste;
mod recorder;
mod shortcut;
mod tray;
mod web_dialog;
mod window;

use std::cell::OnceCell;
use std::io::{self, IsTerminal};
use std::process::ExitCode;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib};

use self::app::{Command, Controller};
use crate::web::{self, Login};

const APP_ID: &str = "dev.dictator.Dictator";
const USAGE: &str = "usage: dictator [tray|dictate]";

pub fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("tray") if gtk4::init().is_err() => return headless(),
        None | Some("tray" | "dictate") => {}
        Some("-h" | "--help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n{USAGE}");
            return ExitCode::from(2);
        }
    }
    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let controller: Rc<OnceCell<Rc<Controller>>> = Rc::default();
    app.connect_command_line(move |app, line| {
        let controller = controller.get_or_init(|| Controller::new(app));
        let command = line.arguments().get(1).map(|arg| arg.to_string_lossy().into_owned());
        match command.as_deref() {
            None => controller.handle(Command::ShowWindow(None)),
            Some("dictate") => controller.handle(Command::Dictate),
            _ => {}
        }
        glib::ExitCode::SUCCESS
    });
    if app.run() == glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Without a display there is only the web interface.
fn headless() -> ExitCode {
    let started = web::start(|_| {}).and_then(|server| Ok((server, Login::load()?)));
    let (server, login) = match started {
        Ok(started) => started,
        Err(e) => {
            eprintln!("dictator: web: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("Dictator běží bez displeje, jen na webu: {}", web::url());
    if io::stdout().is_terminal() {
        println!("Jméno: {}\nHeslo: {}", login.name, login.password);
    } else {
        println!("Jméno a heslo: {}", Login::path().display());
    }
    let _ = server.join();
    ExitCode::FAILURE
}
