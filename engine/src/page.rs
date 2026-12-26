//! The window's page, as the engine serves it at its door (ADR 0124; SE5):
//! the same page Banda's app shows, for a browser that reaches this
//! machine by any pipe to the door. The page alone is nobody: it is a
//! program anyone at the door may read, as they may read this machine's
//! name. What it does, it does as a device this machine paired, by that
//! device's key, on the door's WebSocket.
//!
//! The files are the page's build: `web/dist/` beside the engine's
//! program, where a packed app has it for its own window, or
//! `client/web/dist` in a checkout.
//! `BANDA_PAGE_FILES` names another folder. An engine with no page
//! answers `GET /` with its one line, as before.
//!
//! The page is one build for Banda, Banda Dev and a build from a checkout,
//! and each engine serves it as its own (ADR 0141, decision 5): a file is
//! looked for first in `channels/<this Banda's folder>/` of the page's
//! folder, where the build keeps what differs, the first file with the
//! app's name and its colour, the manifest and the icons, so two Bandas on
//! one home screen differ. Banda's own are the page's, with no such folder.
//!
//! Each answer says what the page may load: itself, and nothing from
//! elsewhere. A file is read from the folder only, by a path of plain
//! names. `index.html` is asked for again each time; what the build names
//! by its content is kept by the browser for good.
//!
//! A page open since before the engine moved onto a newer copy asks for
//! files of its own build, as a view opened for the first time does. What
//! a build names by its content is the same file whichever copy holds it,
//! so one this page has not is answered from another copy in place
//! (#1721).

use axum::Router;
use axum::body::Body;
use axum::http::header::{self, HeaderName, HeaderValue};
use axum::http::{HeaderMap, Request, Response, StatusCode};
use axum::response::IntoResponse;
use std::path::{Component, Path, PathBuf};

/// The variable that names the page's folder, over where Banda finds it.
const FILES_VARIABLE: &str = "BANDA_PAGE_FILES";

/// The folder beside the engine's program, as a packed app lays it out.
const FOLDER: &str = "web/dist";

/// The page's first file.
const INDEX: &str = "index.html";

/// The folder, in the page's, of what each Banda serves as its own, each
/// in a folder named as that Banda's (`places::FOLDER`).
const OWN: &str = "channels";

/// What the page may load and reach (the Content Security Policy): its
/// own files, its own door, and WebAssembly shipped with it, which
/// Ghostty draws terminals with. Styles may be inline, as the page's
/// components set lengths; scripts may not. A file's bytes and a page of
/// a Pane come from this door too, and a picture read whole from it is
/// shown from its `blob:` URL, as a message's is (P4-2). Nothing frames
/// it. [`policy`] adds the
/// doors of the other machines to what it may connect to, and show
/// pictures, media and frames from.
const POLICY: &str = "default-src 'self'; \
    script-src 'self' 'wasm-unsafe-eval'; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; \
    media-src 'self'; \
    frame-src 'self'; \
    font-src 'self' data:; \
    connect-src 'self'; \
    worker-src 'self'; \
    manifest-src 'self'; \
    object-src 'none'; \
    base-uri 'none'; \
    form-action 'none'; \
    frame-ancestors 'none'";

/// The words of [`POLICY`] that say where the page may connect.
const CONNECTS: &str = "connect-src 'self'";

/// The words of [`POLICY`] that say where the page shows a file's bytes
/// and a Pane's page from. The doors of [`policy`] are read as the page
/// is served: a machine handed later is shown once the page loads again,
/// as `boot/browser.ts` has it do.
const SHOWS: [&str; 3] = ["img-src 'self'", "media-src 'self'", "frame-src 'self'"];

/// [`POLICY`] for a page that may also connect to `doors`, each the host
/// of another machine's door, with its port where it has one (ADR 0124,
/// decision 6): its WebSocket and its files, by TLS alone, and the bytes
/// and pages of its Panes (`/b/`, `/p/`). Each is a door
/// a machine of this machine's network says is its own in the network's
/// log (ADR 0164, decision 8), or one a window of the Person's handed to
/// a device here, never a pattern.
fn policy(doors: &[String]) -> String {
    let more: String = (doors.iter())
        .map(|door| format!(" wss://{door} https://{door}"))
        .collect();
    let shown: String = (doors.iter())
        .map(|door| format!(" https://{door}"))
        .collect();
    let policy = POLICY.replacen(CONNECTS, &format!("{CONNECTS}{more}"), 1);
    SHOWS.iter().fold(policy, |policy, shows| {
        policy.replacen(shows, &format!("{shows}{shown}"), 1)
    })
}

