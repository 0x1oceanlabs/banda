//! A scripted ACP agent. It speaks ACP v1 over stdio like a real Harness,
//! and the words in a prompt choose what it does:
//!
//! - `tool images`: starts and updates a tool with text, valid images and
//!   an invalid image; `update only` omits the initial call.
//! - `banda call <method> <params>`: runs its session's `banda` ([`banda`]).
//! - `look at the screen`: calls Banda's tool `screen_shot`, as Claude
//!   Code names it, which answers the screen's size and one picture:
//!   `screen.png` of the session's folder, where one is.
//! - `ask`: starts a tool call and asks permission to run it. An allow runs
//!   it, a reject skips it, and a cancel ends the turn.
//! - `choose`: asks for a colour with a form, as Claude Code asks its own
//!   questions, and replies with the answer, or that the Person skipped.
//!   `quickly`, it stops waiting after 300 milliseconds, as Codex does when
//!   a question times out. `drinks` asks a second question, of any of its
//!   choices, as a multiSelect asks. `shown`, it first shows `mock.png` of
//!   the session's folder in a reply of its own, with a call before it and
//!   one after the answer. `marked`, it asks in markdown: `mock.png` under
//!   the question, and code and the path of `sea.css` in a choice's words.
//!   `previews`, each colour says what it looks like: Red `red.png` of the
//!   session's folder, which it writes where none is, Blue a table and
//!   code.
//! - `which settings`: replies with the session's mode, model and brevity.
//! - `which effort`: replies with the session's effort and whether it is fast.
//! - `plan done`: in the plan mode, switches to accepting edits, as Claude
//!   Code does when a Person accepts its plan.
//! - `switch yourself`: moves itself to Auto, as Claude Code does on
//!   Shift+Tab, and says so; `switch yourself later`, after its turn ended.
//! - `propose`: asks to leave plan mode with its plan, as Claude Code does.
//!   An answer that allows it switches to accepting edits and carries the
//!   plan out; "keep planning" ends the turn as cancelled, with `and go
//!   on` once it said more.
//! - `quit`: ends the turn as cancelled, though nobody stopped it.
//! - `slow`: replies in forty pieces, fifty milliseconds apart, and stops
//!   early when cancelled.
//! - `unhearing`: says it works, then never ends the turn, a cancel too,
//!   as a Harness that hangs does.
//! - `toil`: makes forty tool calls, each started and ended with what it
//!   read, with thoughts and paragraphs between, then replies in markdown,
//!   as a real turn of work does; `toil 200` makes two hundred. `paced`,
//!   its events come fifty milliseconds apart and the reply in pieces: what
//!   the window's bench draws (`scripts/drive.mjs profile`).
//! - `pages`: works on until a file `go` is in the session's folder, takes
//!   it, then says paragraphs `page 0 of 30` on; `pages 2` says two.
//! - `wait`: says it waits, then waits for a message sent into its turn
//!   (`_session/steering`) and replies to that, or stops when cancelled.
//!   A message sent into any other turn is taken and goes unanswered.
//! - `fail`: answers the prompt with an error.
//! - `flaky`: fails the first time this process sees the prompt, and
//!   answers as anything else does after that.
//! - `sign in`: answers the prompt as a Harness whose Person signed out.
//! - `on hold`: fails the prompt as one of an account on hold, with no
//!   time, as Claude Code's adapter does; `billing issue`, as one whose
//!   billing has one.
//! - `limit`: says the account's limit resets in an hour, as Claude Code
//!   does, then fails the prompt as one over its limit. `limit wait`, it
//!   waits on its limit instead, until a message is sent into its turn,
//!   and replies.
//! - a file `over-limit` in the session's folder: fails any prompt so, as
//!   `refusals::by_file` says.
//! - `warn`: sends a notice, if the client shows them, then answers.
//! - `crash`: exits at once, as a Harness that dies would.
//! - `which session`: replies with the session's ID and its own process ID.
//! - `which token`: replies with the GitHub token its process holds, if it
//!   is a test's (`test-…`): never a real one.
//! - `how many turns`: replies with how many turns run now, its own
//!   among them, and how many sessions were closed (`session/close`).
//! - `steps`: makes a plan of three steps and does them one by one; the
//!   context is then a quarter full. With `clear`, it clears the plan.
//! - `clear`: clears a plan it never made.
//! - `twice`: says two messages, told apart only by their IDs.
//! - `background`: starts a task, ends the turn, and goes on by itself when
//!   the task ends, as Claude Code does; `long`, until it is stopped or a
//!   prompt takes it in; `asks`, asking to run a check; `quiet`, never
//!   saying what that cost; `dies`, ending its process; `at once`, going
//!   on right after its answer, with no frame between, before Banda wrote
//!   how the turn ended; `on cue`, going on once a file `cue` is in the
//!   session's folder, which it takes. `background detached` runs a
//!   command that ends after the turn, and nothing more.
//! - `later`: says what it used after the turn has ended.
//! - `sub-agents`: starts a sub-agent that reads `a.txt`, as Claude Code's
//!   Agent tool does: in a session of its own for a client that shows
//!   sub-agents, else as a `think` call with its calls in the turn. The
//!   words after it change that, and combine: `three`, `asks`, `form`,
//!   `fails`, `nested`, `outlive`, `again`, `slow`, `codex`, `unknown`,
//!   `refuses`, `load`, `late`, `background`, `edit` and `dies` (see
//!   [`subagents`]).
//! - `edit`: edits a file, and shows the change as a diff.
//! - `walk`: reads `notes.md`, then edits `src/util.ts`, naming each file
//!   and its line, a step each time a message is sent into its turn.
//! - `cat`, first, and files in its folder, as `@` names them or not:
//!   reads each from its own machine's disk, naming each file it read,
//!   and replies with what each holds (`who.txt holds arc.`), so a test
//!   sees whose file it was.
//! - `doing` and `read`, `edit`, `delete`, `move`, `search`, `execute`,
//!   `fetch` or `other`, then what it works on: works on a tool call of
//!   that kind, named as Claude Code names it (`doing read card.ts`,
//!   `doing execute pnpm test`, `doing search standOf`, `doing fetch
//!   docs.rs`), until a message is sent into its turn. `doing think` and
//!   `doing reply` say a piece of a thought or of the reply instead, and
//!   `doing compact` compacts the context as Claude Code says it does.
//!   Another `doing …` moves on to that; anything else ends the call and
//!   replies. `answered` and words end the call with those words as what
//!   it answered, as a tool of Banda's does, and the turn goes on until
//!   the next message.
//! - `silent` and a number: says nothing for that many seconds, then
//!   replies.
//! - `run`: runs the tests, printing as Codex does; `loud` far more than a
//!   Thread keeps; `at once` as Claude Code does: the command as its
//!   title, what it does as its input's description, and all it printed
//!   at the end.
//! - `say nothing`: replies with the one word by which an Agent told news
//!   leaves its Person none (the agents engine's `rules::message::silence`); `look
//!   first`, it says that it looks, and thinks, before; `on cue`, once a
//!   file `cue` is in the session's folder.
//! - `new command`: starts its reply, learns the command `/init`, and ends
//!   the reply.
//! - `remember` and a word: keeps the word, and says it did in a reply
//!   with an ID of its own; `what do you remember` replies with the words
//!   the session keeps. A fork of a session keeps what it kept, up to the
//!   reply it is forked at, named by its ID in `_meta.jetbrains.air.fork`,
//!   as Claude Code's and Codex's adapters take it.
//! - images: it says how many it was shown and of what kinds, then does
//!   what the words ask.
//! - anything else: a short thought, then a reply that quotes the prompt.
//!
//! The words are the Person's message's: the notices Banda puts before it
//! ask nothing, as its Agent is told, so no word of theirs chooses what it
//! does, as one in the folders a moved Thread's notice names: a Windows
//! runner's `runneradmin` holds `run`. It still quotes them.
//!
//! Just after a session opens it says its commands, `/review` and
//! `/compact`, as Claude Code does, with those of its folder and its
//! home's ([`commands`]).
//!
//! With `FAKE_AGENT_HOME` set it has an account, kept as a file there. It
//! reads it when it starts, and a prompt fails as one whose Person must
//! sign in until someone has. It says who is signed in as Claude Code's
//! adapter does (`_auth/status_update`), and signs out when asked. It
//! offers two ways to sign in: `fake-sign-in`, which
//! runs `banda-fake-agent --sign-in` in a terminal, where the Person
//! pastes the code `fake-code`, as Claude Code's adapter offers to a client
//! that runs terminals; and `fake-browser`, which signs in by itself, as
//! Codex's does in the browser.
//!
//! Its sessions can be resumed or loaded after a restart, as a real
//! Harness keeps them on disk. With `FAKE_AGENT_FORGETS` set it refuses
//! both, as a Harness that lost them would, and with
//! `FAKE_AGENT_NO_RESUME` set it offers only to load them, as an ACP agent
//! with no resume. With `FAKE_AGENT_SESSIONS` naming a folder it keeps
//! the words of `remember` and the sub-agents `sub-agents load` announced
//! there so another process can resume or fork at the same reply.
//! `FAKE_AGENT_OUTLIVES_BY` says how many milliseconds a sub-agent of
//! `sub-agents outlive` goes on after its turn's answer.
//!
//! With `FAKE_AGENT_GOES_ON_AT` naming a file, the turn a restart cut
//! goes on until that file is there.
//!
//! Each session has options as Claude Code's do: a `mode` with Claude
//! Code's modes, a `model`, an `effort`, and `fast` and `brief`, on or off,
//! for a client that shows such options. With `FAKE_AGENT_MINI` set its
//! models end with a small one, `mini`, as Codex's do. With `FAKE_AGENT_NO_MODES` set it has no modes, as an ACP
//! agent other than Claude Code and Codex; with `FAKE_AGENT_OTHER_MODES`
//! Gemini's, which Banda does not know. With `FAKE_AGENT_NO_IMAGES` set
//! it takes no images, and with `FAKE_AGENT_NO_STEERING` no message into a
//! running turn.
//!
//! With `FAKE_AGENT_MCP` naming a file it writes there the MCP servers a
//! new session was given, as JSON, so a test can start them as a Harness
//! would. With `FAKE_AGENT_ROOTS` naming a file it writes there the extra
//! roots (`additionalDirectories`) a new session was given, as JSON, which it
//! advertises and accepts unless `FAKE_AGENT_NO_ROOTS` is set. With
//! `FAKE_AGENT_SHELLS` naming a file it writes there, as JSON, what the
//! shell of the last session it opened (new, forked, resumed or loaded)
//! would be handed for `banda`: `process`, `BANDA_TOKEN` and
//! `BANDA_ENGINE` as its own environment has them, and `session`, the
//! request's `_meta.claudeCode.options.env`, which Claude Code's adapter
//! sets over them; and what it would load of the Project's folder:
//! `untrusted`, `BANDA_UNTRUSTED` as its environment has it, and
//! `sources`, the request's `_meta.claudeCode.options.settingSources`;
//! `settings`, its `_meta.claudeCode.options.settings`;
//! and `prompt`, the text of the system prompt it was given (ADR 0165),
//! which it takes unless `FAKE_AGENT_NO_PROMPT` is set.
//!
//! With `FAKE_AGENT_REPLAY` naming a recording it plays a real Harness's
//! conversation instead: see [`replay`].
//!
//! A word found anywhere in a prompt holds a letter past `f`, so no
//! hexadecimal ID the prompt carries, as a UUID, spells it by chance
//! (#3505); the test below holds that.

