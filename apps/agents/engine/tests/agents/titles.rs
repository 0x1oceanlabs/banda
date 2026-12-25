use super::*;

impl World {
    /// The `thread.renamed` facts of `thread`, the first first.
    async fn renamed(&self, thread: &Value) -> Vec<Value> {
        let filter = EventFilter {
            module: Some("agents".to_owned()),
            subject: thread.as_str().map(str::to_owned),
            kinds: Some(vec!["thread.renamed".to_owned()]),
        };
        let project = self.kernel.project(self.project).await.unwrap();
        let events = project.events_after(0, filter, usize::MAX).await.unwrap();
        events.into_iter().map(|e| e.payload).collect()
    }
}

#[tokio::test]
async fn a_person_renames_a_thread_and_a_blank_title_brings_its_first_message_back() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello   there").await;
    world.finish(Some(&thread), "and more").await;
    assert_eq!(world.listed(&thread).await.thread.was, None);

    // One line, its spaces trimmed and collapsed.
    world
        .rename(&thread, Some("  Fix the\n list  "))
        .await
        .unwrap();
    assert_eq!(world.thread(&thread).await.thread.title, "Fix the list");
    let listed = world.listed(&thread).await;
    assert_eq!(listed.thread.title, "Fix the list");
    assert_eq!(listed.thread.was.as_deref(), Some("hello there"));
    let renamed = json!({ "thread": thread, "title": "Fix the list", "was": "hello there" });
    assert_eq!(world.renamed(&thread).await, [renamed]);

    // The title it has already writes nothing.
    world.rename(&thread, Some("Fix the list")).await.unwrap();
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // None, or a blank one, gives back the first message's title.
    world.rename(&thread, None).await.unwrap();
    let listed = world.listed(&thread).await;
    assert_eq!(listed.thread.title, "hello there");
    assert_eq!(listed.thread.was.as_deref(), Some("Fix the list"));
    world.rename(&thread, Some("Again")).await.unwrap();
    world.rename(&thread, Some(" \n ")).await.unwrap();
    assert_eq!(world.thread(&thread).await.thread.title, "hello there");
    let back = json!({ "thread": thread, "title": "hello there", "was": "Again" });
    assert_eq!(world.renamed(&thread).await.last(), Some(&back));
    assert_eq!(world.renamed(&thread).await.len(), 4);

    // Up to 120 characters; a longer one is refused, not cut.
    let longest = "a".repeat(120);
    world.rename(&thread, Some(&longest)).await.unwrap();
    let refused = world
        .rename(&thread, Some(&format!("{longest}b")))
        .await
        .unwrap_err();
    assert_eq!(refused.code, Code::Invalid);
    assert_eq!(world.listed(&thread).await.thread.title, longest);

    // Its Agent renames it where its Person trusts its Project, recorded
    // as its own (ADR 0162, decision 6); in one they do not, it does not.
    let person = world.person();
    let agent = Participant::Agent(world.listed(&thread).await.agent);
    let as_agent = |title: &str| {
        let params = json!({ "thread": thread, "title": title });
        world.by_pass(agent, "agents.rename", params)
    };
    let trust = |trusted: bool| json!({ "project": world.project, "trusted": trusted });
    let untrusted = world.call_in(None, person, "projects.trust", trust(false));
    untrusted.await.unwrap();
    let refused = as_agent("Not trusted").await.unwrap_err();
    assert_eq!(refused.code, Code::Forbidden, "{refused:?}");
    assert_eq!(world.listed(&thread).await.thread.title, longest);
    let trusted = world.call_in(None, person, "projects.trust", trust(true));
    trusted.await.unwrap();
    as_agent("◆ By the Agent").await.unwrap();
    assert_eq!(world.listed(&thread).await.thread.title, "◆ By the Agent");
    let theirs = world.facts("thread.renamed").await;
    assert_eq!(theirs.last().unwrap().author, agent);
    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.rename(&nowhere, Some("Hi")).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}

