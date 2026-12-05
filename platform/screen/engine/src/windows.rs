//! The windows on the screen, as the compositor names them (ADR 0155,
//! decision 3): their class, title and place, for `screen.windows` to
//! list and `screen.shot {window}` to take one of. The engine asks the
//! compositor on its own socket, as `hyprctl` and `swaymsg` do, and starts
//! no program for it: Hyprland's `j/clients` and `j/monitors`, and sway's
//! `GET_TREE` (i3's IPC). Another desktop names no windows to Banda yet,
//! and says so.

use banda_kernel::Refusal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;
use ts_rs::TS;

/// One window on the screen, as the compositor names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export, export_to = "screen/")]
pub struct Window {
    /// The compositor's own id of it, which no other window has: for one
    /// whose class and title another has too.
    pub id: String,
    /// The program's class, or its app id on Wayland, as `firefox`.
    pub class: String,
    /// Its title, as its bar or tab shows it.
    pub title: String,
    /// The workspace it is on, by its name.
    pub workspace: String,
    /// Whether it is on a workspace shown on the screen now: only one that
    /// is can be taken.
    pub shown: bool,
    /// Whether it has the focus.
    pub focused: bool,
}

/// A window and where it is, in the layout's pixels, as `grim -g` takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub window: Window,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

impl Placed {
    /// Its place as `grim -g` reads it, `x,y wxh`: where it is shown now,
    /// and has a size.
    pub fn region(&self) -> Result<String, Refusal> {
        let window = &self.window;
        if !window.shown {
            return Err(Refusal::conflict(format!(
                "The window {:?} ({}) is on workspace {}, which is not on the screen now: Banda \
                 takes only what is shown. Ask your Person to show it.",
                window.title, window.class, window.workspace
            )));
        }
        if self.width <= 0 || self.height <= 0 {
            return Err(Refusal::conflict(format!(
                "The window {:?} has no size on the screen to take.",
                window.title
            )));
        }
        Ok(format!(
            "{},{} {}x{}",
            self.x, self.y, self.width, self.height
        ))
    }
}

/// How long the compositor has to answer.
const WITHIN: Duration = Duration::from_secs(5);

/// A compositor that names its windows, by its socket.
pub enum Compositor {
    Hyprland(banda_theme::hyprland::Hyprland),
    Sway(PathBuf),
}

/// The windows `compositor` has, in its order.
pub async fn list(compositor: Option<Compositor>) -> Result<Vec<Placed>, Refusal> {
    let Some(compositor) = compositor else {
        return Err(Refusal::conflict(
            "This desktop names no windows to Banda: it asks Hyprland and sway only yet. Take the \
             whole screen, or one output.",
        ));
    };
    let asked = async {
        match compositor {
            Compositor::Hyprland(hyprland) => {
                let (clients, monitors) = tokio::try_join!(
                    hyprland_says(&hyprland, "j/clients"),
                    hyprland_says(&hyprland, "j/monitors")
                )?;
                hyprland_windows(&clients, &monitors)
            }
            Compositor::Sway(socket) => sway_windows(&sway_tree(&socket).await?),
        }
    };
    match tokio::time::timeout(WITHIN, asked).await {
        Ok(listed) => listed,
        Err(_) => Err(Refusal::conflict(
            "The desktop did not say its windows in 5 s. Try again.",
        )),
    }
}

/// The one window `name` names among `windows`: by its id, its whole title
/// or its class, or else a part of its title, in any case. Where it names
/// none, or several, it says which there are.
pub fn find(windows: Vec<Placed>, name: &str) -> Result<Placed, Refusal> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Refusal::invalid(
            "Name the window by its id, class or title, as screen_windows lists it.",
        ));
    }
    let lower = name.to_lowercase();
    let ways: [&dyn Fn(&Window) -> bool; 4] = [
        &|window| window.id == name,
        &|window| window.title == name,
        &|window| window.class.to_lowercase() == lower,
        &|window| window.title.to_lowercase().contains(&lower),
    ];
    for named in ways {
        let mut found: Vec<Placed> = (windows.iter())
            .filter(|placed| named(&placed.window))
            .cloned()
            .collect();
        // Of several, the ones shown are the ones meant.
        if found.len() > 1 && found.iter().any(|placed| placed.window.shown) {
            found.retain(|placed| placed.window.shown);
        }
        match found.len() {
            0 => continue,
            1 => return Ok(found.remove(0)),
            _ => {
                return Err(Refusal::invalid(format!(
                    "{name:?} names {} windows: {}. Name one by its id.",
                    found.len(),
                    named_as(&found)
                )));
            }
        }
    }
    Err(Refusal::invalid(format!(
        "No window is {name:?}. Name one as screen_windows lists it, by its id, class or \
         title: {}.",
        named_as(&windows)
    )))
}

