use super::LoginStatus;
use banda_kernel::Refusal;
use std::future::Future;
use tokio::sync::watch;

/// Bounded, engine-owned sign-ins. Dropping the service cancels each
/// live process; a login lasts at most ten minutes. At most one per
/// Account, and eight of the machine's accounts, ended ones counted;
/// reports expire fifteen minutes after they start. Of each Person's own
/// accounts two run at a time, and their ended reports go as another
/// starts. The engine runs each to its end, and finishes it, whether a
/// window watches it or not (ADR 0108, decision 5).
pub(super) struct Logins(std::sync::Mutex<std::collections::HashMap<String, Login>>);
struct Login {
    status: watch::Sender<LoginStatus>,
    input:
        Option<std::sync::Arc<tokio::sync::Mutex<Box<dyn tokio::io::AsyncWrite + Send + Unpin>>>>,
    cancel: Option<tokio::sync::oneshot::Sender<()>>,
    born: std::time::Instant,
    /// The Person whose own account it signs in, none for the machine's.
    kept: Option<banda_kernel::PersonId>,
}
/// The sign-in of `harness` that has not ended, of `all`: one at a time.
fn running_in<'a>(
    all: &'a std::collections::HashMap<String, Login>,
    harness: &str,
) -> Option<&'a Login> {
    (all.values()).find(|job| {
        let state = job.status.borrow();
        state.harness == harness && !state.done
    })
}
impl Default for Logins {
    fn default() -> Self {
        Self(std::sync::Mutex::new(Default::default()))
    }
}
impl Logins {
    /// The sign-in that runs for `harness`, by `way` when one is asked,
    /// if one does: a window that comes back to it finds it, rather than
    /// being refused. An install is no sign-in.
    pub fn running(&self, harness: &str, way: Option<&str>) -> Option<LoginStatus> {
        let all = self.0.lock().unwrap();
        (running_in(&all, harness))
            .map(|job| job.status.borrow().clone())
            .filter(|now| {
                (now.way.as_deref()).is_some_and(|its| way.is_none_or(|asked| asked == its))
            })
    }

    /// Reserves a slot before starting anything; no two logins can race
    /// to write the same Account's credentials. One of an account `kept`
    /// for a Person counts among theirs alone, so a member never fills
    /// the machine's, nor waits on what ended.
    pub fn reserve(
        &self,
        harness: &str,
        way: Option<&crate::model::SignInWay>,
        kept: Option<banda_kernel::PersonId>,
    ) -> Result<(LoginStatus, tokio::sync::oneshot::Receiver<()>), Refusal> {
        let mut all = self.0.lock().unwrap();
        all.retain(|_, job| {
            let done = job.status.borrow().done;
            let theirs = kept.is_some() && job.kept == kept;
            !(done && (theirs || job.born.elapsed() > std::time::Duration::from_secs(15 * 60)))
        });
        if running_in(&all, harness).is_some() {
            return Err(Refusal::conflict(
                "This Account already has a sign-in running.",
            ));
        }
        let bound = if kept.is_some() { 2 } else { 8 };
        if all.values().filter(|job| job.kept == kept).count() >= bound {
            return Err(Refusal::conflict(
                "Finish or cancel an earlier sign-in first.",
            ));
        }
        let login = uuid::Uuid::now_v7().to_string();
        let status = LoginStatus {
            login: login.clone(),
            harness: harness.into(),
            way: way.map(|way| way.id.clone()),
            device_login: way
                .and_then(|way| way.terminal.as_ref())
                .is_some_and(|program| program.args == super::DEVICE_ARGS),
            output: String::new(),
            written: 0,
            done: false,
            succeeded: None,
        };
        let (cancel, receiver) = tokio::sync::oneshot::channel();
        all.insert(
            login,
            Login {
                status: watch::Sender::new(status.clone()),
                input: None,
                cancel: Some(cancel),
                born: std::time::Instant::now(),
                kept,
            },
        );
        Ok((status, receiver))
    }
    /// Runs a sign-in in a terminal to its end; then `finish`, before it
    /// is said to be done.
    pub fn terminal(
        &self,
        id: &str,
        process: banda_system::Started,
        pty: banda_kernel::Pty,
        cancel: tokio::sync::oneshot::Receiver<()>,
        finish: impl Future<Output = ()> + Send + 'static,
    ) {
        let (say, said) = tokio::sync::mpsc::channel(16);
        tokio::spawn(pour(pty.output, say));
        self.program(id, process, said, Some(pty.input), cancel, finish, BOUND);
    }

