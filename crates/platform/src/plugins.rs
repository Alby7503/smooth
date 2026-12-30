//! Plugins as processes: what they print comes in line by line, and they end when we do.
use crate::util::thread;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Result, Seek, SeekFrom, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

/// The longest line, in bytes. Whoever writes more is ended.
const LINE: u64 = 256 << 10;
/// Between two lines, so that a chatty plugin cannot keep the bar busy. The rest waits in its pipe.
const PAUSE: Duration = Duration::from_millis(100);
/// Where its error output goes, next to `plugin.toml`; new with every start.
const ERRORS: &str = "errors.txt";
/// What we add to it begins like this, and there is an end to it.
const OURS: &str = "Smooth does not use ";
const MOST: usize = 50;

pub enum Event {
    Line(String),
    /// It is gone. The last it wrote to its error output, or why it did not start.
    End(String),
}

/// Dropping it ends the process and everything that one started.
pub struct Plugin {
    to: Sender<String>,
    errors: PathBuf,
    unused: Vec<String>,
    _job: Arc<OwnedHandle>,
}
impl Plugin {
    pub fn send(&self, line: String) {
        let _ = self.to.send(line);
    }
    /// Tells whoever writes it, once, that something it says is of no use here.
    pub fn unused(&mut self, what: String) {
        if self.unused.len() < MOST && !self.unused.contains(&what) {
            let _ = OpenOptions::new().append(true).open(&self.errors).and_then(|mut f| writeln!(f, "{OURS}{what}"));
            self.unused.push(what);
        }
    }
}

pub fn start(dir: PathBuf, command: Vec<String>, post: impl Fn(Event) + Send + 'static) -> Result<Plugin> {
    let (to, lines) = channel::<String>();
    let job = Arc::new(job()?);
    let (theirs, errors) = (job.clone(), dir.join(ERRORS));
    thread("plugin", move || {
        let (mut input, output) = match spawn(&dir, &command, theirs) {
            Ok(x) => x,
            Err(e) => return post(Event::End(e.to_string())),
        };
        // A plugin that never reads must not hold up anybody else.
        thread("plugin input", move || while lines.recv().is_ok_and(|l| input.write_all(l.as_bytes()).is_ok()) {});
        let mut output = BufReader::new(output);
        let mut b = vec![];
        while (&mut output).take(LINE).read_until(b'\n', &mut b).is_ok_and(|n| n > 0 && (n as u64) < LINE) {
            post(Event::Line(String::from_utf8_lossy(&b).into_owned()));
            b.clear();
            std::thread::sleep(PAUSE);
        }
        post(Event::End(last_words(&dir.join(ERRORS)).unwrap_or_default()));
    });
    Ok(Plugin { to, errors, unused: vec![], _job: job })
}

/// Holds the job until the process is in it. If nobody else wants it by then, that ends the process at once.
fn spawn(dir: &Path, command: &[String], job: Arc<OwnedHandle>) -> Result<(ChildStdin, ChildStdout)> {
    let (name, args) = command.split_first().ok_or(std::io::ErrorKind::InvalidInput)?;
    let own = dir.join(name);
    let errors = dir.join(ERRORS);
    let mut child = Command::new(if own.is_file() { own } else { name.into() })
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Emptied, and from then on only added to, by it as well as by us.
        .stderr(File::create(&errors).and_then(|_| OpenOptions::new().append(true).open(&errors)).map_or(Stdio::null(), Into::into))
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    // shortcut: what it starts before this line outlives it, start it suspended once std hands out the thread
    if let Err(e) = unsafe { AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(child.as_raw_handle())) } {
        let _ = child.kill();
        return Err(e.into());
    }
    Ok((child.stdin.take().unwrap(), child.stdout.take().unwrap()))
}

/// Windows ends all processes in it when the last handle is closed, and closes ours even after a crash.
fn job() -> Result<OwnedHandle> {
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        let owned = OwnedHandle::from_raw_handle(job.0);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // A plugin may set free what it opens for the user, an editor with unsaved work for one.
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits as *const _ as _, size_of_val(&limits) as u32)?;
        Ok(owned)
    }
}

fn last_words(errors: &Path) -> Result<String> {
    let mut f = File::open(errors)?;
    let len = f.metadata()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(4096)))?;
    let mut b = vec![];
    f.read_to_end(&mut b)?;
    Ok(String::from_utf8_lossy(&b).lines().map(str::trim).rfind(|l| !l.is_empty() && !l.starts_with(OURS)).unwrap_or_default().chars().take(300).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;
    fn run(name: &str, script: &str) -> (Plugin, Receiver<Event>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("smooth-plugin-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("run.cmd"), format!("@echo off\r\n{script}\r\n")).unwrap();
        let (tx, rx) = channel();
        let p = start(dir.clone(), vec!["run.cmd".into()], move |e| drop(tx.send(e))).unwrap();
        (p, rx, dir)
    }
    fn line(rx: &Receiver<Event>) -> String {
        match rx.recv_timeout(Duration::from_secs(20)).unwrap() {
            Event::Line(l) => l.trim().into(),
            Event::End(e) => format!("end: {e}"),
        }
    }
    #[test]
    fn it_talks_listens_and_says_why_it_ended() {
        let (p, rx, dir) = run("talk", "echo ready\r\nset /p x=\r\necho got %x%\r\necho first>&2\r\necho broken>&2");
        assert_eq!(line(&rx), "ready");
        p.send("hello\n".into());
        assert_eq!((line(&rx), line(&rx)), ("got hello".into(), "end: broken".into()));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn what_we_add_to_its_errors_is_not_its_last_word() {
        let (mut p, rx, dir) = run("unused", "echo first>&2\r\necho ready\r\nset /p x=\r\necho.>&2");
        assert_eq!(line(&rx), "ready");
        for what in ["tone", "panel.picture", "tone"] {
            p.unused(what.into());
        }
        p.send("go\n".into());
        assert_eq!(line(&rx), "end: first");
        let all = std::fs::read_to_string(dir.join(ERRORS)).unwrap();
        assert_eq!(all.lines().map(str::trim).collect::<Vec<_>>(), ["first", "Smooth does not use tone", "Smooth does not use panel.picture", ""]);
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn nothing_it_started_outlives_it() {
        let (p, rx, dir) = run("tree", "echo ready\r\nping -n 60 127.0.0.1 >&2");
        assert_eq!(line(&rx), "ready");
        // Give `ping` time to be there. It holds the pipe too, so the end comes only when it is gone as well.
        std::thread::sleep(Duration::from_millis(500));
        drop(p);
        assert!(line(&rx).starts_with("end:"));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn a_missing_program_is_told() {
        let (tx, rx) = channel();
        let _p = start(std::env::temp_dir(), vec!["smooth-no-such-program".into()], move |e| drop(tx.send(e))).unwrap();
        assert!(line(&rx).len() > "end: ".len());
    }
}
