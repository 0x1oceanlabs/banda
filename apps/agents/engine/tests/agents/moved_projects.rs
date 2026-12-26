use super::*;

impl World {
    /// Whether `task` calls its owner, as their list says it.
    async fn calls(&self, task: &Value) -> bool {
        let stands = self.listed(task).await.stands;
        stands.is_some_and(|stands| stands.calls.is_some() && !stands.quiet)
    }
}

impl World {
    /// Waits until `task` calls its owner, or does not: `calls`.
    async fn calls_by(&self, task: &Value, calls: bool) {
        let said = async {
            while self.calls(task).await != calls {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        let said = tokio::time::timeout(Duration::from_secs(30), said).await;
        assert!(said.is_ok(), "it calls its owner: never {calls}");
    }
}

/// What `begins` does in a Project of `root` on another machine of its
/// owner's: whom that machine knew them as, the Project, and its answer.
/// What `root` keeps of the machine goes, its members with it, so its
/// Project is as it comes to this one.
fn begun_elsewhere<T>(
    root: &Path,
    begins: impl AsyncFnOnce(&World) -> T,
) -> (PersonId, ProjectId, T) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let begun = runtime.block_on(async {
        let world = World::told_all(root).await;
        let made = begins(&world).await;
        (world.owner, world.project, made)
    });
    runtime.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    std::fs::remove_dir_all(root.join(".machine")).unwrap();
    begun
}

/// A Project another machine of the owner's began names them by the ID
/// they had there. Here its Tasks call no one until this machine learns
/// that ID is its owner's, while the Project is open too; then they call
/// them again and wake their Arc, and do as the engine starts again,
/// before the network said the ID once more. Where it says it no more by
/// the time the engine is up, they do not (#5215).
#[test]
fn a_task_of_a_moved_project_calls_its_owner_once_their_id_there_is_known() {
    let root = tempfile::tempdir().unwrap();
    let (there, project, (task, left)) = begun_elsewhere(root.path(), async |world| {
        let (task, _) = world.finish(None, "hello").await;
        (task, world.finish(None, "written in there alone").await.0)
    });
    let owner = PersonId::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let world = opened_as(root.path(), owner, project).await;
        let (names, said) = tokio::sync::watch::channel(vec![owner]);
        let door = banda_kernel::devices::router(world.kernel.clone(), Named(said), "test");
        let (arc, _) = world.finish(None, "the Arc").await;
        make_arc(&world, &arc, None).await;
        assert!(!world.calls(&task).await, "it calls no one");
        // It acts for no one here, whoever writes in it: no Arc hears of it.
        world.finish(Some(&task), "one").await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(woken_for(&world.thread(&arc).await, &task), 0);

        names.send(vec![owner, there]).unwrap();
        world.calls_by(&left, true).await;
        assert!(world.calls(&task).await, "it calls its owner");
        // What stood before is told to no Arc one by one; what comes is.
        assert_eq!(woken_for(&world.thread(&arc).await, &left), 0);
        world.finish(Some(&task), "two").await;
        world.until(&arc, |v| woken_for(v, &task) > 0).await;
        drop(door);
    });
    runtime.shutdown_timeout(Duration::from_secs(5));
    let_go(root.path());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let carries = banda_agents::moving::Carries::new();
        let agents = Agents::new(harnesses()).carried_by(carries.clone());
        let world = opened_with(root.path(), owner, project, agents).await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(world.calls(&left).await, "it calls them still");

        let (_names, said) = tokio::sync::watch::channel(vec![owner]);
        let door = banda_kernel::devices::router(world.kernel.clone(), Named(said), "test");
        carries.by(Arc::new(Given {
            stuck: false,
            said: given().0,
        }));
        world.calls_by(&left, false).await;
        drop(door);
    });
}

/// A Task that names the owner by their ID on another machine is theirs in
/// the Project of this machine it moves into, whose own rows named none
/// but them, also where that ID is learned only then (#5215). And the Arc
/// they had there hears from then on of what comes to their turn here.
#[test]
fn a_task_that_moves_on_here_from_a_moved_project_stays_its_owners() {
    let root = tempfile::tempdir().unwrap();
    let (there, project, (task, left, arc)) = begun_elsewhere(root.path(), async |world| {
        let (task, _) = world.finish(None, "hello").await;
        let (left, _) = world.finish(None, "stays there").await;
        let (arc, _) = world.finish(None, "the Arc").await;
        make_arc(world, &arc, None).await;
        (task, left, arc)
    });
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        let world = opened_as(root.path(), PersonId::new(), project).await;
        let (names, said) = tokio::sync::watch::channel(vec![world.owner]);
        let door = banda_kernel::devices::router(world.kernel.clone(), Named(said), "test");
        let (beside, _) = world.beside("Beside").await;
        let moved = world.move_to(world.person(), &task, beside.project);
        moved.await.unwrap();
        assert!(!beside.calls(&task).await, "their ID there is not known");

        names.send(vec![world.owner, there]).unwrap();
        beside.calls_by(&task, true).await;
        world.calls_by(&left, true).await;
        let (ours, _) = beside.finish(None, "of the owner here").await;
        world.until(&arc, |v| woken_for(v, &ours) > 0).await;

        // Once known, the ID goes with a Task that moves on.
        let (third, _) = world.beside("Third").await;
        let moved = world.move_to(world.person(), &left, third.project);
        moved.await.unwrap();
        assert!(third.calls(&left).await, "it calls them as it lands");
        drop(door);
    });
}

/// #5368: a Task a member's Agent began is theirs still in another Project
/// it moved to, with the Task whose Agent began it deleted: it calls them,
/// not the owner, as one the owner's Agent began does. Once they are removed,
/// it goes on for the owner who writes in it (#5369).
#[test]
fn a_task_a_members_agent_began_is_theirs_wherever_it_moves() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let runtime = || tokio::runtime::Runtime::new().unwrap();
    let first = runtime();
    let (owner, project) = first.block_on(async {
        let world = World::new(root).await;
        world.finish(None, "mine").await;
        (world.owner, world.project)
    });
    first.shutdown_timeout(Duration::from_secs(5));
    let_go(root);
    let ann = PersonId::new();
    roles::write_role(&root.join(".machine"), owner, ann, json!("member"));

    runtime().block_on(async {
        let world = opened_with(root, owner, project, carried_by(&given().0, false)).await;
        let (beside, _) = world.beside("Beside").await;
        let mut moved = Vec::new();
        for who in [ann, owner].map(Participant::Person) {
            let sent = world.write(who, None, "hello").await.unwrap();
            let agent = agent_of(&world.ended(&sent).await);
            let begun = world.write(agent, None, "look around").await.unwrap();
            world.ended(&begun).await;
            let (began, task) = (&sent["task"], begun["task"].clone());
            // Its answer came back to the one that asked.
            world.until(began, settled(2)).await;
            (world.move_to(world.person(), &task, beside.project).await).unwrap();
            world.archive(world.person(), began, true).await.unwrap();
            world.delete(world.person(), began).await.unwrap();
            moved.push(task);
        }
        world.removes(ann).await;

        for (task, mine) in moved.iter().zip([false, true]) {
            assert_eq!(beside.calls(task).await, mine, "whose it is");
            let sent = beside.send(Some(task), "go on").await;
            let view = beside.ended(&sent).await;
            // The turn's own: that its standing fell may be said after it.
            let said = last_reply_in(&view, &sent["turn"]);
            assert!(!view.held && said.ends_with("go on"), "{said}");
        }
    });
}