    /// Runs a program with no terminal to its end, what it prints on
    /// either of its pipes its output, for at most `bound`; then `finish`,
    /// before it is said to be done. An installer runs so, and on Windows,
    /// which has no terminal yet, a sign-in too.
    pub fn piped(
        &self,
        id: &str,
        mut process: banda_system::Started,
        cancel: tokio::sync::oneshot::Receiver<()>,
        finish: impl Future<Output = ()> + Send + 'static,
        bound: std::time::Duration,
    ) {
        let (say, said) = tokio::sync::mpsc::channel(16);
        if let Some(out) = process.stdout.take() {
            tokio::spawn(pour(out, say.clone()));
        }
        if let Some(err) = process.stderr.take() {
            tokio::spawn(pour(err, say));
        }
        let input = process.stdin.take().map(|stdin| Box::new(stdin) as _);
        self.program(id, process, said, input, cancel, finish, bound);
    }

    /// Runs `process` to its end, `printed` its output as it comes.
    #[allow(clippy::too_many_arguments)]
    fn program(
        &self,
        id: &str,
        mut process: banda_system::Started,
        mut printed: tokio::sync::mpsc::Receiver<Vec<u8>>,
        input: Option<Box<dyn tokio::io::AsyncWrite + Send + Unpin>>,
        cancel: tokio::sync::oneshot::Receiver<()>,
        finish: impl Future<Output = ()> + Send + 'static,
        bound: std::time::Duration,
    ) {
        let state = {
            let mut all = self.0.lock().unwrap();
            let job = all.get_mut(id).unwrap();
            job.input = input.map(|input| std::sync::Arc::new(tokio::sync::Mutex::new(input)));
            job.status.clone()
        };
        tokio::spawn(async move {
            let reader_state = state.clone();
            let read = async move {
                // A character cut by a read waits for the rest of it.
                let mut cut = Vec::new();
                while let Some(bytes) = printed.recv().await {
                    cut.extend_from_slice(&bytes);
                    let whole = match std::str::from_utf8(&cut) {
                        Err(error) if error.error_len().is_none() => error.valid_up_to(),
                        _ => cut.len(),
                    };
                    let text = String::from_utf8_lossy(&cut[..whole]).into_owned();
                    cut.drain(..whole);
                    reader_state.send_modify(|state| append(state, &text));
                }
                std::future::pending::<()>().await;
            };
            tokio::pin!(read);
            let grace = std::time::Duration::from_secs(2);
            let result = tokio::select! {
                result = process.wait() => result.is_ok_and(|exit| exit.success()).then_some(()).ok_or(None),
                _ = &mut read => unreachable!("the reader stays pending after its end"),
                _ = cancel => { let _ = process.stop(grace).await; Err(None) },
                _ = tokio::time::sleep(bound) => {
                    let _ = process.stop(grace).await;
                    Err(Some(format!("\nIt took more than {} minutes, and was stopped.", bound.as_secs() / 60)))
                },
            };
            // Drain what was printed just before exit, without allowing a
            // descendant holding its output to hold the engine forever.
            let _ = tokio::time::timeout(std::time::Duration::from_millis(100), &mut read).await;
            process.kill();
            end(&state, finish, result).await;
        });
    }

