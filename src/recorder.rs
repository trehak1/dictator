use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub struct Recorder {
    child: Child,
    path: PathBuf,
}

impl Recorder {
    pub fn start(path: &Path) -> io::Result<Recorder> {
        let mut command = Command::new("pw-record");
        command
            .args(["--rate", "16000", "--channels", "1"])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        unsafe {
            command.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let child = command.spawn()?;
        Ok(Recorder {
            child,
            path: path.to_owned(),
        })
    }

    pub fn stop(mut self) -> io::Result<()> {
        if let Some(status) = self.child.try_wait()? {
            return Err(io::Error::other(format!("pw-record skončil předčasně ({status})")));
        }
        let pid = libc::pid_t::try_from(self.child.id()).map_err(io::Error::other)?;
        if unsafe { libc::kill(pid, libc::SIGINT) } != 0 {
            return Err(io::Error::last_os_error());
        }
        self.child.wait()?;
        Ok(())
    }

    pub fn discard(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.path);
    }
}
