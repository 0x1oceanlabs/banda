use super::*;

/// What a Person asks a real Harness in the recordings: an edit that a
/// supervised Thread asks about first, and a reply.
const EDIT: &str =
    "Add the line `pears` to the end of notes.txt, then say in one sentence what the file holds.";

/// A Thread of a recording: its mode, what a Person sends in it, a turn
/// each, whether the Agent goes on by itself after the last, whether the
/// first Question of a sub-agent is allowed always and not once, and what
/// the Person does once the last is sent.
struct Asked {
    mode: &'static str,
    sends: &'static [&'static str],
    goes_on: bool,
    always: bool,
    steps: &'static [Step],
}

/// What a Person does in a Thread of a recording, once the last is sent.
#[derive(Clone, Copy)]
enum Step {
    /// Once this many of the Thread's sub-agents work and have had a
    /// moment to start what they run, stops its latest turn, then listens
    /// long enough to hear what a sub-agent still does after that.
    StopThreadWhileLanesWork(usize),
    /// Stops the latest turn if it still runs after that many seconds, as
    /// a Codex can keep waiting.
    StopThreadAfter(u64),
    /// Once the turn ended, as Claude ends one that runs a sub-agent in the
    /// background, and that sub-agent has had a moment to start what it
    /// runs, sends this as it works, as Ask Claude about it does
    /// ([`about`]): a turn of its own (#4776).
    SendWhileLanesWork(&'static str),
}

impl World {
    /// Allows each Question in `thread` once, until it has `turns` turns,
    /// or more if a real Harness goes on by itself, none of them runs and
    /// no sub-agent or Crew works; waits up to `limit` for each step. While
    /// `always` holds, the next Question of a sub-agent is allowed always,
    /// and then no more.
    async fn answering(
        &self,
        thread: &Value,
        limit: Duration,
        turns: usize,
        always: &mut bool,
    ) -> ThreadView {
        let done = |v: &ThreadView| {
            v.turns.len() >= turns
                && v.turns
                    .iter()
                    .all(|t| !matches!(t.state, TurnState::Queued | TurnState::Running))
                && !v.subagents.iter().any(|lane| lane.state.works())
                && !v.crews.iter().any(|crew| crew.state.works())
        };
        loop {
            let view = self
                .until_within(limit, thread, |v| open(v).is_some() || done(v))
                .await;
            let Some((question, choices)) = open(&view) else {
                return view;
            };
            let by_sub_agent = asked(&view).is_some_and(|(_, sub)| sub.is_some());
            let choice = if *always && by_sub_agent {
                *always = false;
                choices.iter().find(|c| c.allows && c.always).unwrap()
            } else {
                choices.iter().find(|c| c.allows && !c.always).unwrap()
            };
            let answer = json!({ "item": question, "choice": choice.id });
            self.call(self.person(), "agents.answer", answer)
                .await
                .unwrap();
        }
    }

    /// Has an Agent do [`EDIT`] to a notes.txt that holds "apples" in a
    /// supervised Thread, allowing each Question once, and waits up to
    /// `limit` for each step.
    async fn edit(&self, limit: Duration) -> ThreadView {
        let project = self.kernel.project(self.project).await.unwrap();
        std::fs::write(project.folder().join("notes.txt"), "apples\n").unwrap();
        let params = json!({
            "harness": self.harness,
            "text": EDIT,
            "settings": { "mode": "supervised" },
        });
        let sent = self
            .call(self.person(), "agents.send", params)
            .await
            .unwrap();
        self.answering(&sent["task"], limit, 1, &mut false).await
    }
}

/// `text` with its `{about}` written as Ask Claude about it writes it for
/// the Thread's first sub-agent in `view`, "(about sub-agent 'Reviewer')"
/// (ADR 0103, decision 25): its role, or its title for Claude's
/// `general-purpose`, as `lanes::label` names it.
fn about(text: &str, view: &ThreadView) -> String {
    let Some(lane) = view.subagents.first() else {
        return text.to_owned();
    };
    let role = lane
        .role
        .as_deref()
        .filter(|role| *role != "general-purpose");
    let label = role.unwrap_or(&lane.title);
    text.replace("{about}", &format!("(about sub-agent '{label}')"))
}

/// The recording of `harness` doing [`EDIT`].
fn recording(harness: &str) -> PathBuf {
    recorded_file(&format!("{harness}-edit"))
}

/// The recording `tests/recordings/<name>.jsonl`.
fn recorded_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/recordings/{name}.jsonl"))
}

/// Whether a sub-agent's own work, `own`, is one tool that reads `file`,
/// however the model chose to, then `report`: a tool's row names the
/// replay's own folder, which each run makes anew.
fn reads(own: &[String], file: &str, report: &str) -> bool {
    matches!(own, [tool, said]
        if tool.starts_with("tool: ") && tool.contains(file) && tool.ends_with("(Done)")
            && *said == format!("message: {report}"))
}

/// Starts the real Claude Code and Codex adapters on the Person's own CLIs
/// and asks what they run and who is signed in; no model is called. Run it
/// by hand: `cargo test -p banda-agents --test agents real -- --ignored
/// --nocapture`. Once `pnpm --filter @banda/harnesses-adapters build` has
/// built them, these real runs go through the adapters Banda carries, on
/// the `node` on PATH or `BANDA_NODE`, as `banda serve` finds them in a
/// checkout; without, `npx` fetches them.
#[tokio::test]
#[ignore = "starts the real adapters"]
async fn the_real_harnesses_say_what_they_run_and_who_is_signed_in() {
    let program = std::env::current_exe().unwrap();
    let here = banda_harnesses::carried::Here {
        program: &program,
        app: "banda-local",
        checkout: true,
    };
    let carried = banda_harnesses::carried::Carried::find(&here);
    println!("carried: {carried:?}");
    let known = Harnesses::known();
    known.carry(carried);
    let real = ["claude", "codex"].map(|id| known.find(id).unwrap().clone());
    let fake = Harness {
        id: "fake".into(),
        name: "Fake".into(),
        short: None,
        command: fake_agent().display().to_string(),
        enabled: true,
        retired: None,
        login: None,
        named_at: None,
        args: Vec::new(),
        env: Default::default(),
        cli: None,
        of: None,
        kind: Default::default(),
        person: None,
        url: None,
        mark: None,
        icon: None,
        colour: None,
        shadows: None,
        carried: None,
        record: None,
        cwd: None,
        holes: Holes::default(),
        credentials: Default::default(),
    };
    let harnesses = Harnesses::new([vec![fake], real.to_vec()].concat());
    let root = tempfile::tempdir().unwrap();
    let world = World::new_with(root.path(), Agents::new(harnesses)).await;
    for harness in ["claude", "codex"] {
        let account = world.account_of(harness).await;
        println!("{harness}: {account:#?}");
        let account = account.unwrap();
        assert!(account["cli"]["version"].is_string(), "{account}");
        assert!(account["adapter"]["version"].is_string(), "{account}");
    }
}

/// Records the real Claude Code and Codex doing [`EDIT`] in a supervised
/// Thread, allowed once, into `tests/recordings/<harness>-edit.jsonl`,
/// with who is signed in and the Person's home folder written out. It
/// calls the models, which costs money: run it by hand when an adapter
/// changes, `cargo test -p banda-agents --test agents record --
/// --ignored --nocapture`, and read the files before committing them.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn record_the_real_harnesses_editing_a_file() {
    for harness in ["claude", "codex"] {
        let (raw, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let world = World::recording(root.path(), harness, raw.path()).await;
        let view = world.edit(Duration::from_secs(300)).await;
        println!("{harness}: {:#?}", texts(&view));
        std::fs::write(recording(harness), world.scrubbed(raw.path()).await).unwrap();
    }
}

/// The files the sub-agents read in the recordings, and the line each
/// holds.
const FILES: [(&str, &str); 3] = [("a.txt", "alpha"), ("b.txt", "bravo"), ("c.txt", "charlie")];

/// A recording of sub-agents: its file in `tests/recordings`, its
/// Harness, and its Threads, one after the other. Each Thread runs on the
/// Harness's least model and effort ([`least`]).
struct SubAgents {
    file: &'static str,
    harness: &'static str,
    threads: &'static [Asked],
}

/// What the real Harnesses are asked to do with sub-agents, as Banda
/// declares them (ADR 0103, Plan step 1, item 10).
const DECLARED: [&SubAgents; 4] = [&CLAUDE_LANES, &CODEX_LANES, &CLAUDE_MESSAGE, &CLAUDE_CREW];

