//! A solver session over a subprocess that speaks SMT-LIB on its standard
//! input and output.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use lustre_core::smt::{SolverError, SolverSession};

pub struct ProcessSession {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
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
        Ok(Self {
            child,
            stdin,
            stdout,
        })
    }
}

impl SolverSession for ProcessSession {
    async fn exchange(&mut self, command: &str) -> Result<String, SolverError> {
        let failed = |error: std::io::Error| SolverError(format!("the solver stopped: {error}"));
        writeln!(self.stdin, "{command}").map_err(failed)?;
        self.stdin.flush().map_err(failed)?;

        // A reply is one atom or one balanced list, possibly over several lines.
        let mut reply = String::new();
        let mut depth = 0i32;
        let mut quoted = false;
        loop {
            let mut line = String::new();
            if self.stdout.read_line(&mut line).map_err(failed)? == 0 {
                return Err(SolverError("the solver closed its output".to_owned()));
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
                return Ok(reply.trim().to_owned());
            }
        }
    }
}

impl Drop for ProcessSession {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