#[tokio::test]
async fn a_threads_small_model_suggests_a_title_and_renames_nothing() {
    // With a small model offered, on it; with none, on the Thread's.
    for (env, said) in [
        (
            vec![("FAKE_AGENT_MINI", "1")],
            "Mode plan, model mini, brief",
        ),
        (vec![], "Mode plan, model smart, brief"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let world = World::new_with(root.path(), Agents::new(harnesses_with(&env))).await;
        let (thread, _) = world.finish(None, "hello").await;
        world
            .configure(
                &thread,
                json!({ "options": { "model": "smart", "effort": "high" } }),
            )
            .await;
        // Its latest message names it.
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        let before = texts(&view);

        assert_eq!(world.suggest_title(&thread).await.unwrap(), said);
        let view = world.thread(&thread).await;
        assert_eq!(view.thread.title, "hello", "it renames nothing");
        assert_eq!(texts(&view), before, "the Task shows nothing of it");
        assert!(world.renamed(&thread).await.is_empty());
        // The Thread's own session keeps its model.
        let (_, view) = world.finish(Some(&thread), "which settings").await;
        assert_eq!(
            last_reply(&view),
            "message: Mode bypassPermissions, model smart, brief false"
        );
    }
}

#[tokio::test]
async fn a_new_thread_is_named_once_after_its_first_turn_and_never_over_its_persons_title() {
    let root = tempfile::tempdir().unwrap();
    let harnesses = harnesses_with(&[("FAKE_AGENT_MINI", "1")]);
    let agents = Agents::new(harnesses).names_new_threads(true);
    let world = World::new_with(root.path(), agents).await;
    // The fake answers the title's prompt with its first words.
    let named = "You said: Name this";

    // Its first turn done, the small model names it, as the Person's rename.
    let (thread, _) = world.finish(None, "hello").await;
    let view = world.until(&thread, |v| v.thread.title == named).await;
    assert_eq!(view.thread.was.as_deref(), Some("hello"));
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // Never again, as the work moves on.
    world.finish(Some(&thread), "which settings").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(world.listed(&thread).await.thread.title, named);
    assert_eq!(world.renamed(&thread).await.len(), 1);

    // One that clears the conversation is no first turn of the work (#4733).
    let (cleared, _) = world.finish(None, "/clear").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(world.renamed(&cleared).await.is_empty());
    world.finish(Some(&cleared), "hello").await;
    world.until(&cleared, |v| v.thread.title != "/clear").await;

    // Nor over a title its Person kept as it stood during that turn, or
    // gave a new Arc as its first words would (#3896): one that starts
    // after them is named, and they are not.
    let kept = world.send(None, "please ask first").await["task"].clone();
    let view = world.until(&kept, asking).await;
    let title = view.thread.title.clone();
    world.rename(&kept, Some(&title)).await.unwrap();
    let answer = json!({ "item": open(&view).unwrap().0, "choice": "allow" });
    let answered = world.call(world.person(), "agents.answer", answer).await;
    answered.unwrap();
    let arc = json!({ "harness": world.harness, "text": "watch", "arc": { "title": "watch" } });
    let arc = world.call(world.person(), "agents.send", arc).await;
    let arc = arc.unwrap()["task"].clone();
    let all_done = |v: &ThreadView| v.turns.iter().all(|t| t.state == TurnState::Done);
    world.until(&kept, all_done).await;
    world.until(&arc, all_done).await;
    let (after, _) = world.finish(None, "hello").await;
    world.until(&after, |v| v.thread.title == named).await;
    assert_eq!(world.listed(&kept).await.thread.title, title);
    assert_eq!(world.listed(&arc).await.thread.title, "watch");
    assert!(world.renamed(&kept).await.is_empty());
    assert!(world.renamed(&arc).await.is_empty());

    // Off, a new Thread keeps its first message's title.
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(world.listed(&thread).await.thread.title, "hello");
    assert!(world.renamed(&thread).await.is_empty());
}

#[tokio::test]
async fn a_title_is_suggested_in_a_folder_of_the_engines_not_the_projects() {
    let root = tempfile::tempdir().unwrap();
    let world = World::new(root.path()).await;
    let (thread, _) = world.finish(None, "hello").await;
    // The fake writes `made.txt` in its session's folder, as asked.
    world.finish(Some(&thread), "on disk").await;
    let project = world.kernel.project(world.project).await.unwrap();
    std::fs::remove_file(project.folder().join("made.txt")).unwrap();

    let said = world.suggest_title(&thread).await.unwrap();
    assert_eq!(said, "I edited notes.md and ran a");
    assert!(project_data(root.path()).join("titles/made.txt").exists());
    assert!(!project.folder().join("made.txt").exists());

    let nowhere = json!(banda_agents::model::ThreadId::new());
    let refused = world.suggest_title(&nowhere).await.unwrap_err();
    assert_eq!(refused.code, Code::NotFound);
}
