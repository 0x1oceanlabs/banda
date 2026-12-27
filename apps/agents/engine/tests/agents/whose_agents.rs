use super::*;

/// Whether `agent` may what only an admin's Agent may on the machine.
pub(super) async fn an_admins(world: &World, task: &Value, agent: Participant) -> bool {
    let asked = world.in_task(agent, task, "projects.keep_here", json!({}));
    !matches!(asked.await, Err(refused) if refused.code == Code::Forbidden)
}

/// Has `world`'s Project be one its Person said they trust.
pub(super) async fn trusts(world: &World) {
    let trust = json!({ "project": world.project, "trusted": true });
    let said = world.call_in(None, world.person(), "projects.trust", trust);
    said.await.unwrap();
}

/// Has the Tasks in the store of `project` beneath `root` be `ann`'s, and
/// their Agent the one that `to_be` says.
pub(super) fn anns(
    root: &Path,
    project: ProjectId,
    owner: PersonId,
    ann: PersonId,
    to_be: Participant,
) {
    let sql = store_in(root, project).0;
    let agent: String = sql
        .query_row("SELECT agent FROM agents_threads", [], |row| row.get(0))
        .unwrap();
    let id = to_be.agent().unwrap().to_string();
    let person = |one| json!(Participant::Person(one)).to_string();
    for change in [
        "UPDATE agents_threads SET agent = ?2 WHERE agent = ?1",
        "UPDATE agents_turns SET agent = ?2 WHERE agent = ?1",
    ] {
        sql.execute(change, [&agent, &id]).unwrap();
    }
    for table in ["agents_threads", "agents_turns", "agents_items"] {
        let change = format!("UPDATE {table} SET author = replace(author, ?1, ?2)");
        sql.execute(&change, [&agent, &id]).unwrap();
        sql.execute(&change, [person(owner), person(ann)]).unwrap();
    }
}

/// A word from another Project whose Agent has the ID of one here counts as
/// another's, and still does where its Task goes to the one that has it.
#[test]
fn a_word_from_another_project_is_never_an_agents_of_here() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let before = async |work: &World| {
        trusts(work).await;
        let (home, _) = work.beside("Home").await;
        let (_, first) = work.finish(None, "remember apples").await;
        let (task, view) = work.finish(None, "remember pears").await;
        assert!(an_admins(work, &task, agent_of(&view)).await);
        home.finish(None, "remember figs").await;
        let (third, _) = work.beside("Third").await;
        trusts(&third).await;
        let (goes, _) = third.finish(None, "remember plums").await;
        (
            home.project,
            agent_of(&first),
            [(work.project, task), (third.project, goes)],
        )
    };
    let agents = || Agents::new(harnesses());
    let between = |owner, _, kept: &(ProjectId, Participant, [(ProjectId, Value); 2])| {
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
        anns(root, kept.0, owner, ann, kept.1);
    };
    let after = async |work: &World, (home, owners, tasks)| {
        let home = work.of(home);
        for (project, task) in tasks {
            let of = work.of(project);
            let its = agent_of(&of.thread(&task).await);
            assert!(an_admins(&of, &task, its).await);
            let tell = |quiet: bool| json!({ "thread": task, "project": project, "text": "hello from Home", "quiet": quiet });
            home.call(owners, "agents.tell", tell(true)).await.unwrap();
            of.until(&task, |view| !notices(view).is_empty()).await;
            assert!(an_admins(&of, &task, its).await, "a line is no message");
            home.call(owners, "agents.tell", tell(false)).await.unwrap();
            of.until(&task, settled(2)).await;
            if project != work.project {
                of.move_to(of.person(), &task, work.project).await.unwrap();
            }
            work.finish(Some(&task), "and now?").await;
            assert!(!an_admins(work, &task, its).await, "another wrote in it");
        }
    };
    across_a_restart_with(root, agents, before, between, after);
}

/// What a Person reads where a Task's Agent works in another Task there.
const WORKS_THERE: &str =
    "This Task’s Agent already works in another Task there. Choose another Project.";

const NOT_WHOLE: &str = "The Task did not come whole: carry it again.";