mod banda;
mod commands;
mod crew;
mod modes;
mod prompt;
mod refusals;
mod replay;
mod session;
mod silence;
mod subagents;
mod toil;
mod tools;
mod turns;

use agent_client_protocol::schema::v1::{
    AuthenticateRequest, AuthenticateResponse, CancelNotification, CloseSessionRequest,
    CloseSessionResponse, Content, ContentBlock, Diff, ForkSessionRequest, ForkSessionResponse,
    InitializeRequest, InitializeResponse, LoadSessionRequest, LoadSessionResponse, LogoutRequest,
    LogoutResponse, NewSessionRequest, NewSessionResponse, Notice, NoticeSeverity, PromptRequest,
    PromptResponse, ResumeSessionRequest, ResumeSessionResponse, SessionId, SessionUpdate,
    SetSessionConfigOptionRequest, SetSessionConfigOptionResponse, StopReason, TextContent,
    ToolCall, ToolCallContent, ToolCallLocation, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields, ToolKind,
};
use agent_client_protocol::{Agent, Client, ConnectionTo, Error, Responder, Stdio};
use session::{
    After, Fake, SteeringRequest, SteeringResponse, allowed, report, say, seen, select, steered_on,
    text,
};
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::sync::mpsc;
use tools::call_of;

