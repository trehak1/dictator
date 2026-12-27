mod api_key;
mod paths;
mod store;
mod transcribe;
mod web;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
compile_error!("Dictator runs on Linux and macOS");

fn main() -> std::process::ExitCode {
    #[cfg(target_os = "linux")]
    return linux::main();
    #[cfg(target_os = "macos")]
    return mac::main();
}