/// A Task that comes from another machine names no Agent of another Task
/// here as its own, nor does a turn of it another's.
#[test]
fn a_task_does_not_land_with_the_agent_of_another() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (root, ann) = (a.path(), PersonId::new());
    let before = async |work: &World| {
        trusts(work).await;
        let (_, view) = work.finish(None, "remember apples").await;
        agent_of(&view)
    };
    let agents = || Agents::new(harnesses());
    let between = |owner, _, _: &Participant| {
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    };
    let after = async |work: &World, owners: Participant| {
        let there = World::new(b.path()).await;
        let (hers, view) = there.finish(None, "remember figs").await;
        let own = agent_of(&view);
        let lands = async || {
            let packed = carry(&there, work, &hers).await;
            let came = unpacking(&packed, Some("m1pro"));
            let came = work.call(Participant::Person(ann), "agents.unpack_task", came);
            let refused = came.await.unwrap_err();
            assert!(!work.lists(&hers).await);
            refused
        };
        // One turn alone names the owner's.
        let turn = waiting_turn(b.path(), &there, &hers);
        let sql = store_in(b.path(), there.project).0;
        let names = "UPDATE agents_turns SET agent = ?2 WHERE id = ?1";
        let names = |agent: Participant| {
            let agent = agent.agent().unwrap().to_string();
            sql.execute(names, [turn.as_str().unwrap(), &agent])
                .unwrap()
        };
        assert_eq!(names(owners), 1);
        assert_eq!(lands().await.message, NOT_WHOLE);
        assert_eq!(names(own), 1);
        // Then the whole Task does.
        anns(b.path(), there.project, there.owner, there.owner, owners);
        let refused = lands().await;
        assert_eq!(refused.code, Code::Conflict);
        assert_eq!(refused.message, WORKS_THERE);
    };
    across_a_restart_with(root, agents, before, between, after);
}

/// Nor does one of another Project of this machine, nor one with a turn of
/// another's: each stays whole.
#[tokio::test]
async fn a_task_stays_where_its_agent_works_in_another_task_there() {
    let root = tempfile::tempdir().unwrap();
    let work = World::new(root.path()).await;
    let (home, _) = work.beside("Home").await;
    let (_, view) = work.finish(None, "remember apples").await;
    let (task, _) = home.finish(None, "remember figs").await;
    let (owner, theirs) = (home.owner, agent_of(&view));
    let stays = async |why| {
        let refused = home.move_to(home.person(), &task, work.project).await;
        let refused = refused.unwrap_err();
        assert_eq!(
            (refused.code, refused.message.as_str()),
            (Code::Conflict, why)
        );
        assert!(home.lists(&task).await && !work.lists(&task).await);
    };
    let turns = "UPDATE agents_turns SET agent = ?1";
    let id = theirs.agent().unwrap().to_string();
    let sql = store_in(root.path(), home.project).0;
    assert_eq!(sql.execute(turns, [id]).unwrap(), 1);
    stays(NOT_WHOLE).await;
    anns(root.path(), home.project, owner, owner, theirs);
    stays(WORKS_THERE).await;
}

/// A Task that comes names no entry of another Task here as a turn's message,
/// whose GitHub token the turn would work with, nor as the Question of a word
/// it holds; nor another's turn as an entry's. A turn taken back before it
/// ran may, as a fork's does where its source's message is no part of it.
#[tokio::test]
async fn a_task_does_not_land_with_an_entry_or_a_turn_of_another() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (work, there) = (World::new(a.path()).await, World::new(b.path()).await);
    let (_, view) = work.finish(None, "remember apples").await;
    let (entry, ran) = (view.items[0].id.to_string(), view.turns[0].id.to_string());
    let lane = SubagentId::new().to_string();
    let lanes = "INSERT INTO agents_subagents (id, thread, turn, item, title, state, started_at)
        SELECT ?1, thread, id, message, 'Looks', 'done', 0 FROM agents_turns";
    let sql = store_in(a.path(), work.project).0;
    assert_eq!(sql.execute(lanes, [&lane]).unwrap(), 1);
    let back = |state| {
        format!(
            "UPDATE agents_turns SET message = ?2, state = '{state}'
             WHERE thread = ?1 AND state = 'queued'"
        )
    };
    for (change, of, lands) in [
        (
            "UPDATE agents_turns SET message = ?2 WHERE thread = ?1",
            &entry,
            false,
        ),
        (
            "UPDATE agents_items SET turn = ?2 WHERE thread = ?1",
            &ran,
            false,
        ),
        (
            "INSERT INTO agents_held (thread, item, held, at) VALUES (?1, ?2, '{}', 0)",
            &entry,
            false,
        ),
        (
            "INSERT INTO agents_notices (thread, item, taken_by)
             SELECT ?1, id, ?2 FROM agents_items WHERE thread = ?1 LIMIT 1",
            &entry,
            false,
        ),
        (
            "UPDATE agents_items SET sub = ?2 WHERE thread = ?1",
            &lane,
            false,
        ),
        (
            "UPDATE agents_turns SET message = ?2 WHERE thread = ?1",
            &entry.to_uppercase(),
            false,
        ),
        (&back("stopped"), &entry, true),
        (&back("withdrawn"), &entry, true),
    ] {
        let (hers, _) = there.finish(None, "remember figs").await;
        if lands {
            waiting_turn(b.path(), &there, &hers);
        }
        let sql = store_in(b.path(), there.project).0;
        let named = sql.execute(change, [hers.as_str().unwrap(), of]);
        assert!(named.unwrap() > 0);
        let packed = carry(&there, &work, &hers).await;
        let came = unpacking(&packed, Some("m1pro"));
        let came = work.call(work.person(), "agents.unpack_task", came).await;
        match lands {
            true => _ = came.unwrap(),
            false => assert_eq!(came.unwrap_err().message, NOT_WHOLE),
        }
        assert_eq!(work.lists(&hers).await, lands);
    }
}