/// A picture of one point, in base64: the fake's own, where a test gives
/// it none.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/// The call `id` that adds `added` as a line of `src/util.ts` in `folder`,
/// and shows the change, named at `line`, else at the line it adds. It
/// writes only in the session's folder: a session it resumed has none
/// here.
fn util_edit(
    id: impl Into<String>,
    folder: &std::path::Path,
    added: &str,
    line: Option<u32>,
) -> ToolCall {
    let util = folder.join("src/util.ts");
    let old = std::fs::read_to_string(&util).ok();
    let new = format!("{}{added}\n", old.clone().unwrap_or_default());
    if folder.is_absolute() {
        let _ = std::fs::write(&util, &new);
    }
    let line = line.unwrap_or_else(|| u32::try_from(new.lines().count()).unwrap_or(1));
    ToolCall::new(id.into(), "Edit src/util.ts")
        .kind(ToolKind::Edit)
        .status(ToolCallStatus::Completed)
        .locations(vec![ToolCallLocation::new(util.clone()).line(line)])
        .content(vec![ToolCallContent::Diff(
            Diff::new(util, new).old_text(old),
        )])
}

/// Does what the prompt's words say, and puts in `then` what it says
/// right after it answers, if anything.
async fn turn(
    fake: Fake,
    cx: ConnectionTo<Client>,
    prompt: PromptRequest,
    mut steered: mpsc::UnboundedReceiver<String>,
    then: &mut Option<After>,
) -> Result<StopReason, Error> {
    let session = prompt.session_id.clone();
    if let Some(seen) = seen(&prompt.prompt) {
        say(&cx, &session, SessionUpdate::AgentMessageChunk(text(&seen)))?;
    }
    let said = prompt::words_of(&prompt.prompt);
    let said = prompt::past_context(&said).to_owned();
    let words = prompt::asked(&said).to_owned();
    if let Some(over) = refusals::by_file(&fake, &cx, &session, &mut steered).await {
        return over;
    }
    if let Some(asked) = words.strip_prefix("banda call ") {
        let said = SessionUpdate::AgentMessageChunk(text(&banda::call(&session, asked)));
        return say(&cx, &session, said).map(|()| StopReason::EndTurn);
    }
    // Before the words its own words hold: `fails` holds `fail`.
    if words.split_whitespace().any(|word| word == "crew") {
        if !fake.signed_in.load(Ordering::Relaxed) {
            return Err(Error::auth_required());
        }
        return crew::turn(&fake, &cx, &session, &words, then).await;
    }
    if words.contains("sub-agents") {
        if !fake.signed_in.load(Ordering::Relaxed) {
            return Err(Error::auth_required());
        }
        return subagents::turn(&fake, &cx, &session, &words, then).await;
    }
    if words.contains("crash") {
        std::process::exit(1);
    }
    // As Claude Code's adapter refuses a command that would start a
    // conversation the session cannot follow.
    if words.starts_with("/clear") {
        return Err(Error::new(
            -32600,
            "/clear would start a new conversation that this session can't follow.",
        ));
    }
    if words.contains("fail") {
        return Err(Error::internal_error().data("the fake agent was told to fail"));
    }
    if words.contains("flaky") && fake.failed_once.lock().unwrap().insert(words.clone()) {
        return Err(Error::internal_error().data("the fake agent fails this once"));
    }
    if words.contains("sign in") || !fake.signed_in.load(Ordering::Relaxed) {
        return Err(Error::auth_required());
    }
    if tools::doing_of(&words).is_some() {
        return tools::doing(&fake, &cx, &session, words, &mut steered).await;
    }
    if let Some(names) = tools::cat_of(&words) {
        return tools::cat(&fake, &cx, &session, &names);
    }
    if words.contains("silent") {
        return turns::silent(&fake, &cx, &session, &words).await;
    }
    if let Some(refused) = refusals::stopped(&words) {
        return Err(refused);
    }
    if words.contains("limit wait") {
        return turns::limit_wait(&fake, &cx, &session, &mut steered).await;
    }
    if refusals::asks_a_limit(&words, &fake.setup(&session).model) {
        refusals::limit_reached(&cx, &session)?;
        return Err(refusals::over_the_limit(&words));
    }
    if words.contains("warn") && fake.notices.load(Ordering::Relaxed) {
        let notice = Notice::new(NoticeSeverity::Warning, "The model is busy.")
            .description("The Harness tries again.");
        say(&cx, &session, SessionUpdate::Notice(notice))?;
    }
    // The turn a restart cut goes on until the file named is there: its
    // prompt is the engine's `writer::RESTARTED`.
    if words.starts_with("A restart of Banda cut your turn short")
        && let Some(go) = std::env::var_os("FAKE_AGENT_GOES_ON_AT")
        && !fake.until_there(&session, std::path::Path::new(&go)).await
    {
        return Ok(StopReason::Cancelled);
    }
    if words.contains("unhearing") {
        say(
            &cx,
            &session,
            SessionUpdate::AgentMessageChunk(text("working ")),
        )?;
        std::future::pending::<()>().await;
    }
    if words.contains("slow") {
        return turns::slow(&fake, &cx, &session).await;
    }
    if words.contains("toil") {
        // A turn of many calls, as a real one is (see the top).
        let count = words
            .split_whitespace()
            .skip_while(|word| *word != "toil")
            .nth(1)
            .and_then(|word| word.parse().ok())
            .unwrap_or(40);
        return toil::toil(&fake, &cx, &session, count, words.contains("paced")).await;
    }
    if words.contains("pages") {
        // A long run that ends while its Person is away (see the top).
        let go = fake.setup(&session).folder.join("go");
        if !fake.until_there(&session, &go).await {
            return Ok(StopReason::Cancelled);
        }
        let _ = std::fs::remove_file(&go);
        let count = words
            .split_whitespace()
            .skip_while(|word| *word != "pages")
            .nth(1)
            .and_then(|word| word.parse().ok())
            .unwrap_or(30);
        let pages: Vec<String> = (0..count)
            .map(|at| format!("page {at} of {count}"))
            .collect();
        say(
            &cx,
            &session,
            SessionUpdate::AgentMessageChunk(text(&pages.join("\n\n"))),
        )?;
        return Ok(StopReason::EndTurn);
    }
    if words.contains("say nothing") {
        return silence::keep(&fake, &cx, &session, &words).await;
    }
    if words.contains("quit") {
        return Ok(StopReason::Cancelled);
    }
    if words.contains("walk") {
        return tools::walk(&fake, &cx, &session, &mut steered).await;
    }
    if words.contains("wait") {
        return turns::wait(&fake, &cx, &session, &mut steered).await;
    }
    if words.contains("choose") {
        return turns::choose_turn(&fake, &cx, &session, &words).await;
    }
    // Asked for a commit's message, as git.prompt asks (ADR 0034).
    if words.contains("git commit messages") {
        let reply = r#"{"subject": "Change the app", "body": "", "branch": "change-app"}"#;
        say(&cx, &session, SessionUpdate::AgentMessageChunk(text(reply)))?;
        return Ok(StopReason::EndTurn);
    }
    if words.contains("how many turns") {
        return turns::how_many_turns(&fake, &cx, &session);
    }
    if words.contains("which effort") {
        return turns::which_effort(&fake, &cx, &session);
    }
    if words.contains("which settings") {
        return turns::which_settings(&fake, &cx, &session);
    }
    if words.contains("switch yourself later") {
        return turns::switch_yourself_later(&fake, &cx, &session);
    }
    if words.contains("switch yourself") {
        return turns::switch_yourself(&fake, &cx, &session);
    }
    if words.contains("plan done") {
        return turns::plan_done(&fake, &cx, &session);
    }
    if words.contains("steps") {
        return turns::steps(&cx, &session, words.contains("clear"));
    }
    if words.contains("clear") {
        return turns::clear_plan(&cx, &session);
    }
    if let Some(word) = words.strip_prefix("remember ") {
        return turns::remember_word(&fake, &cx, &session, word);
    }
    if words.starts_with("From our discussion, draft ") {
        let reply = text("Keep both layouts until the migration is complete.");
        say(&cx, &session, SessionUpdate::AgentMessageChunk(reply))?;
        return Ok(StopReason::EndTurn);
    }
    if words.contains("what do you remember") {
        return turns::what_do_you_remember(&fake, &cx, &session);
    }
    if words.contains("twice") {
        return turns::twice(&cx, &session);
    }
    if words.contains("background") {
        return background(&fake, &cx, &session, &words, then);
    }
    if words.contains("later") {
        return turns::later(&cx, &session);
    }
    if words.contains("new command") {
        return turns::new_command(&fake, &cx, &session);
    }
    if words.contains("look at the screen") {
        return tools::look_at_screen(&fake, &cx, &session);
    }
    if words.contains("tool images") {
        return tools::tool_images(&cx, &session, &words);
    }
    if words.contains("on disk") {
        // It edits a file with its tool, and its shell makes another, as
        // a real Harness does, in the session's folder.
        let folder = fake.setup(&session).folder;
        let notes = folder.join("notes.md");
        let old = std::fs::read_to_string(&notes).ok();
        let _ = std::fs::write(&notes, "one\n2\nthree\n");
        let _ = std::fs::write(folder.join("made.txt"), "by the shell\n");
        let diff = Diff::new(notes, "one\n2\nthree\n").old_text(old);
        let call = ToolCall::new("edit-1", "Edit notes.md")
            .kind(ToolKind::Edit)
            .status(ToolCallStatus::Completed)
            .content(vec![ToolCallContent::Diff(diff)]);
        say(&cx, &session, SessionUpdate::ToolCall(call))?;
        say(
            &cx,
            &session,
            SessionUpdate::AgentMessageChunk(text("I edited notes.md and ran a script.")),
        )?;
        return Ok(StopReason::EndTurn);
    }
    if words.contains("edit") {
        return tools::edit(&cx, &session);
    }
    if words.contains("run") {
        let how = if words.contains("loud") {
            tools::Run::Loud
        } else if words.contains("at once") {
            tools::Run::AtOnce
        } else {
            tools::Run::Quiet
        };
        tools::run(&fake, &cx, &session, how).await?;
        return Ok(StopReason::EndTurn);
    }
    // Each text block apart, to see a skill sent as Claude Code runs one.
    if words.contains("blocks") {
        return turns::blocks(&cx, &session, &prompt.prompt);
    }
    if words.contains("what did you read") {
        return turns::what_did_you_read(&cx, &session, &prompt.prompt);
    }
    if words.contains("which session") {
        return turns::which_session(&cx, &session);
    }
    if words.contains("which token") {
        return turns::which_token(&cx, &session);
    }
    if words.contains("propose") {
        return tools::propose(&fake, &cx, &session, &words).await;
    }
    // The word itself: "Task", in Banda's line of who writes, holds it too.
    let asked_to = |word: &str| word.trim_matches(|c: char| !c.is_alphanumeric()) == "ask";
    if words.split_whitespace().any(asked_to) {
        return tools::ask(&cx, &session).await;
    }
    say(
        &cx,
        &session,
        SessionUpdate::AgentThoughtChunk(text("Reading the request.")),
    )?;
    for piece in ["You said: ", &said] {
        say(&cx, &session, SessionUpdate::AgentMessageChunk(text(piece)))?;
    }
    Ok(StopReason::EndTurn)
}

