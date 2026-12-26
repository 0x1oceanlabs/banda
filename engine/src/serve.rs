//! `banda serve`: the one engine of this machine (ADR 0001, decision 1).
//! It opens the Projects under the root with their modules and serves the API
//! on this machine only.
//!
//! It knows how the run before left (`run.rs`), and keeps a crash as a
//! Problem before it opens anything. It is whole before clients find it:
//! an `engine.json` it finds is the run before's, and goes at once; it
//! opens every Project, with its modules' migrations and the outbox's
//! recovery, and only then says where it listens, in `engine.json`. It
//! listens on the port the run before did when that is free, so the
//! address its Agents' passes name stays across a restart (ADR 0086,
//! decision 1; ADR 0083, decision 2). Asked to stop, as it opens too, it
//! says so at once; as it stops, it keeps its sessions' passes for the
//! next run, and says that it stopped.
//!
//! As macOS's launchd job (`service/launchd.rs`) it stops with exit 0,
//! which launchd leaves stopped, where another engine holds its state's
//! lock, and where it started again after a crash three times within a
//! minute. It opens its app, hidden, when it has none, from once it is
//! whole until it is asked to stop (`service/app.rs`). On macOS it keeps
//! its job's plist where "Start Banda at login" says, the job or not; on
//! Linux, as its systemd unit's own process, its unit's file, enabled
//! while the setting is on and naming its own program
//! (`service/unit_file.rs`).
//!
//! While its Agents work, and while plugged in if the Person says so, it
//! keeps its machine from idle sleep, until it stops (ADR 0097).
//!
//! Asked by the updates module to move onto a new copy, it stops as asked
//! to stop, and `main` then runs that copy in its place (`moving.rs`;
//! ADR 0119, decision 3). The window's child does not move: it restarts
//! with Banda.

use crate::apps::{self, HostContext};
use crate::places::{FOLDER, HOST, Places, Running, from_checkout};
use crate::run::{self, Before, Left, Run};
use crate::service::{self, app, launchd, unit_file};
use crate::{Failure, build_id, parent};
use banda_agents::Pipe;
use banda_harnesses::Harnesses;
use banda_harnesses::carried::{Carried, Here, Node};
use banda_kernel::api::{self, OwnerSecret};
use banda_kernel::devices::{self, Devices as _};
use banda_kernel::{Hands, Kernel, Working};
use banda_machines::Machine;
use banda_network::Paired;
use banda_updates::restart::{Moves, Restart};
use futures::FutureExt as _;
use std::fs::{File, TryLockError};
use std::path::Path;

/// How an engine serves, by what started it.
#[derive(Debug, Default)]
pub struct Serving {
    /// The port on 127.0.0.1; 0 takes the one it listened on last.
    pub port: u16,
    /// For a window that starts it: it runs until its stdin closes, and
    /// prints where it listens on its first line.
    pub with_parent: bool,
    /// Why it is the window's child, not the session's service, which
    /// `banda status` says.
    pub child: Option<String>,
    /// Whether it is macOS's launchd job (`launchd::begin`).
    pub job: bool,
}

impl Serving {
    /// The window's child, for the reason `why`.
    pub fn child(why: impl Into<String>) -> Serving {
        Serving {
            with_parent: true,
            child: Some(why.into()),
            ..Serving::default()
        }
    }
}

