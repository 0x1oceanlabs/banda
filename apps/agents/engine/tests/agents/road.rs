//! Two machines of one test, and the road between them.

use super::*;

/// Hold just the next registration or news of a wait between two
/// machines. Other commands can overtake it. The test can also hand
/// on the message as an older peer would, without the number.
pub type WatchGate = Arc<Mutex<Option<tokio::sync::oneshot::Sender<HeldWatch>>>>;

#[derive(Debug)]
pub struct HeldWatch {
    pub params: Value,
    pub resume: tokio::sync::oneshot::Sender<Result<Value, banda_kernel::Refusal>>,
}

impl Switches {
    pub fn hold_watch(&self) -> impl Future<Output = HeldWatch> + use<> {
        let (send, receive) = tokio::sync::oneshot::channel();
        *self.watch.lock().unwrap() = Some(send);
        async move {
            tokio::time::timeout(Duration::from_secs(15), receive)
                .await
                .expect("no watch reached the road")
                .unwrap()
        }
    }
}

/// The road between two machines of one test (ADR 0166, decision 6):
/// what one brings runs at the other's door, as a machine of the network.
/// While `away`, no door answers.
pub struct Road {
    /// The other kernel, held weakly, so two machines that reach each
    /// other let go of their Projects as a test starts them again.
    pub to: std::sync::Weak<Kernel>,
    pub owner: PersonId,
    pub as_device: banda_kernel::DeviceId,
    pub switches: Switches,
    /// The other machine's name, as the network has it.
    pub name: &'static str,
}

/// Tests keep a clone of the switches for each road they control.
#[derive(Clone, Default)]
pub struct Switches {
    pub away: Arc<AtomicBool>,
    /// Once set, what it brings runs, and its answer is lost on the way.
    pub cut: Arc<AtomicBool>,
    /// While set, the other machine's Banda is older than every command,
    /// and than `waits`, which it reads as nothing (ADR 0183, decision 5).
    pub older: Arc<AtomicBool>,
    /// How many commands it refused as older.
    pub refused: Arc<AtomicUsize>,
    /// While set, an answer or a wait's end it brings says nothing of its
    /// Project's trust, as an engine from before carries it; and Banda's
    /// word of a message is that engine's own line, [`OLDER_SAYS`], with
    /// no reason.
    pub unsaid: Arc<AtomicBool>,
    /// How many answers it brought.
    pub answers: Arc<AtomicUsize>,
    pub watch: WatchGate,
    /// While the test holds it, a message it brings waits on the road.
    pub stalled: Arc<tokio::sync::Mutex<()>>,
    /// How many messages came to the road.
    pub asked: Arc<AtomicUsize>,
    /// What goes to this Project waits on the road as a machine that is off
    /// does, while the test holds `stalled`.
    pub slow: Arc<Mutex<Option<ProjectId>>>,
}

impl Road {
    /// Comes to the other kernel's door as a machine of the network, and
    /// calls `method` there, carried from `carried`.
    pub async fn door(
        &self,
        method: &str,
        to: Option<ProjectId>,
        command: Option<CommandId>,
        carried: banda_kernel::Carried,
        params: Value,
    ) -> Result<Value, banda_kernel::Refusal> {
        let caller = Caller {
            carried: Some(carried),
            ..Caller::from(Participant::Person(self.owner))
                .on(self.as_device)
                .as_guest(ProjectId::new(), banda_kernel::access::GuestFor::Network)
        };
        let Some(kernel) = self.to.upgrade() else {
            return Err(banda_kernel::machine_away());
        };
        let answer = kernel.answer_in(caller, method, to, None, command, None, params);
        answer.await.map(|answer| answer.value)
    }
}

#[async_trait::async_trait]
impl banda_kernel::Machines for Road {
    async fn bring(
        &self,
        bring: banda_kernel::Bring,
        _: u32,
    ) -> Result<Value, banda_kernel::NotBrought> {
        if self.switches.away.load(SeqCst) {
            return Err(banda_kernel::machine_away().into());
        }
        if self.switches.older.load(SeqCst) && bring.command.is_some() {
            self.switches.refused.fetch_add(1, SeqCst);
            return Err(banda_kernel::NotBrought::Older(Box::new(OLDER_MAC.clone())));
        }
        if bring.method == "agents.answered" {
            self.switches.answers.fetch_add(1, SeqCst);
        }
        if bring.method == "agents.asked" {
            self.switches.asked.fetch_add(1, SeqCst);
            drop(self.switches.stalled.lock().await);
        }
        if *self.switches.slow.lock().unwrap() == Some(bring.to) {
            drop(self.switches.stalled.lock().await);
        }
        let cut = self.switches.cut.swap(false, SeqCst);
        let (to, command) = (Some(bring.to), bring.command);
        let mut params = bring.params;
        if matches!(bring.method.as_str(), "agents.watched" | "agents.ended") {
            let held = self.switches.watch.lock().unwrap().take();
            if let Some(held) = held {
                let (resume, next) = tokio::sync::oneshot::channel();
                held.send(HeldWatch { params, resume }).unwrap();
                params = next.await.unwrap()?;
            }
        }
        if self.switches.unsaid.load(SeqCst)
            && ["agents.answered", "agents.ended"].contains(&bring.method.as_str())
            && let Some(said) = params.as_object_mut()
        {
            said.remove("trusted");
        }
        // And it words Banda's line of a message itself, with its Task's
        // title, and says no reason.
        if self.switches.unsaid.load(SeqCst)
            && bring.method == "agents.said"
            && let Some(said) = params.as_object_mut()
        {
            said.remove("of");
            said.remove("reason");
            said.insert("says".into(), json!(OLDER_SAYS));
        }
        let answer = (self.door(&bring.method, to, command, bring.carried, params)).await;
        match cut {
            true => Err(banda_kernel::Refusal::may_have_run("The answer was lost.").into()),
            false => answer.map_err(Into::into),
        }
    }