/// The doors of other machines the page may connect to now.
type Doors = std::sync::Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// The page's files on this machine.
#[derive(Clone)]
pub struct Page {
    root: PathBuf,
    /// Where this Banda's own files are, looked in first.
    own: PathBuf,
    /// Where the engine's copies are, if it was told.
    copies: Option<PathBuf>,
    doors: Doors,
}

impl Page {
    /// The page this engine carries, `program` being its own, built from
    /// a `checkout` or not; none where no folder with an `index.html` is
    /// found.
    pub fn find(program: &Path, checkout: bool) -> Option<Page> {
        let named = std::env::var_os(FILES_VARIABLE)
            .filter(|named| !named.is_empty())
            .map(PathBuf::from);
        // Where it is, through any link it was started by.
        let program = dunce::canonicalize(program).unwrap_or_else(|_| program.to_owned());
        Self::find_in(named, &program, checkout.then(in_checkout))
            .map(|page| page.of(crate::places::FOLDER))
    }

    /// The page as the Banda that keeps its things in `folder` serves it.
    fn of(self, folder: &str) -> Page {
        Page {
            own: self.root.join(OWN).join(folder),
            ..self
        }
    }

    fn find_in(named: Option<PathBuf>, program: &Path, checkout: Option<PathBuf>) -> Option<Page> {
        let beside = program.parent().map(|folder| folder.join(FOLDER));
        let root = match named {
            Some(named) => Some(named),
            None => [beside, checkout]
                .into_iter()
                .flatten()
                .find(|folder| folder.join(INDEX).is_file()),
        }?;
        // Whole, so a file is known to be under it.
        let root = dunce::canonicalize(&root).ok()?;
        root.join(INDEX).is_file().then(|| Page {
            own: root.clone(),
            root,
            copies: None,
            doors: std::sync::Arc::new(Vec::new),
        })
    }

    /// Where the files are.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The page, allowed to connect to what `doors` says when it is
    /// asked for: the other machines' doors ([`policy`]).
    pub fn connecting(self, doors: impl Fn() -> Vec<String> + Send + Sync + 'static) -> Page {
        Page {
            doors: std::sync::Arc::new(doors),
            ..self
        }
    }

    /// The page, with the engine's copies in `folder` for a page of an
    /// older build.
    pub fn beside_copies(self, folder: PathBuf) -> Page {
        Page {
            copies: Some(folder),
            ..self
        }
    }

    /// The door's answers for the page: `GET /` gives the page to who asks
    /// for one, and `line` to who asks for anything else, as `curl` does;
    /// every other path is a file of the page, or nothing.
    pub fn router<L, F>(self, line: L) -> Router
    where
        L: Fn() -> F + Clone + Send + Sync + 'static,
        F: Future<Output = String> + Send,
    {
        let index = self.clone();
        Router::new()
            .route(
                "/",
                axum::routing::get(move |headers: HeaderMap| {
                    let (index, line) = (index.clone(), line.clone());
                    async move {
                        let mut answer = match wants_a_page(&headers) {
                            true => index.file(INDEX).await,
                            false => line().await.into_response(),
                        };
                        // One address, two answers: a cache keeps them
                        // apart by what was asked for.
                        answer
                            .headers_mut()
                            .insert(header::VARY, HeaderValue::from_static("accept"));
                        answer
                    }
                }),
            )
            .fallback(axum::routing::get(move |request: Request<Body>| {
                let page = self.clone();
                async move { page.file(request.uri().path()).await }
            }))
    }