/// The windows, as a list in words, to choose one from.
fn named_as(windows: &[Placed]) -> String {
    if windows.is_empty() {
        return "there is none".to_owned();
    }
    let named: Vec<String> = (windows.iter())
        .map(|placed| {
            let window = &placed.window;
            format!("{} {:?} ({})", window.id, window.title, window.class)
        })
        .collect();
    named.join(", ")
}

/// What `hyprland` answers `ask`, as `hyprctl` asks it. Off Linux there
/// is no Hyprland, and so nothing after it is reached.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables, unreachable_code))]
async fn hyprland_says(
    hyprland: &banda_theme::hyprland::Hyprland,
    ask: &str,
) -> Result<Value, Refusal> {
    let (hyprland, ask) = (hyprland.clone(), ask.to_owned());
    let answer = tokio::task::spawn_blocking(move || hyprland.ask(&ask))
        .await
        .map_err(|_| Refusal::internal())?
        .map_err(unasked)?;
    serde_json::from_str(&answer).map_err(|error| {
        Refusal::conflict(format!(
            "Hyprland's answer of its windows is not read: {error}"
        ))
    })
}

/// The tree of sway's containers, by i3's IPC on its `socket`: a message
/// is `i3-ipc`, its length and its type, each a native u32, and its
/// payload.
#[cfg(unix)]
async fn sway_tree(socket: &std::path::Path) -> Result<Value, Refusal> {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    const MAGIC: &[u8] = b"i3-ipc";
    const GET_TREE: u32 = 4;
    let mut stream = (tokio::net::UnixStream::connect(socket).await).map_err(unasked)?;
    let mut ask = MAGIC.to_vec();
    ask.extend(0u32.to_ne_bytes());
    ask.extend(GET_TREE.to_ne_bytes());
    stream.write_all(&ask).await.map_err(unasked)?;
    let mut head = [0u8; 14];
    stream.read_exact(&mut head).await.map_err(unasked)?;
    if &head[..6] != MAGIC {
        return Err(Refusal::conflict("sway's socket answered no IPC message."));
    }
    let length = u32::from_ne_bytes([head[6], head[7], head[8], head[9]]);
    let mut payload = vec![0u8; length as usize];
    stream.read_exact(&mut payload).await.map_err(unasked)?;
    serde_json::from_slice(&payload).map_err(|error| {
        Refusal::conflict(format!("sway's answer of its windows is not read: {error}"))
    })
}

#[cfg(not(unix))]
async fn sway_tree(_: &std::path::Path) -> Result<Value, Refusal> {
    Err(unasked(std::io::ErrorKind::Unsupported.into()))
}

fn unasked(error: std::io::Error) -> Refusal {
    Refusal::conflict(format!(
        "Banda could not ask the desktop for its windows: {error}"
    ))
}

