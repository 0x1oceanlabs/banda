use super::whose_agents::{an_admins, anns, trusts};
use super::*;

/// Leaves the store of `project` beneath `root` as the version did that kept
/// no one whose words went, and did not read the log for them.
pub(super) fn as_before_words_were_kept(root: &Path, project: ProjectId) {
    let sql = store_in(root, project).0;
    let forget = "DELETE FROM agents_wrote; DELETE FROM agents_log_read;";
    sql.execute_batch(forget).unwrap();
}

/// Waits until the log of `world`'s Project was read, as it opens.
pub(super) async fn log_read(root: &Path, world: &World) {
    let sql = store_in(root, world.project).0;
    for _ in 0..1000 {
        let mut read = sql.prepare("SELECT 1 FROM agents_log_read").unwrap();
        if read.exists([]).unwrap() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the log was never read");
}

/// Whether the Agent of `task` may what only an admin's may.
async fn admins(world: &World, task: &Value) -> bool {
    an_admins(world, task, agent_of(&world.thread(task).await)).await
}

/// While who wrote in the older Tasks is not read from the log, an Agent's
/// call on a machine that has another member does not run, and may be tried
/// again; where there never was one, nothing waits.
#[test]
fn an_agent_waits_for_who_wrote_only_where_another_could_have() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let waits = async |world: &World, task: &Value| {
        log_read(root, world).await;
        let unread = "DELETE FROM agents_log_read";
        let sql = store_in(root, world.project).0;
        sql.execute(unread, []).unwrap();
        let wait = json!({ "after": "1h", "to": "look again" });
        let said = world.by_its_agent(task, "agents.wait", wait.clone()).await;
        let read = "INSERT INTO agents_log_read (through) VALUES (0)";
        sql.execute(read, []).unwrap();
        world.by_its_agent(task, "agents.wait", wait).await.unwrap();
        said.map(drop).map_err(|refused| refused.code)
    };
    let before = async |world: &World| {
        let (task, _) = world.finish(None, "remember apples").await;
        assert_eq!(waits(world, &task).await, Ok(()));
        task
    };
    let agents = || Agents::new(harnesses());
    let joins = |owner, _, _: &Value| {
        let ann = PersonId::new();
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    };
    let after = async |world: &World, task: Value| {
        assert_eq!(waits(world, &task).await, Err(Code::Busy));
    };
    across_a_restart_with(root, agents, before, joins, after);
}