fn background(
    fake: &Fake,
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    words: &str,
    then: &mut Option<After>,
) -> Result<StopReason, Error> {
    // A task it started ends after the turn, and it goes on by itself
    // with what the task found, as Claude Code does. `long`, it goes on
    // until it is stopped or a prompt takes it in; `asks`, it asks to
    // run a check first; `quiet`, it never says what that cost, as
    // Codex; `dies`, its process ends; `at once`, it goes on right
    // after its answer, with nothing between; `on cue`, once a file
    // `cue` is in its folder. `detached` runs a command in the
    // background, which ends after the turn, and nothing more.
    // `pending`, its command still runs as it goes on, and it goes on
    // again as the command ends, once a file `ended` is in its folder;
    // with `pause`, 300 ms after the command ended.
    let at_once = words.contains("at once");
    let cue = (words.contains("on cue")).then(|| fake.setup(session).folder.join("cue"));
    let waits = (words.contains("pending")).then(|| fake.setup(session).folder.join("ended"));
    if waits.is_some() {
        crew::command(cx, session, true);
    }
    if words.contains("detached") {
        return turns::background_detached(cx, session);
    }
    let how = turns::Background {
        long: words.contains("long"),
        asks: words.contains("asks"),
        quiet: words.contains("quiet"),
        dies: words.contains("dies"),
        pause: words.contains("pause"),
        waits,
    };
    let goes_on = turns::background_goes_on(fake.clone(), cx.clone(), session.clone(), how);
    say(
        cx,
        session,
        SessionUpdate::AgentMessageChunk(text("Started a task.")),
    )?;
    if at_once {
        *then = Some(Box::pin(goes_on));
    } else {
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            if let Some(cue) = cue {
                while !cue.exists() {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                let _ = std::fs::remove_file(&cue);
            }
            goes_on.await;
        });
    }
    Ok(StopReason::EndTurn)
}