    /// Runs a sign-in the Harness does itself to its end; then `finish`,
    /// before it is said to be done.
    pub fn agent(
        &self,
        id: &str,
        run: impl Future<Output = Result<(), Refusal>> + Send + 'static,
        cancel: tokio::sync::oneshot::Receiver<()>,
        finish: impl Future<Output = ()> + Send + 'static,
    ) {
        let state = self.0.lock().unwrap().get(id).unwrap().status.clone();
        tokio::spawn(async move {
            let result = tokio::select! {
                result = run => result,
                _ = cancel => Err(Refusal::conflict("Sign-in cancelled.")),
                _ = tokio::time::sleep(std::time::Duration::from_secs(600)) => Err(Refusal::conflict("Sign-in timed out.")),
            };
            end(&state, finish, result.map_err(|error| Some(error.message))).await;
        });
    }
    /// The Person whose own account the sign-in `id` signs in to; none
    /// for the machine's, or when there is no such sign-in.
    pub fn kept(&self, id: &str) -> Option<banda_kernel::PersonId> {
        self.0.lock().unwrap().get(id)?.kept
    }
    pub fn status(&self, id: &str) -> Result<LoginStatus, Refusal> {
        Ok(self.watch(id)?.borrow().clone())
    }
    /// A sign-in's status as it changes, till it is done.
    pub fn watch(&self, id: &str) -> Result<watch::Receiver<LoginStatus>, Refusal> {
        let all = self.0.lock().unwrap();
        let job = all
            .get(id)
            .ok_or_else(|| Refusal::not_found("No such sign-in; it may have expired."))?;
        Ok(job.status.subscribe())
    }
    /// Sign-in `id`'s status as it changes, one piece each, ending once
    /// it is done (ADR 0108, decision 5).
    pub fn watching(&self, id: &str) -> Result<banda_kernel::Stream, Refusal> {
        let mut status = self.watch(id)?;
        let (say, said) = tokio::sync::mpsc::channel(1);
        tokio::spawn(async move {
            loop {
                let (now, done) = {
                    let now = status.borrow_and_update();
                    (serde_json::to_value(&*now), now.done)
                };
                let Ok(now) = now else { return };
                if say.send(now).await.is_err() || done {
                    return;
                }
                // Till it changes, or its watcher goes.
                tokio::select! {
                    changed = status.changed() => if changed.is_err() { return },
                    () = say.closed() => return,
                }
            }
        });
        Ok(said)
    }
    pub async fn input(&self, id: &str, text: &str) -> Result<(), Refusal> {
        use tokio::io::AsyncWriteExt;
        if text.len() > 4096 {
            return Err(Refusal::invalid("Sign-in input is at most 4096 bytes."));
        }
        let input = {
            let all = self.0.lock().unwrap();
            let job = all
                .get(id)
                .ok_or_else(|| Refusal::not_found("No such sign-in."))?;
            if job.status.borrow().done {
                return Err(Refusal::conflict("This sign-in has ended."));
            }
            job.input
                .clone()
                .ok_or_else(|| Refusal::conflict("Complete this sign-in in the browser."))?
        };
        let mut input = input.lock().await;
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            input.write_all(text.as_bytes()).await?;
            input.flush().await
        })
        .await
        .map_err(|_| Refusal::conflict("The sign-in is not reading input."))?
        .map_err(|_| Refusal::conflict("The sign-in no longer accepts input."))
    }
    pub fn cancel(&self, id: &str) -> Result<(), Refusal> {
        let mut all = self.0.lock().unwrap();
        let job = all
            .get_mut(id)
            .ok_or_else(|| Refusal::not_found("No such sign-in."))?;
        if let Some(cancel) = job.cancel.take() {
            let _ = cancel.send(());
        }
        Ok(())
    }
    pub fn forget(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }
}
/// How long a sign-in may take.
pub(super) const BOUND: std::time::Duration = std::time::Duration::from_secs(600);

