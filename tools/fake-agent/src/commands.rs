//! The commands a session says it takes: `/review`, `/compact` and a
//! skill, as every one does; one for each file in `.fake/commands` of the
//! folder it opens in, as a Project's; and one for each there in
//! `FAKE_AGENT_HOME`, as its Person's own.

use agent_client_protocol::schema::v1::{
    AvailableCommand, AvailableCommandInput, AvailableCommandsUpdate, SessionUpdate,
    UnstructuredCommandInput,
};
use std::path::Path;

/// Those of a session in `folder`; with `/init` once it has `learned` that.
pub fn said(learned: bool, folder: &Path) -> SessionUpdate {
    let mut all = vec![
        AvailableCommand::new("review", "Review the changes so far").input(
            AvailableCommandInput::Unstructured(UnstructuredCommandInput::new("what to look at")),
        ),
        AvailableCommand::new("compact", "Make room in the context"),
        // A skill, named as Codex names one.
        AvailableCommand::new("$explain", "Explain the code it is pointed at"),
    ];
    if learned {
        all.push(AvailableCommand::new(
            "init",
            "Write notes about this folder",
        ));
    }
    let home = std::env::var_os("FAKE_AGENT_HOME");
    for of in [Some(folder), home.as_deref().map(Path::new)] {
        let files = of.map(|of| std::fs::read_dir(of.join(".fake/commands")));
        for file in files.into_iter().flatten().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            all.push(AvailableCommand::new(name, "From a file"));
        }
    }
    SessionUpdate::AvailableCommandsUpdate(AvailableCommandsUpdate::new(all))
}