/// Asks a colour as Claude Code asks its questions: the choice, and an
/// "Other" answer beside it. Asked with `drinks`, the colour must be
/// answered. What to reply.
async fn choose(
    cx: &ConnectionTo<Client>,
    session: &SessionId,
    quickly: bool,
    drinks: bool,
    marked: bool,
    previews: bool,
    folder: &std::path::Path,
) -> Result<String, Error> {
    let (asks, sea) = match marked {
        true => {
            // The file its choice names is there, so its path is a link.
            let sea = folder.join("sea.css");
            let _ = std::fs::write(&sea, ":root { --sea: #2a6; }\n");
            (
                format!(
                    "Which colour?\n\n![the mock]({})",
                    folder.join("mock.png").display()
                ),
                format!("Like the sea: `--sea` in {}", sea.display()),
            )
        }
        false => ("Which colour?".to_owned(), "Like the sea".to_owned()),
    };
    let red = folder.join("red.png");
    if previews
        && !red.exists()
        && let Ok(pixel) = {
            use base64::Engine as _;
            base64::engine::general_purpose::STANDARD.decode(PIXEL)
        }
    {
        let _ = std::fs::write(&red, pixel);
    }
    let red = format!("![Red]({})", red.display());
    turns::choose_form(cx, session, asks, sea, red, quickly, drinks, previews).await
}