/// Claude Code's Crews (ADR 0103, step 4): a Workflow of three phases,
/// supervised, which asks before it starts, logs after each phase, calls
/// eighteen agents at once in its second so some may wait, and whose last
/// agent's command asks between turns; Claude goes on by itself once it
/// ends. Then one with Full access whose script throws after its first
/// phase; Claude goes on by itself after that one too.
const CLAUDE_CREW: SubAgents = SubAgents {
    file: "claude-crew",
    harness: "claude",
    threads: &[
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'scan-fix-verify', \
                      description: 'Read, print and write small files', phases: [\n  { title: \
                      'Scan', detail: 'read a.txt and b.txt' },\n  { title: 'Fix', detail: \
                      'eighteen agents print the files' },\n  { title: 'Verify', detail: \
                      'write d.txt' },\n] }\nphase('Scan')\nconst scanned = await parallel([\n  \
                      () => agent('Read a.txt and answer with its first line only.', { label: \
                      'read a', model: 'haiku', effort: 'low' }),\n  () => agent('Read b.txt \
                      and answer with its first line only.', { label: 'read b', model: 'haiku', \
                      effort: 'low' }),\n])\nlog('scanned ' + scanned.length + ' files')\n\
                      phase('Fix')\nconst names = ['a.txt', 'b.txt', 'c.txt']\nconst printed = \
                      await parallel(Array.from({ length: 18 }, (_, i) => () => agent('Run `cat ' \
                      + names[i % 3] + '` with Bash and answer with its output only.', { label: \
                      'cat ' + (i + 1), model: 'haiku', effort: 'low' })))\nlog('printed ' + \
                      printed.filter(Boolean).length + ' files')\nphase('Verify')\nconst wrote = \
                      await agent('Run `echo delta > d.txt` with Bash, then answer `done` \
                      only.', { label: 'write d', model: 'haiku', effort: 'low' })\n\
                      log('verified')\nreturn [scanned.join(', '), wrote].join('; ')\n```",
            ],
            goes_on: true,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'scan-then-throw', \
                      description: 'Read a file, then fail', phases: [\n  { title: 'Scan', \
                      detail: 'read c.txt' },\n  { title: 'Never', detail: 'not reached' },\n] \
                      }\nphase('Scan')\nconst line = await agent('Read c.txt and answer with \
                      its first line only.', { label: 'read c', model: 'haiku', effort: 'low' \
                      })\nlog('scanned')\nthrow new Error('stopped after Scan on purpose')\n```",
            ],
            goes_on: true,
            always: false,
            steps: &[],
        },
    ],
};

/// Claude Code's sub-agents in lanes: three at once in the foreground; one
/// in the background; one that starts its own; one whose command asks and
/// is allowed always, then the same command by another sub-agent and by
/// Claude itself; and two in the foreground with one in the background,
/// stopped by the Thread's Stop as they work.
const CLAUDE_LANES: SubAgents = SubAgents {
    file: "claude-lanes",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &["Call the Agent tool three times in one message, each with \
                     run_in_background false and model haiku: one reads a.txt, one b.txt, one \
                     c.txt, and each answers with that file's first line only. Then answer \
                     with the three lines, comma-separated, and nothing else."],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     reads a.txt and answers with its first line only. Answer `started` at \
                     once; when it is done, answer with what it said, and nothing else.",
            ],
            goes_on: true,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background false and model haiku, \
                     and have that sub-agent call the Agent tool itself, once, with \
                     run_in_background false and model haiku, for a sub-agent that reads \
                     b.txt and answers with its first line only. Then answer with what came \
                     back, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Agent tool once with run_in_background false and model \
                     haiku: it runs `echo delta > d.txt` with Bash and answers `done`. Then \
                     answer with what it said, and nothing else.",
                "Call the Agent tool once with run_in_background false and model \
                     haiku: it runs the same command, `echo delta > d.txt`, with Bash and \
                     answers `done`. Then run that command yourself with Bash, and answer \
                     with what the sub-agent said, and nothing else.",
            ],
            goes_on: false,
            always: true,
            steps: &[],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool three times in one message, each with model haiku: \
                     two with run_in_background false and one with run_in_background true. \
                     Each runs `python3 -c \"import time; time.sleep(60)\"` with Bash and \
                     answers `slept`. Then answer with what they said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadWhileLanesWork(3)],
        },
    ],
};

/// Claude Code goes on with its sub-agents by SendMessage, as Ask Claude
/// about it has it do (ADR 0103, decision 25): one in the background, told
/// more by a message steered into the turn as it works; and one in the
/// foreground, told more in a turn of its own once it is done.
const CLAUDE_MESSAGE: SubAgents = SubAgents {
    file: "claude-message",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     runs `python3 -c \"import time; time.sleep(30)\"` with Bash, then reads \
                     a.txt and answers with its first line only. Answer `started` at once; \
                     when it is done, answer with what it said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::SendWhileLanesWork(
                "{about} Use SendMessage to tell it to read b.txt too and answer with both \
                     first lines, comma-separated. When it is done, answer with what it said, \
                     and nothing else.",
            )],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool once with run_in_background false and model haiku: it \
                     reads a.txt and answers with its first line only. Then answer with what \
                     it said, and nothing else.",
                "{about} Use SendMessage to have it read c.txt too and answer with that \
                     file's first line only. When it is done, answer with what it said, and \
                     nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
    ],
};