/// Sends what `output` gives, as it comes, until it ends or no one hears.
async fn pour(
    mut output: impl tokio::io::AsyncRead + Unpin,
    say: tokio::sync::mpsc::Sender<Vec<u8>>,
) {
    use tokio::io::AsyncReadExt;
    let mut bytes = [0; 4096];
    while let Ok(n) = output.read(&mut bytes).await {
        if n == 0 || say.send(bytes[..n].to_vec()).await.is_err() {
            break;
        }
    }
}

/// Ends a sign-in: `finish` first, then it is said to be done, with why
/// it failed when it says.
async fn end(
    state: &watch::Sender<LoginStatus>,
    finish: impl Future<Output = ()>,
    result: Result<(), Option<String>>,
) {
    finish.await;
    state.send_modify(|state| {
        if state.device_login {
            state.output.clear();
        }
        state.done = true;
        state.succeeded = Some(result.is_ok());
        if let Err(Some(why)) = &result {
            append(state, why);
        }
    });
}

/// Adds `text` to a sign-in's output, keeping its last 64 KiB, and counts it.
fn append(state: &mut LoginStatus, text: &str) {
    state.written += text.len() as u64;
    let output = &mut state.output;
    output.push_str(text);
    if output.len() > 65_536 {
        let mut start = output.len() - 65_536;
        while !output.is_char_boundary(start) {
            start += 1;
        }
        output.drain(..start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web() -> crate::model::SignInWay {
        crate::model::SignInWay {
            id: "web".into(),
            name: "Browser".into(),
            description: None,
            terminal: None,
            elsewhere: false,
        }
    }

    #[tokio::test]
    async fn sign_ins_are_exclusive_bounded_and_cancellable() {
        let logins = Logins::default();
        let (first, cancel) = logins.reserve("claude-work", Some(&web()), None).unwrap();
        assert!(logins.reserve("claude-work", Some(&web()), None).is_err());
        assert_eq!(
            logins.running("claude-work", None).unwrap().login,
            first.login
        );
        assert_eq!(
            logins.running("claude-work", Some("web")).unwrap().login,
            first.login
        );
        assert!(logins.running("claude-work", Some("device-code")).is_none());
        assert!(logins.running("claude-home", None).is_none());
        logins.agent(&first.login, std::future::pending(), cancel, async {});
        assert!(logins.input(&first.login, "code").await.is_err());
        logins.cancel(&first.login).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), async {
            while !logins.status(&first.login).unwrap().done {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert_eq!(logins.status(&first.login).unwrap().succeeded, Some(false));
        assert!(
            logins.running("claude-work", None).is_none(),
            "one that ended runs no more"
        );
        logins.forget(&first.login);
        assert!(logins.status(&first.login).is_err());
        for i in 0..8 {
            logins
                .reserve(&format!("claude-{i}"), Some(&web()), None)
                .unwrap();
        }
        assert!(logins.reserve("claude-nine", Some(&web()), None).is_err());
        let (ann, bob) = (banda_kernel::PersonId::new(), banda_kernel::PersonId::new());
        let (anns, _) = logins.reserve("anns", Some(&web()), Some(ann)).unwrap();
        logins
            .reserve("anns-work", Some(&web()), Some(ann))
            .unwrap();
        assert!(
            logins
                .reserve("anns-more", Some(&web()), Some(ann))
                .is_err(),
            "a Person's own sign-ins have a bound of their own"
        );
        logins.reserve("bobs", Some(&web()), Some(bob)).unwrap();
        let ended = |id: &str| {
            logins.0.lock().unwrap()[id]
                .status
                .send_modify(|it| it.done = true)
        };
        ended(&anns.login);
        logins
            .reserve("anns-more", Some(&web()), Some(ann))
            .unwrap();
        assert!(
            logins.status(&anns.login).is_err(),
            "what ended of theirs goes"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn terminal_sign_in_keeps_output_accepts_input_and_stops() {
        use banda_kernel::{Environment, Program, PtySize};
        let logins = Logins::default();
        let (first, cancel) = logins.reserve("claude-work", Some(&web()), None).unwrap();
        let program = Program::terminal(
            "sh",
            vec![
                "-c".into(),
                "printf 'Enter code: '; read code; test \"$code\" = accepted && printf 'Signed in'"
                    .into(),
            ],
        );
        let (process, pty) = banda_environments::Local
            .pty(&program, PtySize { rows: 20, cols: 80 })
            .unwrap();
        let finished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let finishing = finished.clone();
        let finish = async move { finishing.store(true, std::sync::atomic::Ordering::SeqCst) };
        let mut watched = logins.watch(&first.login).unwrap();
        logins.terminal(&first.login, process, pty, cancel, finish);
        assert!(logins.input(&first.login, &"x".repeat(4097)).await.is_err());
        logins.input(&first.login, "accepted\n").await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while !logins.status(&first.login).unwrap().done {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let done = logins.status(&first.login).unwrap();
        assert_eq!(done.succeeded, Some(true), "{}", done.output);
        // The engine finished it before saying it is done, and a watcher
        // heard it end.
        assert!(finished.load(std::sync::atomic::Ordering::SeqCst));
        tokio::time::timeout(
            std::time::Duration::from_secs(1),
            watched.wait_for(|status| status.done),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(done.output.contains("Signed in"), "{}", done.output);
        assert!(logins.input(&first.login, "again").await.is_err());
    }

    /// A sign-in where there is no terminal, as on Windows: it prints and
    /// reads on pipes.
    #[tokio::test]
    async fn a_sign_in_on_pipes_keeps_output_and_accepts_input() {
        use banda_kernel::{Environment, Input, Program};
        let logins = Logins::default();
        let (first, cancel) = logins.reserve("claude-work", Some(&web()), None).unwrap();
        #[cfg(unix)]
        let (shell, line) = (
            "sh",
            "printf 'Enter code: '; read code; test \"$code\" = accepted && printf 'Signed in'",
        );
        #[cfg(windows)]
        let (shell, line) = (
            "powershell",
            "[Console]::Out.Write('Enter code: '); \
             if ([Console]::In.ReadLine() -ne 'accepted') { exit 1 }; \
             [Console]::Out.Write('Signed in')",
        );
        #[cfg(unix)]
        let flag = "-c";
        #[cfg(windows)]
        let flag = "-Command";
        let program = Program::terminal(shell, vec![flag.into(), line.into()]).on_pipes();
        let process = banda_environments::Local
            .spawn(&program, Input::Piped)
            .unwrap();
        logins.piped(&first.login, process, cancel, async {}, BOUND);
        logins.input(&first.login, "accepted\n").await.unwrap();
        let mut watched = logins.watch(&first.login).unwrap();
        tokio::time::timeout(
            std::time::Duration::from_secs(30),
            watched.wait_for(|status| status.done),
        )
        .await
        .unwrap()
        .unwrap();
        let done = logins.status(&first.login).unwrap();
        assert_eq!(done.succeeded, Some(true), "{}", done.output);
        assert!(done.output.contains("Enter code: "), "{}", done.output);
        assert!(done.output.contains("Signed in"), "{}", done.output);
    }

    #[tokio::test]
    async fn a_finished_device_login_leaves_no_code_in_status() {
        let (mut job, _) = Logins::default().reserve("c", None, None).unwrap();
        job.device_login = true;
        append(&mut job, "Device code: TEST-1234");
        let (state, _) = watch::channel(job);
        end(&state, async {}, Err(Some("Expired".into()))).await;
        assert_eq!(state.borrow().output, "Expired");
    }

    #[test]
    fn terminal_output_is_bounded_on_a_character_boundary() {
        let (mut state, _) = Logins::default().reserve("c", None, None).unwrap();
        append(&mut state, &"я".repeat(40_000));
        assert!(state.output.len() <= 65_536);
        append(&mut state, "last");
        assert!(state.output.ends_with("last"));
        // The count says how much was ever written, cut or not.
        assert_eq!(state.written, 80_004);
    }
}