/// The file that says its Person signed in, when it has an account.
fn account() -> Option<std::path::PathBuf> {
    std::env::var_os("FAKE_AGENT_HOME").map(|home| std::path::Path::new(&home).join("signed-in"))
}

/// Signs in in a terminal, as `claude auth login` does: the Person pastes
/// the code the browser shows. It ends with code 0 when the code is right.
fn sign_in_in_a_terminal() -> ! {
    use std::io::{BufRead, Write};
    let Some(signed_in) = account() else {
        eprintln!("This fake agent has no account: set FAKE_AGENT_HOME.");
        std::process::exit(2);
    };
    print!("Open https://example.invalid/fake-sign-in to sign in.\r\nPaste the code: ");
    let _ = std::io::stdout().flush();
    let mut code = String::new();
    let _ = std::io::stdin().lock().read_line(&mut code);
    if code.trim() != "fake-code" {
        print!("That code is wrong.\r\n");
        std::process::exit(1);
    }
    std::fs::write(&signed_in, "yes").expect("the fake agent's home takes its account");
    print!("Signed in.\r\n");
    std::process::exit(0);
}

/// Writes `said` as JSON in the file `var` names, when it names one: what
/// a test reads of what a session was given.
fn tell_test(var: &str, said: impl FnOnce() -> serde_json::Value) {
    if let Some(file) = std::env::var_os(var) {
        let _ = std::fs::write(file, said().to_string());
    }
}