/// Codex's sub-agents in lanes: two named ones, one of which asks,
/// supervised; and a slow one the Thread's Stop stops as it works.
const CODEX_LANES: SubAgents = SubAgents {
    file: "codex-lanes",
    harness: "codex",
    threads: &[
        Asked {
            mode: "supervised",
            sends: &[
                "I explicitly ask you to delegate: call spawn_agent twice now, in parallel, \
                     with the task names read_e and write_f. Do not read the file or run \
                     the command yourself: only they may. read_e: read a.txt and answer with \
                     its one line only. write_f: run the shell command `touch d.txt`; the \
                     sandbox is read-only, so run it with escalated permissions \
                     (sandbox_permissions require_escalated), which asks me for approval; \
                     then answer done. Then wait for both with wait_agent and answer me with \
                     their two answers on one line, nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadAfter(120)],
        },
        Asked {
            mode: "full_access",
            sends: &[
                "I explicitly ask you to delegate: call spawn_agent now, with the task name \
                     slow_g. The slow command below must run inside that spawned child: do \
                     not run it yourself, in any tool of yours; only the child may. slow_g: \
                     run `python3 -c \"import time; time.sleep(60)\"` with your shell tool \
                     and answer `slept`. Then wait for it with wait_agent and answer me with \
                     what it said, nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[Step::StopThreadWhileLanesWork(1)],
        },
    ],
};

/// Claude Code's Agent tool three at once in the foreground, one in the
/// background and one that starts its own, with Full access; then one
/// whose command asks first, supervised. This and the two below were
/// recorded before Banda declared sub-agents and stay for their replays:
/// they pin an adapter that ignores the declaration, as a replay does not
/// compare `initialize`.
const CLAUDE_SUB_AGENTS: SubAgents = SubAgents {
    file: "claude-subagents",
    harness: "claude",
    threads: &[
        Asked {
            mode: "full_access",
            sends: &[
                "Call the Agent tool three times in one message, each with \
                     run_in_background false and model haiku: one reads a.txt, one b.txt, one \
                     c.txt, and each answers with that file's first line only. Then answer \
                     with the three lines, comma-separated, and nothing else.",
                "Call the Agent tool once with run_in_background true and model haiku: it \
                     reads a.txt and answers with its first line only. Answer `started` at \
                     once; when it is done, answer with what it said, and nothing else.",
                "Call the Agent tool once with run_in_background false and model haiku, \
                     and have that sub-agent call the Agent tool itself, once, with \
                     run_in_background false and model haiku, for a sub-agent that reads \
                     b.txt and answers with its first line only. Then answer with what came \
                     back, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
        Asked {
            mode: "supervised",
            sends: &[
                "Call the Agent tool once with run_in_background false and model \
                          haiku: it runs `echo delta > d.txt` with Bash and answers `done`. \
                          Then answer with what it said, and nothing else.",
            ],
            goes_on: false,
            always: false,
            steps: &[],
        },
    ],
};

/// A small Workflow, supervised: it asks before it starts, and its second
/// agent's command asks too.
const CLAUDE_WORKFLOW: SubAgents = SubAgents {
    file: "claude-workflow",
    harness: "claude",
    threads: &[Asked {
        mode: "supervised",
        sends: &[
            "Call the Workflow tool with this script, then answer `launched` and \
                      nothing else:\n\n```js\nexport const meta = { name: 'two-agents', \
                      description: 'Read a file, write a file', phases: [{ title: 'Work' }] }\n\
                      phase('Work')\nconst lines = await parallel([\n  () => agent('Read \
                      a.txt and answer with its first line only.', { label: 'a', model: \
                      'haiku' }),\n  () => agent('Run `echo delta > d.txt` with Bash, then \
                      answer `done` only.', { label: 'd', model: 'haiku' }),\n])\nreturn \
                      lines.join(', ')\n```",
        ],
        goes_on: true,
        always: false,
        steps: &[],
    }],
};

/// Codex spawns two and waits for both, with Full access.
const CODEX_SUB_AGENTS: SubAgents = SubAgents {
    file: "codex-subagents",
    harness: "codex",
    threads: &[Asked {
        mode: "full_access",
        sends: &[
            "Spawn two sub-agents: one reads a.txt, one reads b.txt, and each \
                      answers with that file's first line only. Wait for both, then answer \
                      with the two lines, comma-separated, and nothing else.",
        ],
        goes_on: false,
        always: false,
        steps: &[],
    }],
};

/// The least model and effort `harness` offers, so a recording costs
/// little.
fn least(harness: &str) -> Value {
    match harness {
        "claude" => json!({ "model": "haiku", "effort": "low" }),
        _ => json!({ "model": "gpt-6-luna", "reasoning_effort": "low" }),
    }
}

/// Records the real Claude Code and Codex at work with sub-agents, as
/// [`DECLARED`] asks, each into its `tests/recordings/<file>.jsonl`,
/// with who is signed in and the Person's home folder written out;
/// `BANDA_RECORD=<file>` records only that one. It calls the models,
/// which costs money: run it by hand when an adapter changes,
/// `cargo test -p banda-agents --test agents
/// record_the_real_harnesses_with_sub_agents -- --ignored --nocapture`,
/// and read the files before committing them. The recordings from before
/// the declaration stay as they are: this cannot record them again. With
/// `BANDA_RECORD_RAW` naming a folder, what the Harness said unscrubbed is
/// kept there, so a recording whose scrub refuses it is not lost: never
/// commit that folder. With `BANDA_RECORD_FROM` naming such a folder,
/// nothing is asked of the models: what it keeps is scrubbed again.
#[tokio::test]
#[ignore = "calls the real models, which costs money"]
async fn record_the_real_harnesses_with_sub_agents() {
    let only = std::env::var("BANDA_RECORD").ok();
    let from = std::env::var_os("BANDA_RECORD_FROM").map(PathBuf::from);
    let kept = from
        .clone()
        .or_else(|| std::env::var_os("BANDA_RECORD_RAW").map(PathBuf::from));
    for recorded in DECLARED
        .iter()
        .filter(|r| only.as_deref().is_none_or(|o| o == r.file))
    {
        let (raw, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let raw = match &kept {
            Some(kept) => kept.join(recorded.file),
            None => raw.path().to_owned(),
        };
        std::fs::create_dir_all(&raw).unwrap();
        let raw = raw.as_path();
        let world = World::recording(root.path(), recorded.harness, raw).await;
        let views = match from {
            Some(_) => Vec::new(),
            None => world.sub_agents(recorded, Duration::from_secs(600)).await,
        };
        for view in views {
            println!("{}: {:#?}", recorded.file, texts(&view));
            println!("{}: {:#?}", recorded.file, view.subagents);
            println!("{}: {:#?}", recorded.file, view.crews);
        }
        std::fs::write(recorded_file(recorded.file), world.scrubbed(raw).await).unwrap();
    }
}

impl World {
    /// A Project whose new Threads start on the real `harness`, which
    /// writes down what it says in `raw`.
    async fn recording(root: &Path, harness: &str, raw: &Path) -> World {
        let mut entry = Harnesses::known().find(harness).unwrap().clone();
        entry.record = Some(raw.to_owned());
        let agents = Agents::new(Harnesses::new(vec![entry]));
        World::new_on(root, agents, harness).await
    }

    /// What the Harness said in `raw` while it worked, with who is signed
    /// in and the Person's home folder written out.
    async fn scrubbed(&self, raw: &Path) -> String {
        let account = self.account_of(&self.harness).await.unwrap();
        let who = &account["signed_in_as"];
        let email = who["email"]
            .as_str()
            .expect("the Harness says who is signed in");
        let home = std::env::var("HOME").unwrap();
        // The folder Claude Code names after it, each other sign a dash.
        let slug = home.replace(|c: char| !c.is_alphanumeric(), "-");
        // Where the Person keeps a Harness's own state, when it is not
        // that Harness's default, before the home folder it may be in.
        let claude = std::env::var("CLAUDE_CONFIG_DIR").ok();
        let codex = std::env::var("CODEX_HOME").ok();
        let private = [
            (who["organization"].as_str(), "Example Org"),
            (Some(email), "person@example.invalid"),
            (claude.as_deref(), "/home/person/.claude"),
            (codex.as_deref(), "/home/person/.codex"),
            (Some(slug.as_str()), "-home-person"),
            (Some(home.as_str()), "/home/person"),
        ];
        let recorded = std::fs::read_dir(raw)
            .unwrap()
            .map(|file| std::fs::read_to_string(file.unwrap().path()).unwrap())
            .find(|text| text.contains("\"session/prompt\""))
            .expect("a recording of the turn");
        let scrubbed = private
            .iter()
            .filter_map(|(was, is)| Some((was.filter(|w| !w.is_empty())?, is)))
            .fold(
                joined_replies(&without_personal_setup(&recorded)),
                |text, (was, is)| text.replace(was, is),
            );
        let left = private.iter().filter_map(|(was, _)| *was);
        for was in left.filter(|was| !was.is_empty()) {
            assert!(!scrubbed.contains(was), "the recording still names it");
        }
        // A user's and a machine's names have no shape to look for, so
        // only the machine that records can tell.
        for name in [std::env::var("USER").ok(), this_machine()]
            .into_iter()
            .flatten()
            .filter(|name| !name.is_empty())
        {
            assert!(!names(&scrubbed, &name), "the recording names this machine");
        }
        scrubbed
    }

    /// Has the Agent do what `recorded` asks, in [`FILES`], allowing each
    /// Question once unless [`Asked::always`] says otherwise, and waits up
    /// to `limit` for each step: each Thread as it is once it is done.
    async fn sub_agents(&self, recorded: &SubAgents, limit: Duration) -> Vec<ThreadView> {
        let project = self.kernel.project(self.project).await.unwrap();
        for (name, line) in FILES {
            std::fs::write(project.folder().join(name), format!("{line}\n")).unwrap();
        }
        let mut views = Vec::new();
        for asked in recorded.threads {
            let (first, rest) = asked.sends.split_first().unwrap();
            let params = json!({
                "text": first,
                "harness": self.harness,
                "settings": { "mode": asked.mode, "options": least(recorded.harness) },
            });
            let sent = self
                .call(self.person(), "agents.send", params)
                .await
                .unwrap();
            let thread = &sent["task"];
            let mut always = asked.always;
            for (n, text) in rest.iter().enumerate() {
                let view = self.answering(thread, limit, n + 1, &mut always).await;
                self.send(Some(thread), &about(text, &view)).await;
            }
            let turns = asked.sends.len();
            for step in asked.steps {
                self.stepping(*step, thread, turns, limit, &mut always)
                    .await;
            }
            let mut view = self.answering(thread, limit, turns, &mut always).await;
            if asked.goes_on {
                // The turn the Agent opens by itself.
                view = self.answering(thread, limit, turns + 1, &mut always).await;
            }
            views.push(view);
        }
        views
    }

    /// Does `step` in `thread`, whose last send opened turn number `turns`.
    async fn stepping(
        &self,
        step: Step,
        thread: &Value,
        turns: usize,
        limit: Duration,
        always: &mut bool,
    ) {
        match step {
            Step::StopThreadWhileLanesWork(n) => {
                let working = |v: &ThreadView| {
                    (v.subagents.iter())
                        .filter(|lane| lane.state.works())
                        .count()
                        >= n
                };
                self.until_within(limit, thread, working).await;
                tokio::time::sleep(patience(limit, 8)).await;
                let view = self.thread(thread).await;
                let latest = json!(view.turns.last().expect("the turn it sent").id);
                self.on_turn("agents.stop", &latest).await.unwrap();
                // What a sub-agent that outlives the Stop does comes after
                // it: it sleeps for a minute at most.
                tokio::time::sleep(patience(limit, 75)).await;
            }
            Step::SendWhileLanesWork(text) => {
                let working = |v: &ThreadView| {
                    v.turns.iter().all(|turn| !turn.state.ongoing())
                        && v.subagents.iter().any(|lane| lane.state.works())
                };
                let view = self.until_within(limit, thread, working).await;
                tokio::time::sleep(patience(limit, 5)).await;
                self.send(Some(thread), &about(text, &view)).await;
            }
            Step::StopThreadAfter(secs) => {
                // Not cut short for a replay: its turn ends as recorded, and
                // a Stop its recording does not hold would derail it.
                tokio::select! {
                    _ = self.answering(thread, limit, turns, always) => {}
                    _ = tokio::time::sleep(Duration::from_secs(secs)) => {
                        let view = self.thread(thread).await;
                        let latest = view.turns.last().expect("the turn it sent");
                        if matches!(latest.state, TurnState::Queued | TurnState::Running) {
                            // It may have ended just now: then it is refused.
                            let _ = self.on_turn("agents.stop", &json!(latest.id)).await;
                        }
                    }
                }
            }
        }
    }
}

/// How long a replay waits for each step.
const REPLAY: Duration = Duration::from_secs(10);

/// What a recording waits `secs` for. A replay waits for nothing: its
/// frames have no time to pass.
fn patience(limit: Duration, secs: u64) -> Duration {
    match limit == REPLAY {
        true => Duration::ZERO,
        false => Duration::from_secs(secs),
    }
}

/// Claude Code leaves plan mode by asking to, with the plan: the Question
/// carries it. It calls the model, which costs money: run it by hand when
/// the adapter changes, `cargo test -p banda-agents --test agents
/// claude_asks -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "calls the real model, which costs money"]
async fn claude_asks_to_carry_out_its_plan_with_the_plan() {
    let known = Harnesses::known();
    let agents = Agents::new(Harnesses::new(vec![known.find("claude").unwrap().clone()]));
    let root = tempfile::tempdir().unwrap();
    let world = World::new_on(root.path(), agents, "claude").await;
    let project = world.kernel.project(world.project).await.unwrap();
    std::fs::write(project.folder().join("notes.txt"), "apples\n").unwrap();
    let params = json!({
        "harness": "claude",
        "text": "Plan how to add a line \"pears\" to notes.txt, in two steps at most.",
        "settings": { "mode": "supervised", "plan": true },
    });
    let sent = world
        .call(world.person(), "agents.send", params)
        .await
        .unwrap();
    let (thread, turn) = (&sent["task"], &sent["turn"]);
    loop {
        let view = world
            .until_within(Duration::from_secs(300), thread, |v| {
                open(v).is_some() || !ongoing(v, turn)
            })
            .await;
        let Some((question, choices)) = open(&view) else {
            panic!("the turn ended without asking: {:#?}", texts(&view));
        };
        let plan = view.items.iter().find_map(|item| match &item.body {
            Body::Question { plan, .. } if item.id == question => plan.clone(),
            _ => None,
        });
        // No to the plan ends the turn, with nothing changed.
        let choice = match &plan {
            Some(_) => choices.iter().find(|c| !c.allows).unwrap(),
            None => choices.iter().find(|c| c.allows && !c.always).unwrap(),
        };
        let answer = json!({ "item": question, "choice": choice.id });
        world
            .call(world.person(), "agents.answer", answer)
            .await
            .unwrap();
        if let Some(plan) = plan {
            println!("{plan}");
            assert!(plan.contains("pears"), "the plan is the one asked for");
            return;
        }
    }
}

/// The commands Claude Code and Codex have of their own. What else they
/// list are the Person's skills and plugins.
const OWN_COMMANDS: [&str; 8] = [
    "compact", "context", "init", "mcp", "model", "plan", "review", "status",
];

/// What a recording keeps of the account that is signed in.
const ACCOUNT: [&str; 3] = ["email", "organization", "plan"];

/// `recorded` without the Person's skills, plugins and agents, or what a
/// Harness says of its account beyond [`ACCOUNT`]: each list of commands
/// cut to [`OWN_COMMANDS`], Claude Code's `agent` option to its default,
/// and no `detail` on an auth status.
/// `recorded` with each reply's pieces in a row joined into its first: a
/// path the Agent writes may come split across them, and only whole it is
/// written out.
fn joined_replies(recorded: &str) -> String {
    let piece = |entry: &Value| {
        let update = entry.pointer("/frame/params/update")?;
        (update["sessionUpdate"] == "agent_message_chunk" && update["content"]["type"] == "text")
            .then(|| {
                (
                    entry["frame"]["params"]["sessionId"].clone(),
                    update["messageId"].clone(),
                )
            })
    };
    let mut lines: Vec<Value> = Vec::new();
    for line in recorded.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        if let (Some(last), Some(of)) = (lines.last_mut(), piece(&entry))
            && piece(last) == Some(of)
        {
            let more = entry.pointer("/frame/params/update/content/text").cloned();
            let text = last
                .pointer_mut("/frame/params/update/content/text")
                .unwrap();
            let joined = format!(
                "{}{}",
                text.as_str().unwrap_or(""),
                more.unwrap().as_str().unwrap_or("")
            );
            *text = Value::String(joined);
            continue;
        }
        lines.push(entry);
    }
    let mut joined: String = lines.iter().map(|entry| format!("{entry}\n")).collect();
    if !recorded.ends_with('\n') {
        joined.pop();
    }
    joined
}

fn without_personal_setup(recorded: &str) -> String {
    recorded
        .lines()
        .map(|line| {
            let mut entry: Value = serde_json::from_str(line).unwrap();
            let frame = &mut entry["frame"];
            let status = frame.pointer_mut("/params/authStatus");
            if let Some(status) = status.and_then(Value::as_object_mut) {
                status.remove("detail");
                if let Some(account) = status.get_mut("account").and_then(Value::as_object_mut) {
                    account.retain(|key, _| ACCOUNT.contains(&key.as_str()));
                }
            }
            if let Some(update) = frame.pointer_mut("/params/update")
                && update["sessionUpdate"] == "available_commands_update"
                && let Some(commands) = update.get_mut("availableCommands")
                && let Some(commands) = commands.as_array_mut()
            {
                commands.retain(|c| OWN_COMMANDS.contains(&c["name"].as_str().unwrap_or("")));
            }
            for at in ["/result/configOptions", "/params/update/configOptions"] {
                let options = frame.pointer_mut(at).and_then(Value::as_array_mut);
                for option in options.into_iter().flatten() {
                    if option["id"] == "agent"
                        && let Some(choices) = option.get_mut("options")
                        && let Some(choices) = choices.as_array_mut()
                    {
                        choices.retain(|c| c["value"] == "default");
                    }
                }
            }
            entry.to_string() + "\n"
        })
        .collect()
}

#[test]
fn the_recordings_hold_no_personal_setup() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let frames = |text: &str| -> Vec<Value> {
            text.lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect()
        };
        assert_eq!(frames(&without_personal_setup(&text)), frames(&text));
        let found = personal_in(&text);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
    }
}

/// Folders of a Person's other than under `/home`, which
/// [`personal_in`] reads apart.
const FOLDERS: [&str; 6] = [
    "/Users/",
    "C:\\Users",
    "/root/",
    "~/.local",
    "~/.config",
    "-Users-",
];

/// How a token starts.
const TOKENS: [&str; 3] = ["sk-ant-", "sk-proj-", "Bearer "];

/// What holds a credential or an account's ID, in lower case.
const CREDENTIALS: [&str; 7] = [
    "access_token",
    "refresh_token",
    "id_token",
    "cookie",
    "accountid",
    "account_id",
    "organizationid",
];

/// What in `text`, the lines of a recording, may name a Person or be a
/// secret: the kind of each, not the thing, which a test's output would
/// publish. None if it is clean.
fn personal_in(text: &str) -> Vec<String> {
    let email = |word: &&str| word.contains('@') && word.contains('.') && !word.starts_with('@');
    let mut found: Vec<String> = text
        .split(|c: char| c == '"' || c.is_whitespace())
        .filter(email)
        .filter(|word| *word != "person@example.invalid")
        .map(|_| "an email".to_owned())
        .collect();
    // Every home folder is the Person's, written out, and so is the
    // folder Claude Code names after it.
    for (mark, ends) in [("/home/", ['/', '"', '\\']), ("-home-", ['-', '"', '/'])] {
        let others =
            (text.split(mark).skip(1)).filter(|rest| rest.split(ends).next() != Some("person"));
        found.extend(others.map(|_| format!("a folder: {mark}")));
    }
    for line in text.lines() {
        let entry: Value = serde_json::from_str(line).unwrap();
        personal_value(&entry, "", &mut found);
    }
    found
}

/// [`personal_in`] for `value`, found under `key`.
fn personal_value(value: &Value, key: &str, found: &mut Vec<String>) {
    let credential = |text: &str| {
        let text = text.to_lowercase();
        CREDENTIALS.iter().any(|name| text.contains(name))
    };
    match value {
        Value::String(text) => {
            // Codex's own agents are named `/root/<task>`.
            let folders = (FOLDERS.iter()).filter(|at| key != "agentPath" || **at != "/root/");
            found.extend(
                folders
                    .filter(|at| text.contains(**at))
                    .map(|at| format!("a folder: {at}")),
            );
            found.extend(
                (TOKENS.iter())
                    .filter(|start| text.contains(**start))
                    .map(|start| format!("a token: {start}")),
            );
            let base64url = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
            if (text.match_indices("eyJ"))
                .any(|(at, _)| text[at..].chars().take_while(base64url).count() >= 16)
            {
                found.push("a token: JWT".to_owned());
            }
            if text.starts_with("org_") && text != "org_level_disabled" {
                found.push("an organization's ID".to_owned());
            }
            if credential(text) {
                found.push("a credential, named in a value".to_owned());
            }
        }
        Value::Array(items) => {
            for item in items {
                personal_value(item, key, found);
            }
        }
        Value::Object(fields) => {
            for (name, field) in fields {
                if credential(name) {
                    found.push("a credential, named in a key".to_owned());
                }
                if name == "authStatus" {
                    personal_status(field, found);
                }
                personal_value(field, name, found);
            }
        }
        _ => {}
    }
}

/// [`personal_in`] for an auth status: only what [`ACCOUNT`] names, its
/// organization written out, and no `detail`.
fn personal_status(status: &Value, found: &mut Vec<String>) {
    if status.get("detail").is_some() {
        found.push("an auth status's detail".to_owned());
    }
    let account = status.get("account").and_then(Value::as_object);
    for (name, field) in account.into_iter().flatten() {
        let written_out = name != "organization" || field == "Example Org";
        if !ACCOUNT.contains(&name.as_str()) || !written_out {
            found.push(format!("an account's {name}"));
        }
    }
}

/// The name of this machine, if it says one.
fn this_machine() -> Option<String> {
    let out = std::process::Command::new("hostname").output().ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

#[test]
fn a_recording_that_names_a_person_or_holds_a_secret_is_refused() {
    let line = |frame: Value| json!({ "to": "client", "frame": frame }).to_string();
    let says = |value: &str| line(json!({ "text": value }));
    let status = |status: Value| line(json!({ "params": { "authStatus": status } }));
    let refused = [
        says("someone@example.com"),
        says("/home/someone/notes"),
        says("/Users/someone/notes"),
        says("C:\\Users\\someone"),
        says("/root/notes"),
        says("~/.local/state/harness"),
        says("~/.config/harness"),
        says("/home/person/.claude/projects/-home-someone-Banda/x.jsonl"),
        says("-Users-someone-Banda"),
        says("sk-ant-key"),
        says("sk-proj-key"),
        says("eyJhbGciOiJIUzI1NiJ9.e30.mark"),
        says("Bearer key"),
        says("org_01abc"),
        says("the access_token"),
        says("the refresh_token"),
        says("the id_token"),
        says("a Cookie"),
        says("the accountId"),
        says("the account_id"),
        says("the organizationId"),
        line(json!({ "access_token": "key" })),
        line(json!({ "accountId": "key" })),
        status(json!({ "account": { "name": "Someone" } })),
        status(json!({ "account": { "organization": "Someone's Company" } })),
        status(json!({ "detail": "Someone" })),
    ];
    for line in refused {
        assert!(!personal_in(&line).is_empty(), "{line}");
    }
    let clean = [
        says("/home/person/.claude/projects/-home-person-Banda/x.jsonl"),
        says("org_level_disabled"),
        line(json!({ "agentPath": "/root/read_a" })),
        status(json!({ "account": {
            "email": "person@example.invalid",
            "organization": "Example Org",
            "plan": "max",
        } })),
    ];
    for line in clean {
        assert_eq!(personal_in(&line), Vec::<String>::new(), "{line}");
    }
    let said =
        status(json!({ "detail": "Someone", "account": { "plan": "max", "name": "Someone" } }));
    assert_eq!(
        personal_in(&without_personal_setup(&said)),
        Vec::<String>::new(),
        "the scrubber cuts them"
    );
    assert!(names("at someone's", "someone") && !names("handsomeones", "someone"));
}

/// The fake agent playing the recording `tests/recordings/<name>.jsonl`.
fn playing(name: &str) -> Agents {
    let path = recorded_file(name);
    Agents::new(harnesses_with(&[(
        "FAKE_AGENT_REPLAY",
        path.to_str().unwrap(),
    )]))
}

impl World {
    /// [`edit`](World::edit) as the recording of `harness` says it went,
    /// and the Project's folder.
    async fn replay_edit(root: &Path, harness: &str) -> (World, ThreadView, PathBuf) {
        let world = World::new_with(root, playing(&format!("{harness}-edit"))).await;
        let view = world.edit(Duration::from_secs(10)).await;
        let project = world.kernel.project(world.project).await.unwrap();
        let folder = project.folder().to_owned();
        (world, view, folder)
    }

    /// [`sub_agents`](World::sub_agents) as its recording says it went,
    /// and the World, to read a lane's own entries.
    async fn replay_sub_agents(root: &Path, recorded: &SubAgents) -> (World, Vec<ThreadView>) {
        let world = World::new_with(root, playing(recorded.file)).await;
        let views = world.sub_agents(recorded, REPLAY).await;
        (world, views)
    }
}

/// Before Banda declared sub-agents (ADR 0103, step 0), Claude Code's
/// Agent call is a thought titled with its task, and what its sub-agent
/// does comes flat in the parent's turn: its calls as the Agent's own,
/// stamped `_meta.claudeCode.parentToolUseId`, which the engine drops;
/// none of a sub-agent's text, so no reply is written as the parent's.
/// A nested sub-agent's own work does not come at all.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claude_code_s_sub_agents_work_as_the_agent_s_own_and_write_no_reply_of_theirs() {
    let root = tempfile::tempdir().unwrap();
    let recorded = &CLAUDE_SUB_AGENTS;
    let (_world, views) = World::replay_sub_agents(root.path(), recorded).await;
    let [full, supervised] = &views[..] else {
        panic!("one view per Task: {}", views.len())
    };
    let sent = recorded.threads[0].sends;
    assert_eq!(
        texts(full),
        [
            format!("message: {}", sent[0]),
            "tool: Read first line of a.txt (Done)".into(),
            "tool: Read first line of b.txt (Done)".into(),
            "tool: Read first line of c.txt (Done)".into(),
            "tool: Read a.txt (Done)".into(),
            "tool: Read b.txt (1 - 1) (Done)".into(),
            "tool: Read c.txt (Done)".into(),
            "message: alpha, bravo, charlie".into(),
            format!("message: {}", sent[1]),
            "tool: Read first line of a.txt (Done)".into(),
            "message: started".into(),
            "tool: Read a.txt (Done)".into(),
            "message: alpha".into(),
            format!("message: {}", sent[2]),
            "tool: Nested agent reads b.txt first line (Done)".into(),
            "tool: Read first line of file (Done)".into(),
            "message: bravo".into(),
        ]
    );
    assert!(full.turns.iter().all(|t| t.state == TurnState::Done));
    assert_eq!(
        full.turns.len(),
        3,
        "the background one held its turn on 0.99.1"
    );
    // Every reply is the parent's: what a sub-agent said is only in the
    // result of its Agent call.
    assert_eq!(
        replies(full),
        ["alpha, bravo, charlie", "started", "alpha", "bravo"]
    );
    let launched = full.items.iter().find_map(|item| match &item.body {
        Body::Tool {
            title,
            tool,
            content,
            ..
        } if title == "Read first line of a.txt" => Some((*tool, content.clone())),
        _ => None,
    });
    let text = |text: &str| ToolContent::Text { text: text.into() };
    assert_eq!(
        launched.unwrap(),
        (
            ToolKind::Think,
            vec![
                text("<tools-used-before-summary>Read</tools-used-before-summary>\n"),
                text("alpha")
            ]
        )
    );

    // A sub-agent's command asks as the parent's own Question.
    assert_eq!(
        texts(supervised),
        [
            format!("message: {}", recorded.threads[1].sends[0]),
            "tool: Write delta to file (Done)".into(),
            "tool: echo delta > d.txt (Done)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: The subagent ran `echo delta > d.txt` and replied: **done**".into(),
        ]
    );
    // The command keeps what it does in Claude Code's words, for its line;
    // the Agent call, which has a description too, is no command.
    let about = |of: &str| {
        supervised.items.iter().find_map(|item| match &item.body {
            Body::Tool { title, about, .. } if title == of => Some(about.clone()),
            _ => None,
        })
    };
    assert_eq!(
        about("echo delta > d.txt"),
        Some(Some("Write delta to d.txt".into()))
    );
    assert_eq!(about("Write delta to file"), Some(None));
}

/// Claude Code's Workflow call asks first, as Supervised has it, then ends
/// at once and so does the turn. A workflow agent's command asks between
/// turns as the parent's own Question, with no sign of which agent asks,
/// in a turn the Agent opens by itself; its call never ends. The
/// workflow's end is Claude's reply in that turn.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn a_claude_workflow_ends_its_turn_at_once_and_its_agent_asks_as_claude_by_itself() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CLAUDE_WORKFLOW).await;
    let view = &views[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_WORKFLOW.threads[0].sends[0]),
            "tool: Workflow (Done)".into(),
            "question: Workflow (Answered)".into(),
            "message: Launched.".into(),
            "notice: Fake went on by itself.".into(),
            "tool: echo delta > d.txt (Pending)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: The workflow finished. Both agents returned: the first line of `a.txt` \
             was `alpha`, and the write agent answered `done`."
                .into(),
        ]
    );
    assert_eq!(view.turns.len(), 2);
    assert!(view.turns.iter().all(|t| t.state == TurnState::Done));
}