/// Hyprland's windows, from its `clients` and `monitors`: one is shown
/// where its workspace is a monitor's active one, or its special one open.
fn hyprland_windows(clients: &Value, monitors: &Value) -> Result<Vec<Placed>, Refusal> {
    let unread = || Refusal::conflict("Hyprland's answer of its windows is not read.");
    let shown: Vec<i64> = (monitors.as_array().ok_or_else(unread)?.iter())
        .flat_map(|monitor| {
            ["activeWorkspace", "specialWorkspace"]
                .map(|workspace| monitor[workspace]["id"].as_i64())
        })
        .flatten()
        .filter(|id| *id != 0)
        .collect();
    let clients = clients.as_array().ok_or_else(unread)?;
    Ok((clients.iter())
        .filter(|client| client["mapped"].as_bool() != Some(false))
        .map(|client| {
            let text = |key: &str| client[key].as_str().unwrap_or_default().to_owned();
            let pair = |key: &str, at: usize| client[key][at].as_i64().unwrap_or_default();
            let workspace = client["workspace"]["id"].as_i64();
            Placed {
                window: Window {
                    id: text("address"),
                    class: text("class"),
                    title: text("title"),
                    workspace: client["workspace"]["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    shown: client["hidden"].as_bool() != Some(true)
                        && workspace.is_some_and(|id| shown.contains(&id)),
                    focused: client["focusHistoryID"].as_i64() == Some(0),
                },
                x: pair("at", 0),
                y: pair("at", 1),
                width: pair("size", 0),
                height: pair("size", 1),
            }
        })
        .collect())
}

/// sway's windows, from its tree: the views under its workspaces, tiled
/// and floating; sway says itself which are visible.
fn sway_windows(tree: &Value) -> Result<Vec<Placed>, Refusal> {
    fn walk(node: &Value, workspace: &str, found: &mut Vec<Placed>) {
        let workspace = match node["type"].as_str() {
            Some("workspace") => node["name"].as_str().unwrap_or(workspace),
            _ => workspace,
        };
        let view = node["pid"].is_i64() || node["app_id"].is_string();
        if view && node["type"].as_str() != Some("workspace") {
            let class = (node["app_id"].as_str())
                .or_else(|| node["window_properties"]["class"].as_str())
                .unwrap_or_default();
            let rect = |key: &str| node["rect"][key].as_i64().unwrap_or_default();
            found.push(Placed {
                window: Window {
                    id: node["id"].as_i64().unwrap_or_default().to_string(),
                    class: class.to_owned(),
                    title: node["name"].as_str().unwrap_or_default().to_owned(),
                    workspace: workspace.to_owned(),
                    shown: node["visible"].as_bool() == Some(true),
                    focused: node["focused"].as_bool() == Some(true),
                },
                x: rect("x"),
                y: rect("y"),
                width: rect("width"),
                height: rect("height"),
            });
        }
        for nodes in ["nodes", "floating_nodes"] {
            for child in node[nodes].as_array().into_iter().flatten() {
                walk(child, workspace, found);
            }
        }
    }
    if !tree.is_object() {
        return Err(Refusal::conflict(
            "sway's answer of its windows is not read.",
        ));
    }
    let mut found = Vec::new();
    walk(tree, "", &mut found);
    // The scratchpad's workspace is sway's own, and never shown.
    found.retain(|placed| placed.window.workspace != "__i3_scratch");
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use banda_kernel::Code;
    use serde_json::json;

    fn hyprland_now() -> Vec<Placed> {
        let clients = json!([
            {"address": "0x1", "mapped": true, "hidden": false, "at": [17, 38],
             "size": [1766, 1075], "workspace": {"id": 1, "name": "1"},
             "class": "firefox", "title": "Banda — Mozilla Firefox", "focusHistoryID": 0},
            {"address": "0x2", "mapped": true, "hidden": false, "at": [463, 276],
             "size": [875, 600], "workspace": {"id": 1, "name": "1"},
             "class": "org.omarchy.terminal", "title": "Omarchy", "focusHistoryID": 1},
            {"address": "0x3", "mapped": true, "hidden": false, "at": [17, 38],
             "size": [1766, 1075], "workspace": {"id": 4, "name": "4"},
             "class": "org.omarchy.terminal", "title": "btop", "focusHistoryID": 2},
            {"address": "0x4", "mapped": false, "workspace": {"id": 1, "name": "1"},
             "class": "unmapped", "title": "", "at": [0, 0], "size": [0, 0]}
        ]);
        let monitors = json!([
            {"id": 0, "name": "eDP-1", "activeWorkspace": {"id": 1, "name": "1"},
             "specialWorkspace": {"id": 0, "name": ""}}
        ]);
        hyprland_windows(&clients, &monitors).unwrap()
    }

    #[test]
    fn hyprland_names_its_windows_and_which_are_shown() {
        let windows = hyprland_now();
        assert_eq!(windows.len(), 3, "an unmapped one is no window");
        let firefox = &windows[0];
        assert_eq!(firefox.window.class, "firefox");
        assert!(firefox.window.shown && firefox.window.focused);
        assert_eq!(firefox.region().unwrap(), "17,38 1766x1075");
        assert!(
            windows[2]
                .region()
                .unwrap_err()
                .message
                .contains("workspace 4")
        );
        assert!(windows[1].window.shown && !windows[1].window.focused);
        assert!(!windows[2].window.shown, "on workspace 4, not shown");
    }

    #[test]
    fn sway_names_its_windows_tiled_and_floating() {
        let tree = json!({"type": "root", "nodes": [
            {"type": "output", "name": "__i3", "nodes": [
                {"type": "workspace", "name": "__i3_scratch", "nodes": [],
                 "floating_nodes": [{"type": "floating_con", "id": 9, "pid": 9,
                    "app_id": "scratch", "name": "hidden", "visible": false,
                    "rect": {"x": 0, "y": 0, "width": 1, "height": 1}}]}]},
            {"type": "output", "name": "DP-1", "nodes": [
                {"type": "workspace", "name": "2", "nodes": [
                    {"type": "con", "id": 5, "pid": 5, "app_id": "foot", "name": "~",
                     "visible": true, "focused": true,
                     "rect": {"x": 0, "y": 0, "width": 960, "height": 1080}},
                    {"type": "con", "id": 6, "pid": 6, "app_id": null,
                     "window_properties": {"class": "Gimp"}, "name": "GIMP",
                     "visible": true, "rect": {"x": 960, "y": 0, "width": 960,
                     "height": 1080}}],
                 "floating_nodes": [
                    {"type": "floating_con", "id": 7, "pid": 7, "app_id": "pavucontrol",
                     "name": "Volume", "visible": true,
                     "rect": {"x": 100, "y": 100, "width": 400, "height": 300}}]}]}]});
        let windows = sway_windows(&tree).unwrap();
        let named: Vec<(&str, &str, bool)> = (windows.iter())
            .map(|placed| {
                let window = &placed.window;
                (
                    window.class.as_str(),
                    window.workspace.as_str(),
                    window.shown,
                )
            })
            .collect();
        assert_eq!(
            named,
            [
                ("foot", "2", true),
                ("Gimp", "2", true),
                ("pavucontrol", "2", true)
            ]
        );
        assert!(windows[0].window.focused);
        assert_eq!(windows[1].region().unwrap(), "960,0 960x1080");
    }

    #[test]
    fn a_window_is_named_by_its_id_title_class_or_a_part_of_its_title() {
        let id = find(hyprland_now(), "0x3").unwrap();
        assert_eq!(id.window.title, "btop");
        let class = find(hyprland_now(), "Firefox").unwrap();
        assert_eq!(class.window.id, "0x1");
        let part = find(hyprland_now(), "mozilla").unwrap();
        assert_eq!(part.window.id, "0x1");
        // Of two terminals, the one shown.
        let shown = find(hyprland_now(), "org.omarchy.terminal").unwrap();
        assert_eq!(shown.window.title, "Omarchy");
        assert_eq!(find(hyprland_now(), " ").unwrap_err().code, Code::Invalid);
        let none = find(hyprland_now(), "gimp").unwrap_err();
        assert_eq!(none.code, Code::Invalid);
        assert!(none.message.contains("0x2 \"Omarchy\""), "{}", none.message);
    }

    #[test]
    fn several_windows_of_one_name_are_said_with_their_ids() {
        let mut windows = hyprland_now();
        windows[2].window.shown = true;
        let several = find(windows, "org.omarchy.terminal").unwrap_err();
        assert!(
            several.message.contains("names 2 windows"),
            "{}",
            several.message
        );
        assert!(several.message.contains("0x3"));
    }

    #[tokio::test]
    async fn a_desktop_that_names_no_windows_says_so() {
        let refused = list(None).await.unwrap_err();
        assert!(refused.message.contains("Hyprland and sway"));
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn the_compositors_are_asked_on_their_sockets() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let runtime = tempfile::tempdir().unwrap();
        let folder = runtime.path().join("hypr/sig");
        std::fs::create_dir_all(&folder).unwrap();
        let hyprland = tokio::net::UnixListener::bind(folder.join(".socket.sock")).unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = hyprland.accept().await {
                let mut ask = [0u8; 10];
                let read = stream.read(&mut ask).await.unwrap();
                let answer = match &ask[..read] {
                    b"j/clients" => json!([{"address": "0x1", "class": "foot", "title": "~",
                        "at": [0, 0], "size": [10, 10], "workspace": {"id": 1, "name": "1"}}]),
                    _ => json!([{"activeWorkspace": {"id": 1}}]),
                };
                stream
                    .write_all(answer.to_string().as_bytes())
                    .await
                    .unwrap();
            }
        });
        let hyprland = banda_theme::hyprland::Hyprland::at(&folder).unwrap();
        let windows = list(Some(Compositor::Hyprland(hyprland))).await.unwrap();
        assert_eq!(windows[0].window.class, "foot");
        assert!(windows[0].window.shown);

        let sway = runtime.path().join("sway.sock");
        let listener = tokio::net::UnixListener::bind(&sway).unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut head = [0u8; 14];
            stream.read_exact(&mut head).await.unwrap();
            assert_eq!(&head[..6], b"i3-ipc");
            assert_eq!(u32::from_ne_bytes(head[10..14].try_into().unwrap()), 4);
            let tree = json!({"type": "root", "nodes": [{"type": "workspace", "name": "1",
                "nodes": [{"type": "con", "id": 3, "pid": 3, "app_id": "foot", "name": "~",
                "visible": true, "rect": {"x": 0, "y": 0, "width": 5, "height": 5}}]}]})
            .to_string();
            let mut answer = b"i3-ipc".to_vec();
            answer.extend((tree.len() as u32).to_ne_bytes());
            answer.extend(4u32.to_ne_bytes());
            answer.extend(tree.as_bytes());
            stream.write_all(&answer).await.unwrap();
        });
        let windows = list(Some(Compositor::Sway(sway))).await.unwrap();
        assert_eq!(windows[0].window.id, "3");
    }
}