/// How long an engine waits for the state folder's lock before it says
/// another engine runs there.
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Takes `lock`, waiting [`LOCK_WAIT`] for it to be let go. An engine that
/// just ended lets go of it with its last process: a child it was starting
/// as it was killed holds the lock until that child runs its program, a
/// moment that a busy machine stretches (#2282).
async fn lock_soon(lock: &File) -> Result<(), TryLockError> {
    let until = std::time::Instant::now() + LOCK_WAIT;
    loop {
        match lock.try_lock() {
            Err(TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            taken => return taken,
        }
    }
}

/// Runs until a signal, or until stdin closes when `with_parent` is set: a
/// window that starts the engine holds its stdin, and reads where the
/// engine listens from its first line of output.
pub async fn serve(places: Places, serving: Serving) -> Result<(), Failure> {
    let Serving {
        port,
        with_parent,
        child,
        job,
    } = serving;
    // What its welcome says to every window (ADR 0119, decision 6), as
    // `banda serve`'s own process or `banda start`'s.
    banda_kernel::set_build(build_id::own());
    std::fs::create_dir_all(&places.state).map_err(Failure::broken)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(places.lock())
        .map_err(Failure::broken)?;
    match lock_soon(&lock).await {
        Ok(()) => {}
        // launchd would start it again and again while the other runs.
        Err(TryLockError::WouldBlock) if job => {
            tracing::warn!(
                "another engine runs with this state folder: this launchd job stops, and \
                 launchd leaves it stopped"
            );
            return Ok(());
        }
        Err(TryLockError::WouldBlock) => {
            return Err(Failure::broken(
                "Banda's engine already runs with this state folder.",
            ));
        }
        Err(TryLockError::Error(error)) => return Err(Failure::broken(error)),
    }
    // Each settings file's schema goes where the files' `#:schema` lines
    // point, for an editor (ADR 0016): written by the engine, which every
    // window and every `banda` of this machine reaches.
    let schemas = places.config.join("schemas");
    if let Err(error) = apps::SETTINGS.export(&schemas) {
        tracing::warn!(
            folder = %schemas.display(),
            %error,
            "the settings' schemas were not written"
        );
    }
    let (before, last_port) = run::before(&places);
    let last_door = run::door_before(&places);
    // Whatever `engine.json` says now, the run before said: no client
    // waits on an engine that is still opening.
    places.withdraw();
    match before {
        Before::Crashed => {
            tracing::warn!(
                "the engine's last run ended without stopping: it crashed, or was killed"
            );
            run::keep_crash(&places);
        }
        Before::Left(left) => tracing::info!(?left, "the engine's last run left"),
        Before::None => {}
    }
    // launchd puts no limit on starts, as systemd's unit has. Counted
    // first, so a start that crashes in what follows counts too.
    let gives_up = before == Before::Crashed
        && job
        && run::crash_starts(&places, banda_kernel::now_ms()) >= run::CRASH_STARTS;
    // What a run that did not say it stopped left running goes before
    // this one starts anything, the one that gives up too; on Linux the
    // unit stopped it already.
    #[cfg(target_os = "macos")]
    crate::children::stop_left(&places, before).await;
    if gives_up {
        tracing::error!(
            "the engine started again after a crash {} times within a minute: this launchd \
             job stops, and the next client starts it",
            run::CRASH_STARTS
        );
        return Ok(());
    }
    open_files();
    let owner = places.owner().map_err(Failure::broken)?;
    // Banda's own git finds no hooks in an empty folder of its state on
    // Windows, never in `\dev\null` on the current drive (ADR 0090,
    // decision 3).
    #[cfg(windows)]
    banda_git_cli::no_hooks_in(&places.state.join("no-hooks")).map_err(Failure::broken)?;
    let program = std::env::current_exe().map_err(Failure::broken)?;
    // The app the job opens when it has none (macOS).
    let to_keep = app::to_keep(&places, &program, job);
    // Banda Dev reads Banda's list of Accounts (ADR 0158, decision 4).
    let accounts = places.accounts();
    #[cfg(unix)]
    if accounts.list != places.harnesses() {
        match banda_settings::accounts::share(&places.harnesses(), &accounts.list) {
            Ok(shared) if shared == Default::default() => {}
            Ok(shared) => tracing::info!(
                moved = ?shared.moved,
                had = ?shared.had,
                "Banda Dev's Accounts are Banda's now: its own list stays beside as harnesses.toml.before"
            ),
            Err(error) => tracing::warn!(%error, "Banda Dev keeps its own list of Accounts"),
        }
    }
    let harnesses = Harnesses::load(&places.harnesses()).map_err(Failure::broken)?;
    let listener = listen(port, last_port).await?;
    let port = listener.local_addr().map_err(Failure::broken)?.port();
    // This machine's host key and the devices it paired, and the door
    // they come in by (ADR 0124).
    let paired = Paired::open(&places.state, owner).map_err(Failure::broken)?;
    let door = listen_at_door(crate::places::door_port(), last_door).await?;
    let door_port = door.local_addr().map_err(Failure::broken)?.port();
    paired.at_door(door_port);
    let run = Run::began(&places, port).with_door(door_port);
    // Whether the fence holds here, found once (ADR 0083), before the
    // engine runs any program of its own on the host.
    let environment = crate::fence::environment(&places).await;
    // Inside this Banda, `banda` is this program (ADR 0141, decision 4).
    crate::places::also_named(&program, &places.data);
    let environment = environment.banda(&program);
    // An engine started before the desktop told the user manager of its
    // display lends its programs the one it told of since.
    let environment = environment.session(crate::service::lent);
    // A terminal's program starts in the holder, apart from the engine,
    // and goes on in the next engine after a planned restart (ADR 0175).
    #[cfg(unix)]
    let handover = banda_terminal::Handover::default();
    #[cfg(unix)]
    let (environment, holders) = crate::hold::held(
        environment,
        &places,
        &program,
        hold_unit(&places).as_deref(),
        &handover,
    )
    .await;
    let kept = environment.kept();
    // Each Harness's and Terminal's program noted while it runs, for the
    // next engine to stop should this one crash.
    #[cfg(target_os = "macos")]
    let (environment, noting) = crate::children::noted(environment, &places);
    let (carried, node) = carried(&program);
    harnesses.carry(carried);
    harnesses.accounts_in(accounts.roots());
    // Heard from here on: a TERM as the engine opens, or as soon as it
    // says where it listens, stops it as any other does, not by the
    // signal's default.
    #[cfg(unix)]
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
    #[cfg(not(unix))]
    let mut term = None::<()>;
    // A secret for this run of the engine: whoever has it is the owner.
    // An engine that moved onto this copy in its own process keeps its
    // own, as it keeps its port: its windows reconnect as after a blip.
    let secret = match places.kept_secret() {
        Some(kept) => kept,
        None => banda_kernel::secret().map_err(Failure::broken)?,
    };
    let running = Running {
        protocol: devices::PROTOCOLS.max,
        protocols: Some(devices::PROTOCOLS),
        port,
        secret,
        build: build_id::own(),
        version: Some(env!("BANDA_VERSION").to_owned()),
        channel: Some(crate::places::channel()),
        since: Some(banda_kernel::now_ms()),
        pid: Some(std::process::id()),
        unit: own_unit().or_else(|| job.then(|| launchd::label_of(&places))),
        child,
        pid_ns: crate::places::pid_ns(),
        door: Some(door_port),
        host_key: Some(paired.host_key_text()),
    };
    // What this machine is called and drawn by: found once, as it is,
    // and named over that by its machine.toml.
    let machine = Machine::new(&places.config, banda_machines::found().await);
    // Every Thread's session reaches the engine through this program's
    // `banda mcp` (ADR 0019), and is told Banda's facts (ADR 0165).
    let pipe = Pipe {
        program,
        engine: running.url(),
        facts: banda_skill::brief(),
        named: Some(machine.named()),
    };
    // A child too, so a plist left in LaunchAgents goes as the setting
    // goes off.
    if cfg!(target_os = "macos") {
        launchd::follow_login(&places, machine.starts_at_login());
    } else if let Some(unit) = running.unit.as_deref() {
        // As its unit's own process, so its unit's file names this copy.
        unit_file::follow_login(
            &places,
            unit,
            pipe.program.clone(),
            machine.starts_at_login(),
        );
    }
    // The Turns that run, which hold the machine awake as machine.toml
    // says; the system lets the hold go too, should the engine crash.
    let working = Working::new();
    let awake = banda_machines::awake::keep(working.count(), machine.awake());
    // By its host key, at the relay machine.toml names (ADR 0177): each
    // stream a device opens there is one more pipe to the door. First, so
    // the doors said next say that relay too (ADR 0164, decision 3).
    let (to_door, pipes) = devices::pipes();
    paired.answer_at_key(machine.relay(), to_door);
    // And its door on the tailnet, served as machine.toml says (ADR 0152).
    paired.serve_door(machine.serves_door(), crate::places::served_port());
    // Its battery and why it is awake, for other machines' windows: read
    // only while one hears `machine.power`.
    let power = banda_machines::power::Meter::new(awake.why());
    // The apps module hands the kernel each App installed from a folder,
    // a module of its own run by its worker on the Node this host has
    // (ADR 0126): those installed before as it is built, and each
    // installed later through the registry, while it runs.
    let registry = banda_kernel::Registry::new();
    let own = crate::modules::described();
    let listed = own.iter().map(|app| app.app.clone()).collect();
    let installed =
        banda_apps::Apps::new(own, places.installed()).serving(registry.clone(), node.clone());
    // The road to other machines' doors, as their guest: a Task's carry
    // and a Project's move go by it (ADR 0125; ADR 0184, decision 7).
    let roads = crate::reach::Roads {
        paired: paired.clone(),
        config: places.config.clone(),
        named: machine.named(),
    };
    let builder = Kernel::builder(&places.root, &places.data, owner)
        .machine(places.machine())
        .named(machine.named())
        .also_named(paired.whose_network().borrow().clone())
        .apps(listed)
        .registry(registry)
        .power(move || power.stream())
        // Every Project's programs run on this host, as the Person's own
        // do (ADR 0084), a Harness's behind the fence where it holds (ADR
        // 0083).
        .environment(environment)
        .copier(apps::copier())
        // A Project's file sealed to the Person's keys, which the
        // network's log says (ADR 0184, decision 5).
        .sealer(paired.clone())
        .mover(roads.clone())
        .starters(apps::starters())
        .own(places.own())
        .passes(places.passes());
    // A start that comes back from a copy that did not start takes back
    // the stores that copy stepped (#3373).
    let copies = places.data.join("engine");
    let now = banda_kernel::now_ms();
    let builder = match banda_updates::guard::came_back(&copies, banda_system::version(), now) {
        Some(from) => builder.back_from(from),
        None => builder,
    };
    // The tokens the bytes module gives, which the engine serves beside
    // its API (ADR 0106, step 4a).
    let bytes = banda_bytes::Bytes::new();
    // The terminals open and the Person's last key, and how the engine
    // moves onto a new copy, for the updates module (ADR 0119).
    let hands = Hands::new();
    let restart = Restart::new(moves(with_parent));
    // Every engine part in the list of Apps (ADR 0062, decision 11).
    let carries = banda_agents::moving::Carries::new();
    let windows = banda_notifications::Windows::default();
    let inboxes = banda_calls::Inboxes::default();
    let doings = banda_agents::HeardDoings::default();
    let calls = banda_terminal::HeardCalls::default();
    let pulls = banda_pulls::HeardPulls::default();
    let host = HostContext {
        places: &places,
        harnesses: &harnesses,
        pipe: &pipe,
        kept: &kept,
        machine: &machine,
        working: &working,
        bytes: &bytes,
        hands: &hands,
        restart: &restart,
        apps: &installed,
        devices: &paired,
        windows: &windows,
        inboxes: &inboxes,
        doings: &doings,
        calls: &calls,
        pulls: &pulls,
        node: node.as_ref(),
        lays: &banda_agents::laying::LaysOut::new(),
        carries: &carries,
        #[cfg(unix)]
        handover: &handover,
    };
    // The Apps installed before this start come after Banda's own.
    let builder = (installed.at_start().into_iter())
        .fold(apps::serve(builder, &host), |builder, (served, app)| {
            builder.added(served, app)
        });
    // While its stores open, which an update's steps can make long, it
    // says so with the kernel's beat, for the update's guard (#3373).
    let beating = tokio::spawn(banda_updates::guard::say_opening(
        places.state.clone(),
        env!("BANDA_VERSION"),
    ));
    let opening = builder.open();
    let opened = tokio::select! {
        opened = opening => Some(opened),
        () = terminated(&mut term) => None,
    };
    beating.abort();
    let Some(opened) = opened else {
        tracing::info!("the engine stops as it opens");
        run.left(Left::Stopping);
        #[cfg(unix)]
        crate::hold::stopping(holders, handover.clone(), &places, with_parent).await;
        return Ok(());
    };
    let kernel = opened.map_err(Failure::broken)?;
    // What the last engine handed over in a Project that did not open.
    #[cfg(unix)]
    crate::hold::stop(handover.leftovers());

    // The Person's Quiet goes to the machines of a team where they are
    // a member, as the window dialled them (#2867); and every go to
    // another machine, a device's or this machine's, the same hello (#3045).
    // Lent before anything below goes to one.
    paired.goes_by(std::sync::Arc::new(crate::hello::Lent));
    // This machine's window brings the machines of `hosts.toml` by it
    // (`network.bring`, #3380).
    paired.by_ssh(crate::there::here(&places));

    // What a Project delivers to a Project of another machine of the
    // network goes by their doors (ADR 0166, decision 6).
    kernel.reaches(std::sync::Arc::new(crate::peers::Peers::new(
        paired.clone(),
        kernel.clone(),
    )));

    // The network's log goes between its machines themselves (ADR
    // 0164, decision 6).
    banda_network::meeting::keep(
        paired.clone(),
        std::sync::Arc::new(crate::meet::Doors(paired.clone(), kernel.clone())),
    );

    let identity = OwnerSecret {
        secret: running.secret.clone(),
        owner,
    };
    let engine = format!("banda {}", env!("BANDA_VERSION"));
    // The door serves a file's bytes and a page as the API's port does,
    // so a pipe that carries only the door carries them too.
    let at_door = devices::router(kernel.clone(), paired.clone(), engine.clone())
        .merge(api::bytes(bytes.clone()));

    // A Task's move goes by this engine's own methods and by other
    // machines' doors from now on (ADR 0125). After the door, which says
    // the owner's other names: a Project keeps those it had until then
    // (`Carries::given`).
    carries.by(std::sync::Arc::new(crate::reach::Reach {
        kernel: kernel.clone(),
        owner,
        roads,
        kept: crate::reach::Kept::default(),
    }));

    // And the window's page, where this engine carries it, for a browser
    // that comes to the door (ADR 0124; SE5).
    let says = door_says(&machine, &paired);
    let at_door = match crate::page::Page::find(&pipe.program, from_checkout()) {
        Some(page) => {
            tracing::info!(files = %page.root().display(), "the door serves the window's page");
            // It may connect to the other machines of its network, at
            // the doors each says, and to those its devices were handed,
            // besides this door.
            let others = paired.clone();
            let page = page
                .connecting(move || others.other_doors())
                .beside_copies(copies);
            at_door.merge(page.router(says))
        }
        None => at_door.route("/", axum::routing::get(says)),
    };
    let router = api::router(kernel.clone(), identity, engine).merge(api::bytes(bytes));
    // Whole now: clients may find it.
    places.announce(&running).map_err(Failure::broken)?;
    if with_parent {
        // And where the window listens for `banda menu`, so the CLI and
        // the window find it the same way.
        let mut line = serde_json::to_value(&running).map_err(Failure::broken)?;
        line["window"] = places.window().display().to_string().into();
        println!("{line}");
    }
    tracing::info!(port = running.port, root = %places.root.display(), "the engine serves");
    // What calls a Person is told by the window they look at, or, while
    // they look at none, by each, and pushed (ADR 0196).
    let telling = {
        let (places, kernel) = (places.clone(), kernel.clone());
        banda_notifications::start(paired.clone(), windows, move |person, teller| {
            crate::calling::follow(places.clone(), kernel.clone(), person, teller)
        })
    };
    // What waits for each Person, read as them for each window of theirs
    // that asks (P4-5b).
    {
        let kernel = kernel.clone();
        let handed = crate::inbox::Handed {
            doings,
            calls,
            pulls,
        };
        inboxes.open_with(move |reader| crate::inbox::open(kernel.clone(), handed.clone(), reader));
    }
    let keeping = to_keep.map(|app| tokio::spawn(app::keep_open(app::Mac::of(&places), app)));
    let keeps = keeping.as_ref().map(tokio::task::JoinHandle::abort_handle);

    let asked = run.clone();
    let secret_kept = (places.clone(), running.secret.clone());
    let draining = working.clone();
    let stop = async move {
        tokio::select! {
            () = stopped(with_parent, term) => drained(&draining).await,
            program = restart.asked() => {
                tracing::info!("the engine stops to move onto its new copy");
                let (places, secret) = secret_kept;
                if let Err(error) = places.keep_secret(&secret) {
                    tracing::warn!(%error, "the new copy takes a new secret: windows connect again");
                }
                crate::moving::asked(program);
            }
        }
        // Asked to stop: what ends it from here on ends it as asked, and
        // it opens its app no more.
        asked.left(Left::Stopping);
        if let Some(keeps) = keeps {
            keeps.abort();
        }
    };
    // Each listener closes as it is asked to stop, and it goes on only
    // once the door's are gone too: the next engine finds its port free.
    let stop = stop.shared();
    // Both of the door's listeners are `Pipes`, which hold each connection
    // to the door's bounds before a key is proved, as its connect info
    // says what it knows of each (#3376).
    let at_door = at_door.into_make_service_with_connect_info::<devices::Knock>();
    let (served, at_door, by_key) = tokio::join!(
        axum::serve(listener, router)
            .with_graceful_shutdown(stop.clone())
            .into_future(),
        axum::serve(devices::Pipes::from(door), at_door.clone())
            .with_graceful_shutdown(stop.clone())
            .into_future(),
        axum::serve(pipes, at_door)
            .with_graceful_shutdown(stop)
            .into_future(),
    );
    if let Err(error) = at_door.and(by_key) {
        tracing::warn!(%error, "the door stopped serving");
    }
    if let Some(keeping) = keeping {
        keeping.abort();
    }
    telling.abort();
    kernel.stopping();
    #[cfg(unix)]
    crate::hold::stopping(holders, handover, &places, with_parent).await;
    drop(awake);
    places.withdraw();
    // Before the lock goes, as the next engine may take it at once.
    #[cfg(target_os = "macos")]
    drop(noting);
    run.left(Left::Stopped);
    drop(lock);
    served.map_err(Failure::broken)
}

#[cfg(unix)]
type Term = Option<tokio::signal::unix::Signal>;
#[cfg(not(unix))]
type Term = Option<()>;

/// Listens on `port`, or when it is 0, on the port the run before did when
/// it is free, else on any.
async fn listen(port: u16, last: Option<u16>) -> Result<tokio::net::TcpListener, Failure> {
    if port == 0
        && let Some(last) = last
    {
        match tokio::net::TcpListener::bind((HOST, last)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => tracing::info!(last, %error, "the engine listens on another port"),
        }
    }
    tokio::net::TcpListener::bind((HOST, port))
        .await
        .map_err(Failure::broken)
}

/// Listens for the door on `asked`, the port this Banda asks for first,
/// else on the one the run before's door had, else on any: a busy port
/// never keeps a window from its own engine, as `engine.json` says where
/// the door is, and a door that had to move stays where it moved to.
async fn listen_at_door(asked: u16, last: Option<u16>) -> Result<tokio::net::TcpListener, Failure> {
    for port in [Some(asked).filter(|port| *port != 0), last]
        .into_iter()
        .flatten()
    {
        match tokio::net::TcpListener::bind((HOST, port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => tracing::info!(port, %error, "the door listens on another port"),
        }
    }
    tokio::net::TcpListener::bind((HOST, 0))
        .await
        .map_err(Failure::broken)
}

/// What the door answers a plain `GET /`: one line, this machine's name
/// and its host key, for a person who checks a pipe to it with `curl`
/// (ADR 0124's first try). Every challenge says the key; the name is what
/// every window that reaches this machine shows, and whoever a pipe lets
/// as far as the door reads it too. The window's page reads the name from
/// this line before it has paired (`machineAtDoor`, in
/// `client/web/src/boot/browser.ts`), and another machine's engine
/// finds this one near by it (`network.nearby`): its shape is theirs too
/// (`banda_network::door_line`).
fn door_says(
    machine: &Machine,
    paired: &Paired,
) -> impl Fn() -> std::future::Ready<String> + Clone + use<> {
    let (named, host_key) = (machine.named(), paired.host_key_text());
    move || std::future::ready(banda_network::door_line(&named.borrow().name, &host_key))
}

/// The unit this engine's holder of terminals runs as: one of its own
/// where the engine is a unit, so the engine's stopping does not stop it.
#[cfg(unix)]
fn hold_unit(places: &Places) -> Option<String> {
    own_unit().map(|_| service::hold_unit_of(places))
}

/// The unit this engine runs as, when it is the session's service.
fn own_unit() -> Option<String> {
    if cfg!(target_os = "linux") {
        service::own_unit(&service::User)
    } else {
        None
    }
}

/// How this engine moves onto a new copy: in its own place, unless it is
/// the window's child, or on Windows, where the app brings the engine.
fn moves(with_parent: bool) -> Moves {
    if cfg!(windows) {
        Moves::Never("On Windows the engine restarts with Banda's app".to_owned())
    } else if with_parent {
        Moves::Never("This engine is the window's child: it restarts with Banda".to_owned())
    } else {
        Moves::Itself
    }
}

/// Raises the soft limit on open files to the most [`open_files_most`]
/// allows, as a window's child had it from Electron: a user manager's
/// units start at 1024, and launchd's jobs at 256, too few for the builds
/// and watchers of the Agents' shells.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn open_files() {
    use rustix::process::{Resource, getrlimit, setrlimit};
    let mut limit = getrlimit(Resource::Nofile);
    let most = open_files_most(limit.maximum);
    if limit.current < most {
        limit.current = most;
        if let Err(error) = setrlimit(Resource::Nofile, limit) {
            tracing::warn!(%error, "the engine keeps its limit on open files");
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) fn open_files() {}

/// The most open files the engine takes, by the hard limit `maximum`
/// (none: no limit): all of it on Linux; on macOS, where a launchd job has
/// no hard limit and the system refuses more than its own, at most
/// `OPEN_MAX`, which every Mac allows.
#[cfg_attr(
    not(any(target_os = "linux", target_os = "macos")),
    expect(dead_code, reason = "Windows has no such limit")
)]
fn open_files_most(maximum: Option<u64>) -> Option<u64> {
    const OPEN_MAX: u64 = 10_240;
    if cfg!(target_os = "macos") {
        Some(maximum.map_or(OPEN_MAX, |maximum| maximum.min(OPEN_MAX)))
    } else {
        maximum
    }
}

/// Returns once TERM comes; never where it is not heard.
#[cfg(unix)]
async fn terminated(term: &mut Term) {
    match term {
        Some(term) => {
            term.recv().await;
        }
        None => std::future::pending().await,
    }
}

#[cfg(not(unix))]
async fn terminated(_: &mut Term) {
    std::future::pending().await
}

/// How long a stop lets the Turns that run end before it cuts them: the
/// session's service and launchd's job kill the engine 15 s after TERM
/// (ADR 0086, decision 6), and what comes after, the terminals handed to
/// their holders above all, needs the rest.
const STOP_DRAINS: std::time::Duration = std::time::Duration::from_secs(8);

/// Once no Turn runs, or [`STOP_DRAINS`] is over: no new one starts
/// meanwhile, nor after, as the engine stops.
async fn drained(working: &Working) {
    std::mem::forget(working.drain());
    let mut count = working.count();
    if tokio::time::timeout(STOP_DRAINS, count.wait_for(|count| *count == 0))
        .await
        .is_err()
    {
        tracing::info!(
            turns = *count.borrow(),
            "the engine stops with Turns that run: they are cut"
        );
    }
}

async fn stopped(with_parent: bool, mut term: Term) {
    let parent = async move {
        if !with_parent {
            return std::future::pending().await;
        }
        let (gone, parent_gone) = tokio::sync::oneshot::channel::<()>();
        parent::on_gone(move || {
            let _ = gone.send(());
        });
        let _ = parent_gone.await;
    };
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        () = terminated(&mut term) => {}
        () = parent => {}
    }
    tracing::info!("the engine stops");
}