/// Claude Code's Crews as it says them (ADR 0103, step 4): the Workflow
/// call asks with its script's `meta`, the turn ends at once, and the
/// Crew works on; its phases and agents come whole in each frame, those
/// past Claude's limit of sixteen at once waiting Queued; the command its
/// last agent runs asks between turns as the Crew's, in no turn of the
/// Agent's own; and the turn Claude goes on with after it ends names it.
/// A script that throws fails its Crew in the first line of Claude's
/// words. What each left is in an output file a replay does not have.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_crews_work_after_their_turn_ask_as_themselves_and_end() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_CREW).await;
    let [supervised, full] = &views[..] else {
        panic!("one view per Task: {}", views.len())
    };
    let crew = the_crew(supervised);
    let kinds: Vec<_> = (texts(supervised).iter())
        .map(|line| line.split(':').next().unwrap().to_owned())
        .collect();
    assert_eq!(
        kinds,
        [
            "message", "tool", "question", "crew", "message", "tool", "question", "notice",
            "message"
        ]
    );
    let lines = texts(supervised);
    assert_eq!(lines[1], "tool: Workflow (Done)");
    assert_eq!(lines[3], format!("crew: {}", crew.id));
    assert_eq!(lines[4], "message: launched");
    assert!(lines[5].starts_with("tool: echo delta > ") && lines[5].ends_with("d.txt (Done)"));
    assert_eq!(lines[7], "notice: Fake went on by itself.");
    // The Workflow call's Question carries what the Crew will be.
    let start = supervised.items.iter().find_map(|item| match &item.body {
        Body::Question {
            start: Some(start), ..
        } => Some(start),
        _ => None,
    });
    let start = start.expect("the Question to start it");
    assert_eq!(start.title, "scan-fix-verify");
    // The command its last agent ran asked as the Crew's.
    let asked = supervised.items.iter().filter_map(|item| match &item.body {
        Body::Question { crew, .. } => Some(*crew),
        _ => None,
    });
    assert_eq!(asked.collect::<Vec<_>>(), [None, Some(crew.id)]);
    assert_eq!(supervised.turns.len(), 2, "no turn of its own for it");
    let read = world.crew(crew).await;
    assert_eq!(entries(&read.items).len(), 2, "its call and its Question");

    assert_eq!(crew.state, CrewState::Done);
    assert_eq!(json!(crew.turn), json!(supervised.turns[0].id));
    assert_eq!(crew.went_on, Some(supervised.turns[1].id));
    let phases: Vec<_> = (crew.phases.iter())
        .map(|phase| (phase.title.as_str(), phase.detail.as_deref()))
        .collect();
    assert_eq!(
        phases,
        [
            ("Scan", Some("read a.txt and b.txt")),
            ("Fix", Some("eighteen agents print the files")),
            ("Verify", Some("write d.txt")),
        ]
    );
    let per_phase = |n: u16| crew.agents.iter().filter(|agent| agent.phase == n).count();
    assert_eq!((per_phase(1), per_phase(2), per_phase(3)), (2, 18, 1));
    assert!(
        crew.agents
            .iter()
            .all(|agent| agent.state == SubagentState::Done)
    );
    assert_eq!(crew.agents[0].model.as_deref(), Some("claude-haiku-5-5"));
    assert_eq!(
        (crew.result.as_deref(), crew.log.as_deref()),
        (None, None),
        "no output file"
    );
    let facts = world.crew_facts().await;
    let queued = (facts.iter())
        .filter(|(kind, _)| kind == "crew.progressed")
        .flat_map(|(_, fact)| fact["agents"].as_array().cloned().unwrap_or_default())
        .any(|agent| agent["state"] == "queued");
    assert!(queued, "past sixteen at once, some waited");
    // The one agent at work when the Question came asked it (#1846).
    let asked: Vec<_> = (facts.iter())
        .filter(|(kind, _)| kind == "crew.progressed")
        .flat_map(|(_, fact)| fact["agents"].as_array().cloned().unwrap_or_default())
        .filter(|agent| agent["state"] == "asks")
        .map(|agent| agent["label"].clone())
        .collect();
    assert_eq!(asked, [json!("write d")]);
    // Written only as something a Person sees changed: far fewer than the
    // frames Claude sent.
    let progressed = facts
        .iter()
        .filter(|(kind, _)| kind == "crew.progressed")
        .count();
    assert!(progressed < 55, "{progressed} of 55 frames");

    let failed = the_crew(full);
    assert_eq!(failed.state, CrewState::Failed);
    assert_eq!(
        failed.why.as_deref(),
        Some(
            "Dynamic workflow \"Read a file, then fail\" failed: Error: stopped after Scan on purpose"
        )
    );
    let agents: Vec<_> = (failed.agents.iter())
        .map(|agent| (agent.label.as_str(), agent.state, agent.result.as_deref()))
        .collect();
    assert_eq!(agents, [("read c", SubagentState::Done, Some("charlie"))]);
    assert!(failed.went_on.is_some());
    assert!(full.turns.iter().all(|turn| turn.state == TurnState::Done));
}