/// A member who comes after the update finds the older Tasks for whom they
/// were, in a copy restored from before it too: one counts them from their
/// first word in it. One where another Project's Agent wrote, whom no one here
/// knows, is no admin's, though the word went before it was kept.
#[test]
fn a_member_who_comes_after_the_update_counts_from_their_first_word() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project, owners, told) = first.block_on(async {
        let world = World::new(root).await;
        trusts(&world).await;
        let (owners, _) = world.finish(None, "remember apples").await;
        let (told, _) = world.finish(None, "remember pears").await;
        let (_, view) = world.finish(Some(&told), "hello").await;
        let again = json!(view.turns.last().unwrap().id);
        let (home, _) = world.beside("Home").await;
        let (_, theirs) = home.finish(None, "remember figs").await;
        let tell = json!({ "thread": told, "project": world.project, "text": "hello from Home" });
        let tell = home.call(agent_of(&theirs), "agents.tell", tell);
        tell.await.unwrap();
        world.until(&told, settled(3)).await;
        world.on_turn("agents.rewind", &again).await.unwrap();
        (world.owner, world.project, owners, told)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    as_before_words_were_kept(root, project);

    let agents = || carried_by(&given().0, false);
    let updated = runtime();
    updated.block_on(async {
        let world = opened_with(root, owner, project, agents()).await;
        log_read(root, &world).await;
    });
    updated.shutdown_timeout(Duration::from_secs(5));
    let_go(root);

    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    runtime().block_on(async {
        let world = opened_with(root, owner, project, agents()).await;
        log_read(root, &world).await;
        assert!(admins(&world, &owners).await);
        assert!(!admins(&world, &told).await);
        let hers = world.write(Participant::Person(ann), Some(&owners), "hello");
        world.ended(&hers.await.unwrap()).await;
        assert!(!admins(&world, &owners).await, "she wrote in it");

        // A file from before the update, with her word and without.
        as_before_words_were_kept(root, project);
        let copy = world.restored_beside(root).await;
        log_read(root, &copy).await;
        trusts(&copy).await;
        assert!(!admins(&copy, &owners).await);
        assert!(!admins(&copy, &told).await);
        let (alone, _) = copy.finish(None, "hello").await;
        assert!(admins(&copy, &alone).await);
    });
}

/// A Task that was in another Project of this machine, whose log alone had who
/// wrote there: once there is another member its Agent is no admin's, nor is
/// one it writes to, though that was at work before and nothing is started
/// anew. The Task says why. So it stays as that member goes; who writes only to
/// its Person loses nothing, but in a copy restored.
#[test]
fn one_no_log_here_names_lowers_those_at_work_too() {
    const WHY: &str = "Banda could not tell who wrote in this Task, so its Agent now works with a \
                       member's rights. For admin work, start a new Task.";
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let before = async |world: &World| {
        trusts(world).await;
        let (home, _) = world.beside("Home").await;
        trusts(&home).await;
        let (came, _) = home.finish(None, "remember figs").await;
        let moved = home.move_to(home.person(), &came, world.project);
        moved.await.unwrap();
        let (works, _) = world.finish(None, "remember apples").await;
        let (alone, _) = world.finish(None, "remember pears").await;
        [came, works, alone]
    };
    let joins = |owner, project, _: &[Value; 3]| {
        as_before_words_were_kept(root, project);
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    };
    let after = async |world: &World, [came, works, alone]: [Value; 3]| {
        log_read(root, world).await;
        let says_why = async |task: &Value| {
            world.until(task, |view| says(view, WHY) > 0).await;
        };
        assert!(admins(world, &works).await && admins(world, &alone).await);
        assert!(!admins(world, &came).await);
        says_why(&came).await;

        let its = agent_of(&world.thread(&came).await);
        let tell = json!({ "thread": works, "text": "hello from it" });
        world.call(its, "agents.tell", tell).await.unwrap();
        world.until(&works, settled(2)).await;
        assert!(!admins(world, &works).await, "it was at work before");
        says_why(&works).await;

        let copy = world.restored_beside(root).await;
        trusts(&copy).await;
        world.removes(ann).await;
        assert!(!admins(world, &came).await && !admins(world, &works).await);
        assert!(admins(world, &alone).await);
        // The copy's file alone says that no other wrote in this one.
        for task in [came, works, alone] {
            assert!(!admins(&copy, &task).await);
        }
    };
    let agents = || Agents::new(harnesses());
    across_a_restart_with(root, agents, before, joins, after);
}

/// A Project's file says who wrote in its Tasks, and whoever restores one may
/// have written it: no Agent has an admin's rights by what it says, once the
/// machine has another member. A Task begun in it since counts as any.
#[test]
fn a_restored_file_makes_no_agent_an_admins() {
    let root = tempfile::tempdir().unwrap();
    let (root, ann) = (root.path(), PersonId::new());
    let before = async |world: &World| {
        let (home, _) = world.beside("Home").await;
        home.project
    };
    let agents = || Agents::new(harnesses());
    let joins = |owner, _, _: &ProjectId| {
        roles::write_role(&root.join(".machine"), owner, ann, json!("member"));
    };
    let after = async |world: &World, home: ProjectId| {
        let hers = World {
            owner: ann,
            ..world.of(home)
        };
        trusts(&hers).await;
        let (task, _) = hers.finish(None, "remember figs").await;
        assert!(!admins(&hers, &task).await);
        // As one writes the file by hand: every word is the owner's, and the
        // Agent none this engine heard of.
        let agent = Participant::Agent(banda_kernel::AgentId::new());
        anns(root, home, ann, world.owner, agent);
        let sql = store_in(root, home).0;
        for table in ["agents_threads", "agents_turns"] {
            let forget = format!("UPDATE {table} SET person = NULL");
            sql.execute(&forget, []).unwrap();
        }
        // It says of the doubt itself that it is another Agent's.
        let doubts = "INSERT INTO agents_wrote (thread, agent, author)
            SELECT id, 'another', '{\"lost\":true}' FROM agents_threads";
        sql.execute(doubts, []).unwrap();
        let copy = hers.restored_beside(root).await;
        let of_its_own = "SELECT COUNT(*) FROM agents_wrote w
            JOIN agents_threads t ON t.id = w.thread AND t.agent = w.agent
            WHERE w.author = '{\"lost\":true}'";
        let kept = store_in(root, copy.project).0;
        let kept = kept.query_row(of_its_own, [], |row| row.get::<_, i64>(0));
        assert_eq!(kept.unwrap(), 1);
        trusts(&copy).await;
        assert!(!admins(&copy, &task).await, "by its file's word alone");
        let owners = world.of(copy.project);
        let (alone, _) = owners.finish(None, "hello").await;
        assert!(admins(&owners, &alone).await);
        world.removes(ann).await;
        assert!(!admins(&owners, &task).await);
    };
    across_a_restart_with(root, agents, before, joins, after);
}