/// The adapters Banda carries and the Node to run them on, as this host
/// has them beside the engine's `program`, in its checkout or on its PATH
/// (ADR 0059; ADR 0062, step S1): an engine started in a shell, with no
/// window, runs Banda's own Harness entries through them too.
fn carried(program: &Path) -> (Option<Carried>, Option<Node>) {
    // Where it is, through any link it was started by, as macOS names
    // it: the app's resources or the engine's own copy.
    let program = dunce::canonicalize(program).unwrap_or_else(|_| program.to_owned());
    let here = Here {
        program: &program,
        app: FOLDER,
        checkout: from_checkout(),
    };
    let carried = Carried::find(&here);
    // What runs an App's worker, with the adapters here or not.
    let node = match &carried {
        Some(carried) => Some(carried.node.clone()),
        None => banda_harnesses::carried::node(&here),
    };
    match &carried {
        Some(Carried { adapters, node }) => tracing::info!(
            adapters = %adapters.display(),
            node = %node.program.display(),
            "Banda's own Harnesses start through the adapters it carries"
        ),
        None => tracing::warn!(
            "this host has no Node or no adapters Banda carries: its own Harnesses start through npx"
        ),
    }
    (carried, node)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job's [`Serving`].
    fn job() -> Serving {
        Serving {
            job: true,
            ..Serving::default()
        }
    }

    #[tokio::test]
    async fn a_launchd_job_whose_state_another_engine_holds_stops_cleanly() {
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        std::fs::create_dir_all(&places.state).unwrap();
        let held = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(places.lock())
            .unwrap();
        held.try_lock().unwrap();
        // launchd leaves a job that exited 0 stopped.
        assert!(serve(Places::under(base.path()), job()).await.is_ok());
        let said = serve(Places::under(base.path()), Serving::default()).await;
        let words = said.expect_err("not the job: it says so").words();
        assert!(words.contains("already runs"), "{words}");
        assert!(places.running().is_err(), "neither announced itself");
    }

    #[tokio::test]
    async fn a_launchd_job_started_again_after_a_crash_a_third_time_in_a_minute_stops() {
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        std::fs::create_dir_all(&places.state).unwrap();
        // A run that never said it stopped, after two starts after a crash.
        Run::began(&places, 4100);
        let now = banda_kernel::now_ms();
        run::crash_starts(&places, now - 20_000);
        run::crash_starts(&places, now - 10_000);
        assert!(serve(Places::under(base.path()), job()).await.is_ok());
        assert!(places.running().is_err(), "it opened nothing");
        assert_eq!(run::before(&places).0, Before::Crashed, "as it was");
        let starts = std::fs::read_to_string(run::crash_starts_file(&places)).unwrap();
        assert_eq!(
            starts.matches(',').count(),
            2,
            "this start counted: {starts}"
        );
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn what_a_crashed_run_left_is_stopped_on_macos_before_its_job_stops_trying() {
        use banda_kernel::{Environment, Holes, Input, Program};
        use rustix::process::{Pid, Signal, WaitOptions, kill_process, waitpid};
        let base = tempfile::tempdir().unwrap();
        let places = Places::under(base.path());
        // A Harness's program the run before noted, and never let go of.
        let (environment, noting) = crate::children::noted(banda_environments::Local, &places);
        let sleep = Program::harness("sleep", vec!["300".to_owned()], Holes::default());
        let started = environment.spawn(&sleep, Input::Null).unwrap();
        let pid = Pid::from_raw(i32::try_from(started.id().unwrap()).unwrap()).unwrap();
        std::mem::forget(started);
        drop(noting);
        // That run crashed, after two starts after a crash.
        Run::began(&places, 4100);
        let now = banda_kernel::now_ms();
        run::crash_starts(&places, now - 20_000);
        run::crash_starts(&places, now - 10_000);
        assert!(serve(Places::under(base.path()), job()).await.is_ok());
        let ended = matches!(waitpid(Some(pid), WaitOptions::NOHANG), Ok(Some(_)));
        // On Linux the engine's unit stops it, not the engine.
        assert_eq!(ended, cfg!(target_os = "macos"));
        if !ended {
            kill_process(pid, Signal::KILL).unwrap();
            waitpid(Some(pid), WaitOptions::empty()).unwrap();
        }
    }
}