/// Codex's sub-agents, before Banda declared them, are rows of their
/// start, the parent's wait and their end, with none of their work or
/// what they report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codex_s_sub_agents_show_as_their_start_the_wait_and_their_end() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CODEX_SUB_AGENTS).await;
    assert_eq!(
        texts(&views[0]),
        [
            format!("message: {}", CODEX_SUB_AGENTS.threads[0].sends[0]),
            "tool: Start subagent read_a (Done)".into(),
            "tool: Start subagent read_b (Done)".into(),
            "tool: wait (Done)".into(),
            "tool: Complete subagent read_a (Done)".into(),
            "tool: wait (Done)".into(),
            "tool: Complete subagent read_b (Done)".into(),
            "message: alpha,bravo".into(),
        ]
    );
    assert_eq!(views[0].turns[0].state, TurnState::Done);
}

// What real Harnesses said once Banda declared sub-agents (ADR 0103, Plan
// step 1, item 10), played through the engine with the fake agent. What
// they hold is told in docs/research/2026-11-10-sub-agents/recordings.md,
// Part C.

/// Claude Code's three sub-agents at once are three lanes, each with its
/// own work and report, its internal tag cut; the Thread keeps one entry
/// for each, and no Think row for its launch.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_sub_agents_are_lanes_with_their_reports_and_no_think_rows() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[0].sends[0]),
            anchor(&view.subagents[0]),
            anchor(&view.subagents[1]),
            anchor(&view.subagents[2]),
            "message: alpha, bravo, charlie".into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    for (title, file, report) in [
        ("Read first line of a.txt", "a.txt", "alpha"),
        ("Read first line of b.txt", "b.txt", "bravo"),
        ("Read first line of c.txt", "c.txt", "charlie"),
    ] {
        let lane = lane(view, title);
        assert_eq!(
            (lane.state, lane.report.as_deref(), lane.role.as_deref()),
            (SubagentState::Done, Some(report), Some("general-purpose")),
            "{title}"
        );
        assert_eq!(lane.model.as_deref(), Some("Haiku 5.5"), "{title}");
        let own = entries(&world.subagent(lane).await.items);
        assert!(reads(&own, file, report), "{title}: {own:?}");
    }
}

