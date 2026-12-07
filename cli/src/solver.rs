//! A solver session over a subprocess that speaks SMT-LIB on its standard
//! input and output.
//!
//! A thread reads the solver's replies, so that waiting for one does not block:
//! the engines of a proof wait on several solvers at once.

use std::collections::VecDeque;
use std::future::poll_fn;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::thread;

use lustre_core::smt::{SolverError, SolverSession};

pub struct ProcessSession {
    child: Child,
    stdin: ChildStdin,
    replies: Arc<Mutex<Replies>>,
}

/// What the reading thread has read and the session has not taken yet.
#[derive(Default)]
struct Replies {
    ready: VecDeque<String>,
    /// Why the solver's output ended, once it has.
    ended: Option<String>,
    /// The session waiting for a reply.
    waiting: Option<Waker>,
}

impl ProcessSession {
    /// Starts the solver with the given name. Each known solver needs its own
    /// options to read commands interactively.
    pub fn spawn(solver: &str) -> Result<Self, SolverError> {
        let args: &[&str] = match solver {
            "z3" => &["-in", "-smt2"],
            "cvc5" => &["--lang=smt2", "--incremental", "--produce-models"],
            other => {
                return Err(SolverError(format!(
                    "unknown solver `{other}`; the solvers are: z3, cvc5"
                )));
            }
        };
        let mut child = Command::new(solver)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| SolverError(format!("cannot start `{solver}`: {error}")))?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = BufReader::new(child.stdout.take().expect("stdout is piped"));
        let replies = Arc::new(Mutex::new(Replies::default()));
        let shared = Arc::clone(&replies);
        thread::spawn(move || read_replies(stdout, &shared));
        Ok(Self {
            child,
            stdin,
            replies,
        })
    }
}

/// Reads replies until the solver's output ends. A reply is one atom or one
/// balanced list, possibly over several lines.
fn read_replies(mut stdout: BufReader<ChildStdout>, replies: &Mutex<Replies>) {
    let mut reply = String::new();
    let mut depth = 0i32;
    let mut quoted = false;
    let ended = loop {
        let mut line = String::new();
        match stdout.read_line(&mut line) {
            Ok(0) => break "the solver closed its output".to_owned(),
            Err(error) => break format!("the solver stopped: {error}"),
            Ok(_) => {}
        }
        for c in line.chars() {
            match c {
                '|' | '"' => quoted = !quoted,
                '(' if !quoted => depth += 1,
                ')' if !quoted => depth -= 1,
                _ => {}
            }
        }
        reply.push_str(&line);
        if depth <= 0 && !reply.trim().is_empty() {
            let mut replies = replies.lock().expect("no thread panics holding the lock");
            replies.ready.push_back(reply.trim().to_owned());
            if let Some(waker) = replies.waiting.take() {
                waker.wake();
            }
            reply.clear();
            depth = 0;
        }
    };
    let mut replies = replies.lock().expect("no thread panics holding the lock");
    replies.ended = Some(ended);
    if let Some(waker) = replies.waiting.take() {
        waker.wake();
    }
}

impl SolverSession for ProcessSession {
    async fn exchange(&mut self, command: &str) -> Result<String, SolverError> {
        let failed = |error: std::io::Error| SolverError(format!("the solver stopped: {error}"));
        writeln!(self.stdin, "{command}").map_err(failed)?;
        self.stdin.flush().map_err(failed)?;
        poll_fn(|context| {
            let mut replies = self
                .replies
                .lock()
                .expect("no thread panics holding the lock");
            if let Some(reply) = replies.ready.pop_front() {
                Poll::Ready(Ok(reply))
            } else if let Some(ended) = &replies.ended {
                Poll::Ready(Err(SolverError(ended.clone())))
            } else {
                replies.waiting = Some(context.waker().clone());
                Poll::Pending
            }
        })
        .await
    }
}

impl Drop for ProcessSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