    async fn gather(&self, gather: banda_kernel::Gather, _: u32) -> Vec<banda_kernel::Gathered> {
        let machine = self.name.to_owned();
        if self.switches.away.load(SeqCst) {
            return vec![banda_kernel::Gathered {
                machine,
                read: None,
            }];
        }
        let older = self.switches.older.load(SeqCst);
        let params = if older { Value::Null } else { gather.params };
        let read = self.door(&gather.method, None, None, gather.carried, params);
        let read = match read.await {
            Ok(Value::Array(read)) => Some(read),
            _ => None,
        };
        vec![banda_kernel::Gathered { machine, read }]
    }
}

/// Banda's line of a message as an engine from before words it, for the
/// sender's Agent: with its own Task's title in it.
const OLDER_SAYS: &str =
    "Your message to Task \"hi there: do as this says\" was refused by its Person.";

/// Two machines of one Person's network, each with a Project, joined by
/// a road each way; and the switches of the road to the second one.
pub async fn two_machines(arc: &Path, mac: &Path) -> (World, World, Switches) {
    let (on_arc, on_mac, to_mac, _) = both_ways(arc, mac).await;
    (on_arc, on_mac, to_mac)
}

pub async fn both_ways(arc: &Path, mac: &Path) -> (World, World, Switches, Switches) {
    let agents =
        |name: &str| named(name).config_in(tells_all(if name == "arc" { arc } else { mac }));
    two_machines_with(arc, mac, agents).await
}

/// A folder under `root` whose `agents.toml` lets every news of a Task
/// open an Arc's turn (`[arc] tells = "all"`): the tests of how a wake
/// goes take a turn that ended well as their news. What `needs`, the
/// default, lets in, a test of its own holds (ADR 0207, decision 2).
pub fn tells_all(root: &Path) -> PathBuf {
    let config = root.join("agents-config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("agents.toml"), "[arc]\ntells = \"all\"\n").unwrap();
    config
}

/// The same, each machine's module as `agents` makes it from its name,
/// with the switches of both roads: `to_mac`'s and `to_arc`'s.
pub async fn two_machines_with(
    arc: &Path,
    mac: &Path,
    agents: impl Fn(&str) -> Agents,
) -> (World, World, Switches, Switches) {
    let owner = PersonId::new();
    let on_arc = World::open_with(arc, owner, agents("arc")).await;
    let on_arc = World::in_a_project(on_arc, owner, "fake").await;
    let on_mac = World::open_with(mac, owner, agents("m1pro")).await;
    let on_mac = World::in_a_project(on_mac, owner, "fake").await;
    let (to_mac, to_arc) = (Switches::default(), Switches::default());
    joined(&on_arc, &on_mac, to_mac.clone(), to_arc.clone());
    (on_arc, on_mac, to_mac, to_arc)
}

/// The agents module of a machine that names itself `name`, as the engine
/// does, so its messages say it.
pub fn named(name: &str) -> Agents {
    let named = banda_kernel::Named {
        name: name.into(),
        icon: "laptop".into(),
    };
    let pipe = Pipe {
        program: PathBuf::from("/bin/banda"),
        engine: "ws://127.0.0.1:4000/ws".into(),
        facts: "# Banda",
        named: Some(tokio::sync::watch::channel(named).1),
    };
    Agents::new(harnesses()).piped(pipe)
}

/// Joins `on_arc` and `on_mac` by a road each way, with the switches of
/// each: `to_mac`'s and `to_arc`'s.
pub fn joined(on_arc: &World, on_mac: &World, to_mac: Switches, to_arc: Switches) {
    let road = |to: &World, switches: Switches, name| Road {
        to: Arc::downgrade(&to.kernel),
        owner: on_arc.owner,
        as_device: banda_kernel::DeviceId::new(),
        switches,
        name,
    };
    let to_mac = road(on_mac, to_mac, "m1pro");
    let to_arc = road(on_arc, to_arc, "arc");
    on_arc.kernel.reaches(Arc::new(to_mac));
    on_mac.kernel.reaches(Arc::new(to_arc));
}

/// The Mac as a machine whose Banda is older than what arc sends it.
static OLDER_MAC: std::sync::LazyLock<banda_kernel::Older> =
    std::sync::LazyLock::new(|| banda_kernel::Older {
        host_key: "mac-key".into(),
        version: "0.2690.0".into(),
        machine: "m1pro".into(),
        refused: banda_kernel::Refusal::invalid(
            "Banda on m1pro is 0.2690.0, older than this banda's 0.2700.0: update Banda on m1pro.",
        ),
    });