/// A background sub-agent of Claude Code lets its turn end at once, and
/// Claude goes on by itself once it is done, with its report: the
/// adapter since 0.118 no longer holds the turn for it (#4723).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_background_sub_agent_ends_its_turn_and_claude_goes_on_with_its_report() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[1];
    assert_eq!(view.turns.len(), 2, "it went on by itself");
    assert!(view.turns.iter().all(|t| t.state == TurnState::Done));
    let lane = &view.subagents[0];
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[1].sends[0]),
            anchor(lane),
            "message: started".into(),
            "notice: Fake went on by itself.".into(),
            "message: alpha".into(),
        ]
    );
    assert_eq!(
        json!(lane.turn),
        json!(view.turns[0].id),
        "the turn it started in"
    );
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha"))
    );
    let own = entries(&world.subagent(lane).await.items);
    assert!(reads(&own, "a.txt", "alpha"), "{own:?}");
}

/// A sub-agent Claude Code's own sub-agent starts is a lane of that lane,
/// in the turn its root started in, with its own work and report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_nested_sub_agent_is_a_lane_of_its_lane() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[2];
    let [outer, inner] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CLAUDE_LANES.threads[2].sends[0]),
            anchor(outer),
            "message: bravo".into(),
        ],
        "the Task shows the one it started"
    );
    assert_eq!(outer.title, "Nested haiku agent for b.txt");
    assert_eq!(inner.title, "Read first line of b.txt");
    assert_eq!((outer.parent, inner.parent), (None, Some(outer.id)));
    assert_eq!(inner.turn, outer.turn, "its root's turn");
    for lane in [outer, inner] {
        assert_eq!(
            (lane.state, lane.report.as_deref()),
            (SubagentState::Done, Some("bravo")),
            "{}",
            lane.title
        );
    }
    let below = world.subagent(outer).await;
    let ids: Vec<_> = below.subagents.iter().map(|lane| lane.id).collect();
    assert_eq!(ids, [inner.id]);
    let own = entries(&world.subagent(inner).await.items);
    assert!(reads(&own, "b.txt", "bravo"), "{own:?}");
}