    /// The file at `path` of the page, with what a browser is to know of
    /// it; 404 for none, and for a path that is not plain names.
    async fn file(&self, path: &str) -> Response<Body> {
        let Some(file) = self.at(path) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let Ok(bytes) = tokio::fs::read(&file).await else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let kind = mime_guess::from_path(&file).first_or_octet_stream();
        let mut response = bytes.into_response();
        let headers = response.headers_mut();
        let mut set = |name: HeaderName, value: &str| {
            if let Ok(value) = HeaderValue::from_str(value) {
                headers.insert(name, value);
            }
        };
        set(header::CONTENT_TYPE, kind.as_ref());
        set(header::CONTENT_SECURITY_POLICY, &policy(&(self.doors)()));
        set(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
        set(header::REFERRER_POLICY, "no-referrer");
        set(
            HeaderName::from_static("cross-origin-opener-policy"),
            "same-origin",
        );
        set(header::CACHE_CONTROL, kept(path));
        response
    }

    /// The file under the page's folder that `path` names, by plain names
    /// alone: no `..`, no root, nothing that leaves the folder. This
    /// Banda's own file of that name comes first, another copy's last.
    fn at(&self, path: &str) -> Option<PathBuf> {
        let asked = Path::new(path.trim_start_matches('/'));
        let plain = asked
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if !plain || asked.as_os_str().is_empty() {
            return None;
        }
        [&self.own, &self.root]
            .into_iter()
            .find_map(|folder| file_in(&self.root, &folder.join(asked)))
            .or_else(|| self.in_a_copy(asked))
    }

    /// The file `asked` of another copy of the engine, where the build
    /// names it by its content. A copy still being made has a name with a
    /// dot first, whoever makes it (`banda_updates::take`, the window's
    /// `program.ts`).
    fn in_a_copy(&self, asked: &Path) -> Option<PathBuf> {
        let copies = self.copies.as_ref()?;
        if !by_content(asked) {
            return None;
        }
        (std::fs::read_dir(copies).ok()?.flatten())
            .filter(|copy| !copy.file_name().as_encoded_bytes().starts_with(b"."))
            .find_map(|copy| {
                let root = dunce::canonicalize(copy.path().join(FOLDER)).ok()?;
                file_in(&root, &root.join(asked))
            })
    }
}

/// The file at `path`, where it is one under `root`, itself whole, through
/// any link.
fn file_in(root: &Path, path: &Path) -> Option<PathBuf> {
    let file = dunce::canonicalize(path).ok()?;
    (file.starts_with(root) && file.is_file()).then_some(file)
}

/// Whether the build names the file at `path`, under the page's folder, by
/// its content.
fn by_content(path: &Path) -> bool {
    path.starts_with("assets")
}

/// How long a browser keeps the file at `path`: what the build names by
/// its content for good; the rest it asks for again, so an updated
/// engine's page is the one that opens.
fn kept(path: &str) -> &'static str {
    match by_content(Path::new(path.trim_start_matches('/'))) {
        true => "public, max-age=31536000, immutable",
        false => "no-cache",
    }
}

/// Whether who asks takes a page, as a browser says it does.
fn wants_a_page(headers: &HeaderMap) -> bool {
    headers
        .get(header::ACCEPT)
        .and_then(|accept| accept.to_str().ok())
        .is_some_and(|accept| accept.contains("text/html"))
}

