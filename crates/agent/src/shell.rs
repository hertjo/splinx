//! `!command` in the Agent panel: a shell command run in a pseudo-terminal, so programs that check
//! for a terminal keep their colours and progress bars. Output streams back as raw bytes (the
//! panel interprets the ANSI sequences); Stop kills the process.

use std::io::Read;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use portable_pty::{ChildKiller, CommandBuilder, NativePtySystem, PtySize, PtySystem};

use crate::Waker;

/// Bytes read from the terminal in one event, at most.
const CHUNK: usize = 16 * 1024;

/// What a running command reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    /// Bytes the command wrote (stdout and stderr together, as a terminal shows them).
    Output(Vec<u8>),
    /// It ended: its exit code (none when killed by a signal), or why it couldn't start.
    Exit(Result<Option<u32>, String>),
}

/// A command running in a pseudo-terminal.
pub struct ShellRun {
    pub events: Receiver<ShellEvent>,
    killer: Arc<Mutex<Option<Box<dyn ChildKiller + Send + Sync>>>>,
    /// What the user types goes here (the terminal's input).
    writer: Arc<Mutex<Option<Box<dyn std::io::Write + Send>>>>,
}

/// The shell commands run in: `$SHELL`, else `/bin/sh` (`cmd.exe` on Windows).
fn shell() -> (String, Vec<String>) {
    if cfg!(windows) {
        return ("cmd.exe".into(), vec!["/C".into()]);
    }
    let sh = std::env::var("SHELL").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "/bin/sh".into());
    (sh, vec!["-c".into()])
}

impl ShellRun {
    /// Run `command` in `cwd` with `env` added, in a terminal `cols` wide.
    pub fn start(command: &str, cwd: &str, env: &[(String, String)], cols: u16, waker: Waker) -> ShellRun {
        let (sh, mut args) = shell();
        args.push(command.to_string());
        Self::spawn(sh, args, cwd, env, cols, waker)
    }

    /// Run `program` with `args` itself (no shell) in `cwd` with `env` added, in a terminal `cols`
    /// wide (an agent's terminal sign-in).
    pub fn spawn(program: String, args: Vec<String>, cwd: &str, env: &[(String, String)], cols: u16, waker: Waker) -> ShellRun {
        let (tx, events) = std::sync::mpsc::channel();
        let killer: Arc<Mutex<Option<Box<dyn ChildKiller + Send + Sync>>>> = Arc::default();
        let writer: Arc<Mutex<Option<Box<dyn std::io::Write + Send>>>> = Arc::default();
        let run = ShellRun { events, killer: killer.clone(), writer: writer.clone() };
        let send = move |tx: &Sender<ShellEvent>, e: ShellEvent| {
            if tx.send(e).is_ok() {
                waker();
            }
        };
        let cwd = cwd.to_string();
        let env = env.to_vec();
        let spawned = std::thread::Builder::new().name("agent-shell".into()).spawn(move || {
            let result = (|| -> Result<Option<u32>, String> {
                let pty = NativePtySystem::default();
                let pair =
                    pty.openpty(PtySize { rows: 40, cols: cols.clamp(20, 400), pixel_width: 0, pixel_height: 0 }).map_err(|e| e.to_string())?;
                let mut cmd = CommandBuilder::new(program);
                cmd.args(args);
                cmd.cwd(&cwd);
                cmd.env("TERM", "xterm-256color");
                cmd.env("CLICOLOR_FORCE", "1");
                // No pager: nobody can page through it, and it would redraw the whole screen.
                cmd.env("PAGER", "cat");
                cmd.env("GIT_PAGER", "cat");
                for (k, v) in &env {
                    cmd.env(k, v);
                }
                let mut child = pair.slave.spawn_command(cmd).map_err(|e| format!("Could not start the command: {e}"))?;
                drop(pair.slave);
                if let Ok(mut k) = killer.lock() {
                    *k = Some(child.clone_killer());
                }
                if let (Ok(w), Ok(mut slot)) = (pair.master.take_writer(), writer.lock()) {
                    *slot = Some(w);
                }
                let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
                let mut buf = vec![0u8; CHUNK];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => send(&tx, ShellEvent::Output(buf.get(..n).unwrap_or_default().to_vec())),
                    }
                }
                let status = child.wait().map_err(|e| e.to_string())?;
                Ok(if status.signal().is_some() { None } else { Some(status.exit_code()) })
            })();
            send(&tx, ShellEvent::Exit(result));
        });
        if let Err(e) = spawned {
            // No thread: report it through a channel of its own.
            let (tx, events) = std::sync::mpsc::channel();
            let _ = tx.send(ShellEvent::Exit(Err(format!("Could not start a thread: {e}"))));
            return ShellRun { events, killer: Arc::default(), writer: Arc::default() };
        }
        run
    }

    /// Type `bytes` into the terminal (a code the user pastes, Enter as `\r`).
    pub fn write(&self, bytes: &[u8]) -> Result<(), String> {
        let mut slot = self.writer.lock().map_err(|_| "The terminal is gone".to_string())?;
        let w = slot.as_mut().ok_or("The command hasn't started yet")?;
        w.write_all(bytes).and_then(|_| w.flush()).map_err(|e| format!("Couldn't type into the command: {e}"))
    }

    /// Stop the command (kills its process).
    pub fn kill(&self) {
        if let Ok(mut k) = self.killer.lock()
            && let Some(k) = k.as_mut()
        {
            // Gone already: nothing to kill.
            let _ = k.kill();
        }
    }
}

impl Drop for ShellRun {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    fn collect(run: &ShellRun) -> (String, Result<Option<u32>, String>) {
        let mut out = vec![];
        loop {
            match run.events.recv_timeout(std::time::Duration::from_secs(20)) {
                Ok(ShellEvent::Output(b)) => out.extend(b),
                Ok(ShellEvent::Exit(r)) => return (String::from_utf8_lossy(&out).into_owned(), r),
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn a_command_runs_in_a_terminal_and_reports_its_exit() {
        let run = ShellRun::start("printf 'hi\\n'; [ -t 1 ] && echo tty; exit 3", "/tmp", &[], 80, Arc::new(|| {}));
        let (out, exit) = collect(&run);
        assert!(out.contains("hi") && out.contains("tty"), "{out:?}");
        assert_eq!(exit, Ok(Some(3)));
    }

    #[test]
    fn a_program_runs_without_a_shell_and_reads_what_is_typed() {
        let run =
            ShellRun::spawn("/bin/sh".into(), vec!["-c".into(), "printf 'code> '; read c; echo \"got $c\"".into()], "/tmp", &[], 80, Arc::new(|| {}));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while run.write(b"").is_err() {
            assert!(std::time::Instant::now() < deadline, "never started");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        run.write(b"abc123\r").unwrap();
        let (out, exit) = collect(&run);
        assert!(out.contains("got abc123"), "{out:?}");
        assert_eq!(exit, Ok(Some(0)));
    }

    #[test]
    fn kill_stops_a_command() {
        let run = ShellRun::start("sleep 30", "/tmp", &[], 80, Arc::new(|| {}));
        std::thread::sleep(std::time::Duration::from_millis(200));
        run.kill();
        let (_, exit) = collect(&run);
        assert_ne!(exit, Ok(Some(0)));
    }
}