/// A Claude Code sub-agent's Question is docked in its Thread and names
/// who asks. As recorded, its always answer holds for neither another
/// sub-agent nor Claude itself, who each ask again for the same command;
/// whether it holds for that sub-agent's own next command is unrecorded.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn a_claude_sub_agent_asks_in_its_thread_and_its_always_answer_holds_as_recorded() {
    let root = tempfile::tempdir().unwrap();
    let (_world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[3];
    let [first, second] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    let sends = CLAUDE_LANES.threads[3].sends;
    assert_eq!(
        texts(view),
        [
            format!("message: {}", sends[0]),
            anchor(first),
            "question: echo delta > d.txt (Answered)".into(),
            "message: done".into(),
            format!("message: {}", sends[1]),
            anchor(second),
            "question: echo delta > d.txt (Answered)".into(),
            "tool: echo delta > d.txt (Done)".into(),
            "question: echo delta > d.txt (Answered)".into(),
            "message: done".into(),
        ]
    );
    assert_eq!(
        questions(view),
        [
            (Some(first.id), Some("allow-with-updates")),
            (Some(second.id), Some("allow-once")),
            (None, Some("allow-once")),
        ]
    );
    for lane in [first, second] {
        assert_eq!(
            (lane.state, lane.report.as_deref()),
            (SubagentState::Done, Some("done"))
        );
    }
}

/// The Thread's Stop on Claude Code cancels its turn, and its sub-agents
/// in the foreground go with it, with no report.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn the_threads_stop_stops_claude_and_its_foreground_sub_agents() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_LANES).await;
    let view = &views[4];
    assert_eq!(view.turns[0].state, TurnState::Stopped);
    let foreground: Vec<_> = (view.subagents.iter())
        .filter(|lane| !lane.background)
        .collect();
    assert_eq!(foreground.len(), 2, "{:?}", view.subagents);
    for lane in foreground {
        assert_eq!(
            (lane.state, lane.why.as_deref(), lane.report.as_deref()),
            (SubagentState::Stopped, None, None),
            "{}",
            lane.title
        );
        let failed = ["tool: python3 -c \"import time; time.sleep(60)\" (Failed)"];
        world
            .subagent_until(lane, |own| entries(&own.items) == failed)
            .await;
    }
}

/// Claude Code's SendMessage to a sub-agent at work, as Ask Claude about
/// it sends it, is queued: it comes as a call
/// with no words, which the Thread shows as "Messaged" with none, where
/// it came; the sub-agent shows no message, as none came to the client,
/// and its report says what it was told all the same (ADR 0103, decision
/// 25).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_message_to_a_sub_agent_at_work_shows_as_messaged_with_no_words() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_MESSAGE).await;
    let view = &views[0];
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    assert_eq!(messaged(&view.items, lane), [None], "no words");
    let lines = texts(view);
    let asked = at(
        &lines,
        "message: (about sub-agent 'Run sleep then read a.txt') ",
    );
    let went = at(&lines, &format!("messaged {}", lane.id));
    let said = at(&lines, "message: The message is queued for the sub-agent.");
    assert!(asked < went && went < said, "where it came: {lines:#?}");
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("alpha, bravo"))
    );
    let prompt = lane.prompt.as_deref().unwrap_or_default();
    assert!(
        prompt.starts_with("Use Bash to run: "),
        "its brief: {prompt}"
    );
    let own = world.subagent(lane).await;
    assert!(messaged(&own.items, lane).is_empty(), "no later brief");
    assert_eq!(
        entries(&own.items),
        [
            "tool: python3 -c \"import time; time.sleep(30)\" (Done)",
            "tool: Read a.txt (Done)",
            "tool: Read b.txt (Done)",
            "message: alpha, bravo",
        ]
    );
}

/// Claude Code's SendMessage to a sub-agent that is done resumes it: the
/// message comes, with its words, from the parent's session to the
/// sub-agent's. The Thread shows "Messaged" with them, where it came, and
/// the sub-agent its parent's words where they came among its work, after
/// what it did first and before what they asked; its brief stays its first
/// (ADR 0103, decision 25).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claudes_message_to_a_sub_agent_that_is_done_shows_in_both_with_its_words() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CLAUDE_MESSAGE).await;
    let view = &views[1];
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    let words = messaged(&view.items, lane);
    let [Some(text)] = &words[..] else {
        panic!("one message with words: {words:?}")
    };
    assert!(text.starts_with("Also read c.txt in "), "{text}");
    let lines = texts(view);
    let asked = at(
        &lines,
        "message: (about sub-agent 'Read first line of a.txt') ",
    );
    let went = at(&lines, &format!("messaged {}: Also read c.txt", lane.id));
    let said = at(&lines, "message: The message was delivered");
    assert!(asked < went && went < said, "{lines:#?}");
    assert_eq!(
        (lane.state, lane.report.as_deref()),
        (SubagentState::Done, Some("charlie"))
    );
    let prompt = lane.prompt.as_deref().unwrap_or_default();
    assert!(
        prompt.starts_with("Read the file a.txt in "),
        "its brief: {prompt}"
    );
    let own = world.subagent(lane).await;
    assert_eq!(messaged(&own.items, lane), words, "the same words");
    let wrote = format!("messaged {}: {text}", lane.id);
    let own = entries(&own.items);
    assert_eq!(own.len(), 5, "{own:#?}");
    assert!(reads(&own[..2], "a.txt", "alpha"), "{own:#?}");
    assert_eq!(own[2], wrote);
    assert!(reads(&own[3..], "c.txt", "charlie"), "{own:#?}");
}

