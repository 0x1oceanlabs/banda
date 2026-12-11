//! The steps `process-wrap` takes as it starts a program, as its own
//! `tracing` says them: a start that fails says at which it failed
//! (#2548). Only while [`named`] runs, on its thread, is this the
//! subscriber; it keeps the last step said there and nothing else, and
//! hears nothing but process-wrap.

use std::cell::RefCell;
use std::fmt::Debug;
use std::io;
use std::sync::LazyLock;
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::span::{Attributes, Id, Record};
use tracing::subscriber::Interest;
use tracing::{Dispatch, Event, Metadata, Subscriber};

/// Whose steps are kept.
const TARGET: &str = "process_wrap";

thread_local! {
    /// The step said last on this thread: a span's name, as
    /// `make_job_object` or `resume_threads`, or an event's message, as
    /// `pre_spawn` or `done AssignProcessToJobObject`.
    static LAST: RefCell<String> = const { RefCell::new(String::new()) };
}

/// One for the engine's life: a dispatcher made again for each start would
/// have tracing read every callsite again.
static STEPS: LazyLock<Dispatch> = LazyLock::new(|| Dispatch::new(Steps));

/// Runs `start` with process-wrap's steps kept: if it fails, its error and
/// the step it failed at, in words.
pub(super) fn named<T>(start: impl FnOnce() -> io::Result<T>) -> Result<T, (io::Error, String)> {
    LAST.with(|last| last.borrow_mut().clear());
    tracing::dispatcher::with_default(&STEPS, start)
        .map_err(|error| (error, at(&LAST.with(|last| last.take()))))
}

/// Whether process-wrap says `said` as a step of a start: `pre_spawn` for
/// each of its wrappers before it makes the process, `post_spawn` for each
/// after, `make_job_object` and each call it is `done` with, then
/// `resume_threads`. What it says as it cleans up after a step that
/// failed, as `terminate_job` or `start_kill`, is no step, nor its
/// `wrap_child`, which the wrapper after the Job Object's says once all
/// went well.
fn is_step(said: &str) -> bool {
    matches!(
        said,
        "pre_spawn" | "post_spawn" | "make_job_object" | "resume_threads"
    ) || said.starts_with("done ")
}

/// The step a start failed at, by the last one process-wrap said.
fn at(last: &str) -> String {
    match last {
        "" => "before process-wrap's first step".to_owned(),
        "pre_spawn" => "creating the process".to_owned(),
        "resume_threads" => "resuming it".to_owned(),
        _ => format!("putting it in its Job Object, after {last}"),
    }
}

/// Keeps process-wrap's last step on its thread.
struct Steps;

fn said(step: String) {
    if is_step(&step) {
        LAST.with(|last| *last.borrow_mut() = step);
    }
}

fn heard(metadata: &Metadata<'_>) -> bool {
    metadata.target().starts_with(TARGET)
}

impl Subscriber for Steps {
    // Never for the engine's own: tracing joins each callsite's interest
    // across every subscriber there is, and a never here leaves the
    // engine's subscriber the one that decides.
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        if heard(metadata) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        heard(metadata)
    }

    // process-wrap says its steps at debug: said, a hint of none would let
    // every trace! of the engine's past tracing's first, cheapest filter.
    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::DEBUG)
    }

    fn new_span(&self, span: &Attributes<'_>) -> Id {
        said(span.metadata().name().to_owned());
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let mut message = Message(String::new());
        event.record(&mut message);
        said(message.0);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// An event's message.
struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if field.name() == "message" {
            self.0 = format!("{value:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wrapped;
    use super::{at, is_step, named};
    use std::io;
    use tokio::process::Command;

    /// A program that is not there fails as its process is made; one that
    /// starts went through steps process-wrap said, so they are heard.
    #[tokio::test]
    async fn a_start_that_fails_names_the_step_it_failed_at() {
        let mut absent = wrapped(Command::new("no-such-program-2548.exe"));
        let (_, at) = named(|| absent.spawn().map(drop)).unwrap_err();
        assert_eq!(at, "creating the process");

        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "exit", "0"]);
        let mut started = wrapped(command);
        let (_, at) = named(|| -> io::Result<()> {
            started.spawn()?;
            Err(io::Error::other("refused after"))
        })
        .unwrap_err();
        assert_eq!(at, "resuming it", "process-wrap's steps are not heard");
    }

    /// A step's words, and a clean-up after one that failed keeps its name.
    #[test]
    fn the_last_step_is_named_and_a_clean_up_is_none() {
        let last = |said: &[&str]| {
            let step = said.iter().rfind(|said| is_step(said)).unwrap_or(&"");
            at(step)
        };
        assert_eq!(last(&[]), "before process-wrap's first step");
        assert_eq!(last(&["pre_spawn", "pre_spawn"]), "creating the process");
        assert_eq!(
            last(&[
                "pre_spawn",
                "post_spawn",
                "wrap_child",
                "make_job_object",
                "done CreateJobObjectW"
            ]),
            "putting it in its Job Object, after done CreateJobObjectW"
        );
        assert_eq!(
            last(&["make_job_object", "resume_threads", "terminate_job"]),
            "resuming it"
        );
        assert_eq!(
            last(&["resume_threads", "start_kill", "new", "wrap_child"]),
            "resuming it"
        );
    }
}
