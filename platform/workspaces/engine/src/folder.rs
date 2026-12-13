//! The folder a Pane of a folder shows when its caller named none.

use banda_kernel::Refusal;
use banda_tiling::model::{self, Arrangement, PaneId};
use serde_json::Value;

/// Each kind that shows a folder, with the arg it names one by
/// (`AgentPane.folder`), as its App says.
pub(crate) type Folders = Vec<(&'static str, &'static str)>;

/// A folder left out of a Pane's `args`, by the arg its kind names one
/// by, is its Project's own, `""`, as the window opens Files: a call from
/// the CLI or another client cannot leave the Pane with none to show
/// (#3203). One that is no path is refused. A kind of no folder, and
/// args that are no object, stay as they are.
pub(crate) fn with_folder(folders: &Folders, kind: &str, args: &mut Value) -> Result<(), Refusal> {
    let folder = folders.iter().find(|(of, _)| *of == kind);
    let (Some((_, folder)), Some(args)) = (folder, args.as_object_mut()) else {
        return Ok(());
    };
    match args.get(*folder) {
        None | Some(Value::Null) => _ = args.insert((*folder).into(), "".into()),
        Some(Value::String(_)) => {}
        Some(_) => {
            return Err(Refusal::invalid(format!(
                "`{folder}` names a folder: a path, or \"\" for the Project's own."
            )));
        }
    }
    Ok(())
}

/// As `with_folder`, for the args `pane` of `list` is given: a Pane not
/// there is the change's own to refuse.
pub(crate) fn of_pane(
    folders: &Folders,
    list: &Arrangement,
    pane: PaneId,
    args: &mut Value,
) -> Result<(), Refusal> {
    let shown = model::panes(list).find(|shown| shown.id == pane);
    shown.map_or(Ok(()), |shown| {
        with_folder(folders, &shown.shows.kind, args)
    })
}