/// Codex's sub-agents are lanes named from their tasks, each with its own
/// work. Codex says no report to the parent, so a lane's last words are
/// its report. A sub-agent's command asks in its Thread and names who
/// asks; the parent's waits stay its own rows.
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codexs_sub_agents_are_lanes_and_their_last_words_their_reports() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CODEX_LANES).await;
    let view = &views[0];
    let [read, write] = &view.subagents[..] else {
        panic!("two sub-agents: {:?}", view.subagents)
    };
    assert_eq!(
        texts(view),
        [
            format!("message: {}", CODEX_LANES.threads[0].sends[0]),
            anchor(read),
            anchor(write),
            "tool: wait (Done)".into(),
            // As its call is titled, not the Harness's "Run command".
            "question: touch d.txt (Answered)".into(),
            "tool: wait (Done)".into(),
            "message: alpha done".into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let project = world.kernel.project(world.project).await.unwrap();
    let file = project.folder().join("a.txt");
    for (lane, title, own, report) in [
        (
            read,
            "Read e",
            vec![
                format!("tool: Read file '{}' (Done)", file.display()),
                "message: alpha".to_owned(),
            ],
            "alpha",
        ),
        (
            write,
            "Write f",
            vec![
                "tool: touch d.txt (Done)".to_owned(),
                "question: touch d.txt (Answered)".to_owned(),
                "message: done".to_owned(),
            ],
            "done",
        ),
    ] {
        assert_eq!(
            (
                lane.title.as_str(),
                lane.state,
                lane.report.as_deref(),
                lane.model.as_deref()
            ),
            (title, SubagentState::Done, Some(report), Some("6 Luna")),
        );
        assert_eq!((lane.role.as_deref(), lane.prompt.as_deref()), (None, None));
        assert_eq!(entries(&world.subagent(lane).await.items), own, "{title}");
    }
    assert_eq!(questions(view), [(Some(write.id), Some("allow_once"))]);
}

/// The Thread's Stop on Codex cancels its turn, and its sub-agent at work
/// ends Stopped, with no report. What the parent's `wait` row and the
/// child's command row should say after it is still open, so this does not
/// pin their state (`recordings.md`, Part C).
#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn the_threads_stop_stops_codex_and_its_sub_agent() {
    let root = tempfile::tempdir().unwrap();
    let (world, views) = World::replay_sub_agents(root.path(), &CODEX_LANES).await;
    let view = &views[1];
    assert_eq!(view.turns[0].state, TurnState::Stopped);
    let [lane] = &view.subagents[..] else {
        panic!("one sub-agent: {:?}", view.subagents)
    };
    assert_eq!(
        (lane.title.as_str(), lane.model.as_deref()),
        ("Slow g", Some("6 Luna"))
    );
    assert_eq!(
        (lane.state, lane.why.as_deref(), lane.report.as_deref()),
        (SubagentState::Stopped, None, None)
    );
    let rows = texts(view);
    assert_eq!(
        rows[..2],
        [
            format!("message: {}", CODEX_LANES.threads[1].sends[0]),
            anchor(lane),
        ]
    );
    assert!(
        rows.len() == 3 && rows[2].starts_with("tool: wait"),
        "{rows:?}"
    );
    let own = entries(&world.subagent(lane).await.items);
    assert!(
        own.len() == 1 && own[0].starts_with("tool: python3 -c "),
        "{own:?}"
    );
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn claude_code_asks_before_it_edits_and_shows_the_change() {
    let root = tempfile::tempdir().unwrap();
    let (_world, view, folder) = World::replay_edit(root.path(), "claude").await;
    assert_eq!(
        texts(&view),
        [
            format!("message: {EDIT}"),
            "tool: Read notes.txt (Done)".into(),
            "tool: Edit notes.txt (Done)".into(),
            "question: Edit notes.txt (Answered)".into(),
            "message: I added `pears` to the end of `notes.txt`, which now holds a two-item \
             list of fruit: `apples` and `pears`."
                .into(),
        ]
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let edit = view.items.iter().find_map(|item| match &item.body {
        Body::Tool { title, content, .. } if title == "Edit notes.txt" => Some(content),
        _ => None,
    });
    assert_eq!(
        edit.unwrap(),
        &[ToolContent::Diff {
            path: folder.join("notes.txt").display().to_string(),
            old: Some("apples".into()),
            new: "apples\npears".into(),
        }]
    );
    let Body::Question { choices, .. } = &view.items[3].body else {
        unreachable!()
    };
    let ids: Vec<_> = choices.iter().map(|c| (c.id.as_str(), c.always)).collect();
    assert_eq!(
        ids,
        [
            ("allow-once", false),
            ("allow-with-updates", true),
            ("reject", false)
        ]
    );
    assert!(slash_commands(&view).contains(&"compact"));
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "the recording the fake agent replays was made on Linux: it moves the recorded folder to this one, and the rest of each path keeps its /, as no Harness on Windows says it"
)]
async fn codex_asks_before_it_runs_a_command_and_shows_what_its_commands_print() {
    let root = tempfile::tempdir().unwrap();
    let (_world, view, folder) = World::replay_edit(root.path(), "codex").await;
    let notes = folder.join("notes.txt");
    let said = texts(&view);
    assert_eq!(said.first(), Some(&format!("message: {EDIT}")));
    let asked = said
        .iter()
        // Codex titles it "Run command"; the command it would run comes
        // with it, in code marks, for the Person to read first (#1384).
        .position(|t| {
            t == r#"question: Run command `/usr/bin/bash -lc "printf 'pears\\n' >> notes.txt"` (Answered)"#
        });
    let ran = said
        .iter()
        .position(|t| t == "tool: printf 'pears\\n' >> notes.txt (Done)");
    assert!(asked.is_some() && ran.is_some(), "{said:#?}");
    assert_eq!(
        said.last().unwrap(),
        "message: notes.txt now contains `apples` and `pears`, each on its own line."
    );
    assert_eq!(view.turns[0].state, TurnState::Done);
    let choices = view.items.iter().find_map(|item| match &item.body {
        Body::Question { choices, .. } => Some(choices),
        _ => None,
    });
    let ids: Vec<_> = choices
        .unwrap()
        .iter()
        .map(|c| (c.id.as_str(), c.always))
        .collect();
    assert_eq!(
        ids,
        [
            ("allow_once", false),
            ("accept_execpolicy_amendment", true),
            ("cancel", false)
        ]
    );
    let Body::Tool { title, output, .. } = last_tool(&view) else {
        unreachable!()
    };
    assert_eq!(title, &format!("Read file '{}'", notes.display()));
    assert_eq!(output.as_ref().unwrap().text, "apples\npears\n");
    assert!(slash_commands(&view).contains(&"review"));
}

#[tokio::test]
async fn a_recorded_conversation_plays_again_as_it_went() {
    let (root, kept) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut harness = harnesses().find("fake").unwrap().clone();
    harness.record = Some(kept.path().join("recordings"));
    let agents = Agents::new(Harnesses::new(vec![harness]));
    let world = World::new_with(root.path(), agents).await;
    let lived = world.edit(Duration::from_secs(10)).await;

    let files: Vec<_> = std::fs::read_dir(kept.path().join("recordings"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "one file for the one start");
    let name = files[0].file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("fake-") && name.ends_with(".jsonl"),
        "{name}"
    );
    let agents = Agents::new(harnesses_with(&[(
        "FAKE_AGENT_REPLAY",
        files[0].to_str().unwrap(),
    )]));
    let again = tempfile::tempdir().unwrap();
    let world = World::new_with(again.path(), agents).await;
    let replayed = world.edit(Duration::from_secs(10)).await;
    assert_eq!(texts(&replayed), texts(&lived));
    assert_eq!(replayed.turns[0].state, TurnState::Done);
}

impl World {
    /// Waits up to ten seconds for sub-agent `lane` to satisfy `check`.
    async fn subagent_until(&self, lane: &Subagent, check: impl Fn(&SubagentView) -> bool) {
        for _ in 0..1000 {
            if check(&self.subagent(lane).await) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!(
            "{} never got there: {:#?}",
            lane.title,
            self.subagent(lane).await
        );
    }
}