/// Whether this run lost the sessions of earlier runs.
fn forgets() -> bool {
    std::env::var_os("FAKE_AGENT_FORGETS").is_some()
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    if std::env::args().any(|arg| arg == "--sign-in") {
        sign_in_in_a_terminal();
    }
    if let Some(recording) = std::env::var_os("FAKE_AGENT_REPLAY") {
        let recording = std::path::Path::new(&recording);
        if let Err(error) = replay::replay(recording).await {
            eprintln!(
                "The fake agent cannot replay {}: {error}",
                recording.display()
            );
            std::process::exit(1);
        }
        return Ok(());
    }
    let fake = Fake::default();
    let signed_in = account().is_none_or(|signed_in| signed_in.exists());
    fake.signed_in.store(signed_in, Ordering::Relaxed);
    Agent
        .builder()
        .name("banda-fake-agent")
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: InitializeRequest,
                            responder: Responder<InitializeResponse>,
                            cx: ConnectionTo<Client>| {
                    session::initialize(fake.clone(), request, responder, cx).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: AuthenticateRequest,
                            responder: Responder<AuthenticateResponse>,
                            cx: ConnectionTo<Client>| {
                    match account() {
                        Some(signed_in) if &*request.method_id.0 == "fake-browser" => {
                            std::fs::write(signed_in, "yes")
                                .map_err(|_| Error::internal_error())?;
                            fake.signed_in.store(true, Ordering::Relaxed);
                            responder.respond(AuthenticateResponse::new())?;
                            report(&cx, true)
                        }
                        _ => responder.respond_with_error(Error::invalid_params()),
                    }
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |_request: LogoutRequest,
                            responder: Responder<LogoutResponse>,
                            cx: ConnectionTo<Client>| {
                    let Some(signed_in) = account() else {
                        return responder.respond_with_error(Error::method_not_found());
                    };
                    let _ = std::fs::remove_file(signed_in);
                    fake.signed_in.store(false, Ordering::Relaxed);
                    responder.respond(LogoutResponse::new())?;
                    report(&cx, false)
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: NewSessionRequest,
                            responder: Responder<NewSessionResponse>,
                            cx: ConnectionTo<Client>| {
                    session::new_session(fake.clone(), request, responder, cx).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: ForkSessionRequest,
                            responder: Responder<ForkSessionResponse>,
                            cx: ConnectionTo<Client>| {
                    session::fork_session(fake.clone(), request, responder, cx).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: ResumeSessionRequest,
                            responder: Responder<ResumeSessionResponse>,
                            _cx: ConnectionTo<Client>| {
                    session::resume_session(fake.clone(), request, responder).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: LoadSessionRequest,
                            responder: Responder<LoadSessionResponse>,
                            cx: ConnectionTo<Client>| {
                    session::load_session(fake.clone(), request, responder, cx).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: SetSessionConfigOptionRequest,
                            responder: Responder<SetSessionConfigOptionResponse>,
                            _cx: ConnectionTo<Client>| {
                    session::set_config(fake.clone(), request, responder).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: PromptRequest,
                            responder: Responder<PromptResponse>,
                            cx: ConnectionTo<Client>| {
                    let session = request.session_id.clone();
                    fake.cancelled.lock().unwrap().remove(&session);
                    let (steer, steered) = mpsc::unbounded_channel();
                    fake.running.lock().unwrap().insert(session.clone(), steer);
                    let (fake, turn_cx) = (fake.clone(), cx.clone());
                    // The turn waits on the client, so it runs off the
                    // dispatch loop.
                    cx.spawn(async move {
                        let mut then = None;
                        let ended = turn(fake.clone(), turn_cx, request, steered, &mut then).await;
                        fake.running.lock().unwrap().remove(&session);
                        match ended {
                            Ok(stop) => responder.respond(PromptResponse::new(stop))?,
                            Err(error) => return responder.respond_with_error(error),
                        }
                        // What it says right after its answer follows it.
                        if let Some(then) = then {
                            then.await;
                        }
                        Ok(())
                    })
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: SteeringRequest,
                            responder: Responder<SteeringResponse>,
                            _cx: ConnectionTo<Client>| {
                    session::steer(fake.clone(), request, responder).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            {
                let fake = fake.clone();
                async move |request: CloseSessionRequest,
                            responder: Responder<CloseSessionResponse>,
                            _cx: ConnectionTo<Client>| {
                    session::close_session(fake.clone(), request, responder).await
                }
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |cancel: CancelNotification, _cx: ConnectionTo<Client>| {
                fake.cancelled.lock().unwrap().insert(cancel.session_id);
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .connect_to(Stdio::new())
        .await
}

#[cfg(test)]
mod tests {
    /// The module's rule on the words it acts on (#3505). A word it takes
    /// whole, or first, no ID's part can be.
    #[test]
    fn no_id_spells_a_word_that_makes_it_act() {
        let source = concat!(
            include_str!("main.rs"),
            include_str!("tools.rs"),
            include_str!("turns.rs"),
        );
        let words: Vec<&str> = source
            .split("words.contains(\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert!(words.len() > 10, "{words:?}");
        let spelled: Vec<_> = (words.iter())
            .filter(|word| (word.chars()).all(|c| c.is_ascii_hexdigit() || c == ' ' || c == '-'))
            .collect();
        assert!(spelled.is_empty(), "an ID can spell these: {spelled:?}");
    }
}