/// What the page's package builds, in the checkout this crate was built
/// in.
fn in_checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../client/web/dist")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// An answer's headers, by their lower-case names.
    type Said = HashMap<String, String>;

    /// A page's build in a new folder: its index, a script under
    /// `assets/`, and a secret beside the folder.
    fn built() -> (tempfile::TempDir, Page) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("web/dist");
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::write(root.join(INDEX), "<!doctype html><title>Banda</title>").unwrap();
        std::fs::write(root.join("assets/index-abc123.js"), "export {}").unwrap();
        std::fs::write(dir.path().join("secret"), "s3cr3t").unwrap();
        let page = Page::find_in(Some(root), Path::new("/nowhere/banda"), None).unwrap();
        (dir, page)
    }

    /// What the door answers `GET path`, asked over a connection of its
    /// own as a browser or `curl` asks, with `accept` where it says what
    /// it takes: the status, the headers by their lower-case names, and
    /// the body.
    async fn get(page: &Page, path: &str, accept: Option<&str>) -> (StatusCode, Said, String) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let line = || std::future::ready("Banda on arc · HOSTKEY\n".to_owned());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let router = page.clone().router(line);
        let serving = tokio::spawn(async move { axum::serve(listener, router).await });
        let mut stream = tokio::net::TcpStream::connect(at).await.unwrap();
        let accept = accept.map_or(String::new(), |accept| format!("Accept: {accept}\r\n"));
        let asked =
            format!("GET {path} HTTP/1.1\r\nHost: door\r\n{accept}Connection: close\r\n\r\n");
        stream.write_all(asked.as_bytes()).await.unwrap();
        let mut answered = Vec::new();
        stream.read_to_end(&mut answered).await.unwrap();
        serving.abort();
        let answered = String::from_utf8_lossy(&answered).into_owned();
        let (head, body) = answered.split_once("\r\n\r\n").unwrap();
        let mut lines = head.lines();
        let status = lines.next().unwrap().split(' ').nth(1).unwrap();
        let said = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_ascii_lowercase(), value.to_owned()))
            .collect();
        (
            StatusCode::from_bytes(status.as_bytes()).unwrap(),
            said,
            body.to_owned(),
        )
    }

    #[tokio::test]
    async fn a_browser_gets_the_page_and_curl_the_machine_s_line() {
        let (_dir, page) = built();
        let (status, headers, body) = get(&page, "/", Some("text/html,*/*;q=0.8")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("<title>Banda</title>"));
        assert_eq!(headers["content-type"], "text/html");
        assert_eq!(headers["cache-control"], "no-cache");
        // What it may load: itself alone, and no script written into it.
        let policy = &headers["content-security-policy"];
        assert!(policy.contains("default-src 'self'"));
        assert!(policy.contains("script-src 'self' 'wasm-unsafe-eval';"));
        assert!(policy.contains("frame-ancestors 'none'"));
        // It connects to its own door alone, until it is handed another.
        assert!(policy.contains("connect-src 'self';"));
        let handed = page
            .clone()
            .connecting(|| vec!["devbox.example.ts.net".to_owned()]);
        let (_, headers, _) = get(&handed, "/", Some("text/html")).await;
        let policy = &headers["content-security-policy"];
        assert!(policy.contains(
            "connect-src 'self' wss://devbox.example.ts.net https://devbox.example.ts.net;"
        ));
        // A Pane of that machine shows its pictures, media and pages from
        // its door, as it does from this one's.
        for shows in ["img-src", "media-src", "frame-src"] {
            assert!(policy.contains(&format!("{shows} 'self' https://devbox.example.ts.net")));
        }
        assert!(policy.contains("script-src 'self' 'wasm-unsafe-eval';"));
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers["vary"], "accept");

        let (status, _, body) = get(&page, "/", Some("*/*")).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "Banda on arc · HOSTKEY\n");
        let (_, _, body) = get(&page, "/", None).await;
        assert_eq!(body, "Banda on arc · HOSTKEY\n");
    }

    #[tokio::test]
    async fn a_file_of_the_build_is_kept_for_good_and_nothing_outside_the_folder_is_read() {
        let (_dir, page) = built();
        let (status, headers, body) = get(&page, "/assets/index-abc123.js", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "export {}");
        assert!(headers["content-type"].contains("javascript"));
        assert!(headers["cache-control"].contains("immutable"));
        for outside in [
            "/../secret",
            "/assets/../../secret",
            "/%2e%2e/secret",
            "//etc/passwd",
            "/assets",
            "/none.js",
        ] {
            let (status, _, body) = get(&page, outside, None).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{outside}");
            assert!(!body.contains("s3cr3t"), "{outside}");
        }
    }

    #[tokio::test]
    async fn each_banda_serves_its_own_first_file_and_manifest_and_the_page_s_for_the_rest() {
        let (dir, page) = built();
        let root = dir.path().join("web/dist");
        let own = root.join("channels/banda-dev");
        std::fs::create_dir_all(&own).unwrap();
        std::fs::write(own.join(INDEX), "<!doctype html><title>Banda Dev</title>").unwrap();
        std::fs::write(root.join("manifest.webmanifest"), r#"{"name":"Banda"}"#).unwrap();
        std::fs::write(own.join("manifest.webmanifest"), r#"{"name":"Banda Dev"}"#).unwrap();

        let dev = page.clone().of("banda-dev");
        let (status, _, body) = get(&dev, "/", Some("text/html")).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("<title>Banda Dev</title>"), "{body}");
        let (_, said, body) = get(&dev, "/manifest.webmanifest", None).await;
        assert_eq!(body, r#"{"name":"Banda Dev"}"#);
        assert_eq!(said["cache-control"], "no-cache");
        // What does not differ is the page's own.
        let (status, _, body) = get(&dev, "/assets/index-abc123.js", None).await;
        assert_eq!((status, body.as_str()), (StatusCode::OK, "export {}"));

        // A Banda with no folder of its own serves the page's: Banda, and
        // any build older than the folders.
        for folder in ["banda", "banda-local"] {
            let other = page.clone().of(folder);
            let (_, _, body) = get(&other, "/", Some("text/html")).await;
            assert!(body.contains("<title>Banda</title>"), "{body}");
            let (_, _, body) = get(&other, "/manifest.webmanifest", None).await;
            assert_eq!(body, r#"{"name":"Banda"}"#);
        }
    }

    /// A page still open from before the engine moved onto its new copy
    /// opens a view for the first time (#1721).
    #[tokio::test]
    async fn what_an_older_build_names_by_its_content_comes_from_its_copy_and_nothing_else_does() {
        let (dir, page) = built();
        let copies = dir.path().join("engine");
        let copy = |folder: &str| {
            let root = copies.join(folder).join(FOLDER);
            std::fs::create_dir_all(root.join("assets")).unwrap();
            root
        };
        let before = copy("0.4030.0");
        std::fs::write(before.join("assets/Spend-old.js"), "export const old = 1").unwrap();
        // The page's own file goes first; what no name of its content
        // tells apart is its own alone.
        std::fs::write(before.join("assets/index-abc123.js"), "another").unwrap();
        std::fs::write(before.join("old.webmanifest"), "{}").unwrap();
        std::fs::write(copies.join("0.4030.0/secret"), "s3cr3t").unwrap();
        std::fs::write(copies.join("state.json"), "{}").unwrap();
        // One still being put in place.
        let half = copy(".0.4031.0.new");
        std::fs::write(half.join("assets/half.js"), "export").unwrap();

        let (status, ..) = get(&page, "/assets/Spend-old.js", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let page = page.beside_copies(copies);
        let (status, said, body) = get(&page, "/assets/Spend-old.js", None).await;
        assert_eq!(
            (status, body.as_str()),
            (StatusCode::OK, "export const old = 1")
        );
        assert!(said["cache-control"].contains("immutable"));
        assert!(said["content-type"].contains("javascript"));
        let (_, _, body) = get(&page, "/assets/index-abc123.js", None).await;
        assert_eq!(body, "export {}");
        for none in [
            "/old.webmanifest",
            "/assets/half.js",
            "/assets/none.js",
            "/assets/../../../secret",
            "/assets",
        ] {
            let (status, _, body) = get(&page, none, None).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{none}: {body}");
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_link_in_the_folder_that_leads_out_of_it_is_no_file_of_the_page() {
        let (dir, page) = built();
        let leak = page.root().join("assets/leak");
        std::os::unix::fs::symlink(dir.path().join("secret"), &leak).unwrap();
        let (status, _, body) = get(&page, "/assets/leak", None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert!(!body.contains("s3cr3t"));
        // One that stays inside is a file like any other.
        let inside = page.root().join("assets/again.js");
        std::os::unix::fs::symlink(page.root().join("assets/index-abc123.js"), &inside).unwrap();
        let (status, _, body) = get(&page, "/assets/again.js", None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, "export {}");
    }

    #[test]
    fn a_page_is_found_beside_the_program_then_in_the_checkout_and_none_without_its_index() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("copy/banda");
        let beside = dir.path().join("copy/web/dist");
        let checkout = dir.path().join("checkout/client/web/dist");
        assert!(Page::find_in(None, &program, Some(checkout.clone())).is_none());
        std::fs::create_dir_all(&checkout).unwrap();
        // A folder with no index is no page.
        assert!(Page::find_in(None, &program, Some(checkout.clone())).is_none());
        std::fs::write(checkout.join(INDEX), "").unwrap();
        let found = Page::find_in(None, &program, Some(checkout.clone())).unwrap();
        assert!(found.root().ends_with("checkout/client/web/dist"));
        std::fs::create_dir_all(&beside).unwrap();
        std::fs::write(beside.join(INDEX), "").unwrap();
        let found = Page::find_in(None, &program, Some(checkout.clone())).unwrap();
        assert!(found.root().ends_with("copy/web/dist"));
        // Named, only that folder, with its index or none.
        let named = dir.path().join("named");
        assert!(Page::find_in(Some(named.clone()), &program, Some(checkout)).is_none());
        std::fs::create_dir_all(&named).unwrap();
        std::fs::write(named.join(INDEX), "").unwrap();
        assert!(Page::find_in(Some(named), &program, None).is_some());
    }
}
