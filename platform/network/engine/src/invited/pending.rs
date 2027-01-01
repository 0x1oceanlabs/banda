//! A member's device an invitation paired, until the kernel says whether it
//! comes in (`Members::admit`): kept with a mark and hidden by it, and in
//! memory alone. So what the kernel did not take in comes in neither after a
//! write that failed nor after a stop, whichever Banda starts next.

use super::*;
use std::time::Duration;

/// How soon the members' devices' file is written again, where it did not
/// take what holds here already.
pub(super) const AGAIN: Duration = Duration::from_secs(30);

/// What the kernel has yet to say of a member's device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pending {
    /// Whether it takes in the Person the device brings: once they are a
    /// member it did, as they become one by that word alone. So it is in
    /// though its file does not write, which is tried until it does, or this
    /// machine stops.
    Person,
    /// Whether the member whose device it is may bring one in now. It is in
    /// the file before anyone hears it is in, or it is not in.
    Device,
}

impl PairedDevice {
    /// Whether the kernel has yet to take it in: it is nowhere said, and
    /// nothing comes in by its key.
    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }
}

impl Paired {
    /// The first device `it` picks, one the kernel has yet to take in too:
    /// for who pairs a key, which no second device may have.
    pub(crate) fn recorded(&self, it: impl Fn(&PairedDevice) -> bool) -> Option<PairedDevice> {
        let known = (self.0.known.lock().unwrap().iter())
            .find(|one| it(one))
            .cloned();
        known.or_else(|| {
            let apart = self.0.members_devices.lock().unwrap();
            apart.iter().find(|one| it(one)).cloned()
        })
    }

    /// Whether a device of `person`'s is here or on its way in, one removed
    /// meanwhile too, until the members are told with them.
    pub(super) fn brought_already(&self, person: PersonId) -> bool {
        let coming = self.0.coming.lock().unwrap().clone();
        self.recorded(|one| {
            let on_its_way = one.is_pending() || coming.contains(&one.id);
            one.person == Some(person) && (one.removed_at.is_none() || on_its_way)
        })
        .is_some()
    }

    /// The kernel took in `device`: its mark goes, and its record is in the
    /// file. Whether it is in: a further device the file does not take is not.
    pub(super) fn accepted(&self, device: DeviceId) -> bool {
        let it = |one: &PairedDevice| one.id == device && one.is_pending();
        let taken = |apart: &mut Vec<PairedDevice>| {
            (apart.iter_mut().filter(|one| it(one))).for_each(|one| one.pending = None);
        };
        let Some(pending) = self.recorded(it).and_then(|one| one.pending) else {
            return true;
        };
        let Err(refusal) = self.change_apart(it, taken) else {
            return true;
        };
        tracing::warn!(?refusal, "the members' devices' file is as it was");
        match pending {
            Pending::Device => false,
            Pending::Person => {
                let _changing = self.0.changing.lock().unwrap();
                taken(&mut self.0.members_devices.lock().unwrap());
                self.0.kept.send_modify(|kept| *kept += 1);
                self.writes_again();
                true
            }
        }
    }

    /// The kernel did not take in `device`: its record goes, and is what this
    /// answers. No file has it, so none is written.
    pub(super) fn taken_back(&self, device: DeviceId) -> Option<PairedDevice> {
        self.0.coming.lock().unwrap().retain(|one| *one != device);
        let _changing = self.0.changing.lock().unwrap();
        let mut apart = self.0.members_devices.lock().unwrap();
        let at = (apart.iter()).position(|one| one.id == device && one.is_pending())?;
        Some(apart.remove(at))
    }

    /// Writes the members' devices' file as they are here, now and then until
    /// it takes them: a start reads that file alone.
    fn writes_again(&self) {
        let here = Arc::downgrade(&self.0);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(AGAIN).await;
                let Some(paired) = here.upgrade().map(Paired) else {
                    return;
                };
                let wrote = move || paired.change_apart(|_| true, |_| ()).is_ok();
                if !matches!(tokio::task::spawn_blocking(wrote).await, Ok(false)) {
                    return;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    //! Invitations at the kernel's own door, with its own members and their
    //! log: what a device hears and where it comes in while the kernel's word
    //! on it is late, whatever that word is, and after a stop before it.

    use super::*;
    use crate::tests::{Unwritten, kernel, until};
    use banda_kernel::devices::{PROTOCOLS, ask_message, hello_message, invited_message};
    use futures::{SinkExt, StreamExt};
    use ring::rand::SystemRandom;
    use serde_json::json;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    /// The page every device of these tests asks and comes from.
    const PAGE: &str = "https://arc.example";
    const NONCE: &str = "a-nonce-of-the-device";

    type Socket = tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >;

    fn key() -> Ed25519KeyPair {
        let made = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
        Ed25519KeyPair::from_pkcs8(made.as_ref()).unwrap()
    }

    fn public(key: &Ed25519KeyPair) -> String {
        URL_SAFE_NO_PAD.encode(key.public_key().as_ref())
    }

    fn signed(key: &Ed25519KeyPair, message: &str) -> String {
        URL_SAFE_NO_PAD.encode(key.sign(message.as_bytes()))
    }

    /// The next frame the door says on `socket`.
    async fn next(socket: &mut Socket) -> Value {
        loop {
            let said = tokio::time::timeout(Duration::from_secs(30), socket.next());
            let said = said.await.expect("a frame in time").expect("an open door");
            if let Message::Text(text) = said.unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    /// Whether the door says nothing on `socket` for a while.
    async fn waits(socket: &mut Socket) -> bool {
        tokio::time::timeout(Duration::from_millis(150), next(socket))
            .await
            .is_err()
    }

    fn refused(said: &Value, code: &str) {
        assert_eq!(said["type"], "goodbye", "{said}");
        assert_eq!(said["reason"]["code"], code, "{said}");
    }

    /// A machine's door on this computer, with the kernel behind it.
    struct AtDoor {
        dir: tempfile::TempDir,
        paired: Paired,
        kernel: Arc<banda_kernel::Kernel>,
        address: std::net::SocketAddr,
    }

    impl AtDoor {
        async fn open(dir: tempfile::TempDir, owner: PersonId) -> AtDoor {
            let paired = Paired::open(dir.path(), owner).unwrap();
            let kernel = kernel(dir.path(), &paired).await;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let door = devices::router(kernel.clone(), paired.clone(), "test")
                .into_make_service_with_connect_info::<devices::Knock>();
            tokio::spawn(async move {
                axum::serve(devices::Pipes::from(listener), door)
                    .await
                    .unwrap()
            });
            let told = paired.clone();
            let settled = || !told.0.persons.lock().unwrap().members.is_empty();
            until("who the members are", settled).await;
            AtDoor {
                dir,
                paired,
                kernel,
                address,
            }
        }

        /// The same machine started again on what its disk holds now.
        async fn started_again(&self) -> AtDoor {
            fn copy(from: &Path, to: &Path) {
                std::fs::create_dir_all(to).unwrap();
                for one in std::fs::read_dir(from).unwrap() {
                    let one = one.unwrap();
                    let name = one.file_name().into_string().unwrap();
                    // No part of what a start reads, and locked while the
                    // machine runs: Windows lets no one read it, and elsewhere
                    // closing it here would end those locks.
                    if name.ends_with("-shm") || name.ends_with(".lock") {
                        continue;
                    }
                    let to = to.join(name);
                    match one.file_type().unwrap().is_dir() {
                        true => copy(&one.path(), &to),
                        false => drop(std::fs::copy(one.path(), to).unwrap()),
                    }
                }
            }
            let dir = tempfile::tempdir().unwrap();
            copy(self.dir.path(), dir.path());
            AtDoor::open(dir, self.paired.0.owner).await
        }

        async fn knocks(&self) -> (Socket, String, String) {
            let mut request = format!("ws://{}/ws", self.address)
                .into_client_request()
                .unwrap();
            request
                .headers_mut()
                .insert("origin", PAGE.parse().unwrap());
            let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
            let said = next(&mut socket).await;
            let of = |name: &str| said[name].as_str().unwrap().to_owned();
            let (nonce, host) = (of("nonce"), of("host_key"));
            (socket, nonce, host)
        }

        /// The device of `key` asks by the invitation of `secret`, or by none:
        /// where it hears the answer, and the door's first word.
        async fn asks(&self, key: &Ed25519KeyPair, secret: Option<&str>) -> (Socket, Value) {
            let (mut socket, nonce, host) = self.knocks().await;
            let message = ask_message(&nonce, &host, PAGE, &public(key), "browser", "Phone");
            let mut asks = json!({
                "type": "ask", "key": public(key), "name": "Phone", "kind": "browser",
                "sig": signed(key, &message),
            });
            if let Some(secret) = secret {
                let secret = URL_SAFE_NO_PAD.decode(secret).unwrap();
                let secret = hmac::Key::new(hmac::HMAC_SHA256, &secret);
                let said = invited_message(&nonce, &public(key));
                let proof = hmac::sign(&secret, said.as_bytes());
                asks["invited"] = json!(URL_SAFE_NO_PAD.encode(proof));
            }
            socket.send(Message::text(asks.to_string())).await.unwrap();
            let said = next(&mut socket).await;
            (socket, said)
        }

        /// As [`AtDoor::asks`], to the door's last word.
        async fn heard(&self, key: &Ed25519KeyPair, secret: &str) -> Value {
            let (mut socket, said) = self.asks(key, Some(secret)).await;
            match said["type"] == "asked" {
                true => next(&mut socket).await,
                false => said,
            }
        }

        /// What the door says to the device `id` of `key` that comes in.
        async fn hello(&self, id: DeviceId, key: &Ed25519KeyPair) -> Value {
            let (mut socket, nonce, host) = self.knocks().await;
            let hello = json!({
                "type": "hello",
                "protocol": { "min": PROTOCOLS.min, "max": PROTOCOLS.max },
                "device": id, "nonce": NONCE,
                "sig": signed(key, &hello_message(&nonce, &host, PAGE, NONCE)),
            });
            socket.send(Message::text(hello.to_string())).await.unwrap();
            next(&mut socket).await
        }

        fn invites(&self, by: PersonId, role: Option<Role>) -> (String, String) {
            let name = role.map(|_| "Ann".to_owned());
            let (id, secret, _) = self.paired.invite(None, by, role, name).unwrap();
            (id, secret)
        }

        /// The record of `key` here, whether it is in or not.
        fn record(&self, key: &Ed25519KeyPair) -> Option<PairedDevice> {
            self.paired.recorded(|one| one.key == public(key))
        }

        async fn members(&self) -> usize {
            let owner = banda_kernel::Participant::Person(self.paired.0.owner);
            let call = self
                .kernel
                .call(owner, "members.list", None, None, json!({}));
            call.await.unwrap().as_array().unwrap().len()
        }

        /// Nothing of the device of `key`, `id` once, is here: it comes in by
        /// no `hello`, and is a stranger where it asks.
        async fn is_out(&self, id: DeviceId, key: &Ed25519KeyPair, members: usize) {
            assert!(self.record(key).is_none());
            refused(&self.hello(id, key).await, "forbidden");
            let (mut socket, said) = self.asks(key, None).await;
            assert_eq!(said["type"], "asked", "{said}");
            assert!(waits(&mut socket).await, "the Person allows it, or no one");
            assert_eq!(self.members().await, members);
        }
    }

    /// An invitation used at a door whose kernel has yet to say its word.
    struct Late {
        at: AtDoor,
        /// The role it offers; none for a further device of its maker's.
        role: Option<Role>,
        /// What the word is to be.
        yes: bool,
        id: String,
        secret: String,
        key: Ed25519KeyPair,
        /// Where the device that used it hears.
        socket: Socket,
        device: DeviceId,
        /// The members once the word came.
        members: usize,
        /// The writes of the machine's log wait for this one, and the kernel's
        /// next words with them, as it says one at a time.
        log: rusqlite::Connection,
        other: Socket,
    }

    impl Late {
        async fn word(role: Option<Role>, yes: bool) -> Late {
            let dir = tempfile::tempdir().unwrap();
            let at = AtDoor::open(dir, PersonId::new()).await;
            let owner = at.paired.0.owner;
            // An admin other than the owner made it, and is one no more by the
            // time it is used where the word is no.
            let (_, secret) = at.invites(owner, Some(Role::Admin));
            let bo = key();
            assert_eq!(at.heard(&bo, &secret).await["type"], "paired");
            let maker = at.record(&bo).unwrap().person.unwrap();
            let (id, secret) = at.invites(maker, role);
            if !yes {
                let params = json!({ "person": maker, "role": "viewer" });
                let owner = banda_kernel::Participant::Person(owner);
                let command = Some(banda_kernel::CommandId::new());
                let call = at.kernel.call(owner, "members.role", None, command, params);
                call.await.unwrap();
            }

            let log = rusqlite::Connection::open(at.dir.path().join("machine/project.sqlite3"));
            let log = log.unwrap();
            log.busy_timeout(Duration::from_secs(5)).unwrap();
            log.execute_batch("BEGIN IMMEDIATE").unwrap();
            // Another Person is being taken in, and that waits for the log.
            let (_, others) = at.invites(owner, Some(Role::Member));
            let first = key();
            let (other, said) = at.asks(&first, Some(&others)).await;
            assert_eq!(said["type"], "asked", "{said}");
            until("the first", || at.record(&first).is_some()).await;
            tokio::time::sleep(Duration::from_millis(300)).await;

            let key = key();
            let (mut socket, said) = at.asks(&key, Some(&secret)).await;
            assert_eq!(said["type"], "asked", "{said}");
            until("its record", || at.record(&key).is_some()).await;
            let device = at.record(&key).unwrap().id;
            assert!(waits(&mut socket).await, "the word is late");
            let members = 3 + usize::from(yes && role.is_some());
            Late {
                at,
                role,
                yes,
                id,
                secret,
                key,
                socket,
                device,
                members,
                log,
                other,
            }
        }

        /// Does `does` with each kind of an invitation and each word, all at once:
        /// the log is held for one of them no longer than it needs.
        async fn each(does: impl AsyncFn(Late)) {
            let kinds = [
                (Some(Role::Member), true),
                (None, true),
                (Some(Role::Member), false),
                (None, false),
            ];
            let one = async |(role, yes)| does(Late::word(role, yes).await).await;
            futures::future::join_all(kinds.map(one)).await;
        }

        /// Lets the kernel say its words.
        async fn says(&mut self) {
            self.log.execute_batch("ROLLBACK").unwrap();
            assert_eq!(next(&mut self.other).await["type"], "paired");
        }

        /// It is as the word says, here and after a start.
        async fn is_so(&self) {
            let again = self.at.started_again().await;
            for at in [&self.at, &again] {
                match self.yes {
                    true => {
                        let said = at.hello(self.device, &self.key).await;
                        assert_eq!(said["type"], "welcome", "{said}");
                        assert_eq!(at.members().await, self.members);
                    }
                    false => at.is_out(self.device, &self.key, self.members).await,
                }
            }
        }
    }

    /// It hears nothing and comes in nowhere before the word; asked again
    /// meanwhile, it hears the same one.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_device_is_in_by_the_kernels_word_and_not_before() {
        Late::each(async |mut late| {
            let (mut again, said) = late.at.asks(&late.key, Some(&late.secret)).await;
            assert_eq!(said["type"], "asked", "{said}");
            assert!(waits(&mut again).await && waits(&mut late.socket).await);
            refused(&late.at.hello(late.device, &late.key).await, "forbidden");
            let (waiting, used) = late.at.paired.uses(|_| true);
            assert!(waiting.contains(&late.id), "no window says it joined");
            assert!(used.iter().all(|one| one.device != late.device));
            // Not even where a stop, and another Banda, would find it.
            let file = std::fs::read_to_string(&late.at.paired.0.members_devices_file).unwrap();
            assert!(!file.contains(&public(&late.key)), "{file}");
            let listed = late.at.paired.listed_apart();
            assert!(listed.iter().all(|one| one.id != late.device));

            late.says().await;
            let (said, again) = (next(&mut late.socket).await, next(&mut again).await);
            if late.yes {
                for said in [said, again] {
                    assert_eq!(said["type"], "paired", "{said}");
                    assert_eq!(said["device"], json!(late.device));
                }
                let (_, used) = late.at.paired.uses(|_| true);
                assert!(used.iter().any(|one| one.device == late.device));
            } else {
                refused(&said, "forbidden");
                refused(&again, "busy");
            }
            late.is_so().await;
        })
        .await;
    }

    /// Called back before the word, it is refused as its device is in, or
    /// closed for good as it is not.
    #[tokio::test(flavor = "multi_thread")]
    async fn one_called_back_before_the_word_goes_by_it() {
        Late::each(async |mut late| {
            let (paired, id) = (late.at.paired.clone(), late.id.clone());
            let back = tokio::spawn(async move { paired.call_back(id).await });
            until("called back", || late.at.paired.is_called_back(&late.id)).await;
            assert!(!back.is_finished());
            late.says().await;
            let said = next(&mut late.socket).await;
            let back = back.await.unwrap();
            if late.yes {
                assert_eq!(said["type"], "paired", "{said}");
                let refused = back.unwrap_err();
                assert_eq!(refused.code, banda_kernel::Code::Conflict);
                assert!(refused.message.starts_with("A device came in"));
            } else {
                refused(&said, "forbidden");
                back.unwrap();
                for key in [&late.key, &key()] {
                    refused(&late.at.heard(key, &late.secret).await, "forbidden");
                }
            }
            late.is_so().await;
        })
        .await;
    }

    /// Removed before the word, it never hears it is paired: the first answer
    /// says what it is by then.
    #[tokio::test(flavor = "multi_thread")]
    async fn one_removed_before_the_word_is_not_told_it_is_paired() {
        Late::each(async |mut late| {
            let (mut again, _) = late.at.asks(&late.key, Some(&late.secret)).await;
            assert!(waits(&mut again).await);
            assert!(late.at.paired.remove_apart(late.device, None).unwrap());
            late.says().await;
            let said = next(&mut late.socket).await;
            refused(&said, if late.yes { "revoked" } else { "forbidden" });
            refused(&next(&mut again).await, "forbidden");
            let now = late.at.started_again().await;
            for at in [&late.at, &now] {
                let said = at.hello(late.device, &late.key).await;
                refused(&said, if late.yes { "revoked" } else { "forbidden" });
            }
            refused(&late.at.heard(&late.key, &late.secret).await, "forbidden");
        })
        .await;
    }

    /// Gone before the word, it is in all the same where that is yes, and comes
    /// back by its key.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_word_that_comes_too_late_to_be_heard_counts() {
        Late::each(async |mut late| {
            late.socket.close(None).await.unwrap();
            late.says().await;
            until("the word", || {
                (late.at.record(&late.key)).is_none_or(|one| !one.is_pending())
            })
            .await;
            late.is_so().await;
        })
        .await;
    }

    /// Stopped before the word, the machine starts with no such device and no
    /// such member, whatever the kernel was about to say.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_stop_before_the_word_lets_no_one_in() {
        Late::each(async |late| {
            let again = late.at.started_again().await;
            // The Person who waited before it is not in either.
            again.is_out(late.device, &late.key, 2).await;
            // Nor does the next write of the file bring it.
            let (_, secret) = again.invites(again.paired.0.owner, Some(Role::Member));
            assert_eq!(again.heard(&key(), &secret).await["type"], "paired");
            let file = &again.paired.0.members_devices_file;
            let kept = std::fs::read_to_string(file).unwrap();
            assert!(!kept.contains(&public(&late.key)), "{kept}");
        })
        .await;
    }

    /// The file could not be written as the word came. A Person taken in comes
    /// in all the same till the machine stops, and is a member with no device
    /// after; a member's further device was never told it is paired; and one
    /// refused is not in.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_word_the_file_does_not_take_is_not_read_as_a_yes() {
        Late::each(async |mut late| {
            let file = Unwritten::of(&late.at.paired);
            late.says().await;
            let said = next(&mut late.socket).await;
            let kept = late.yes && late.role.is_some();
            match (late.yes, kept) {
                (_, true) => assert_eq!(said["type"], "paired", "{said}"),
                (true, false) => refused(&said, "busy"),
                (false, _) => refused(&said, "forbidden"),
            }
            file.back();
            match kept {
                true => {
                    let said = late.at.hello(late.device, &late.key).await;
                    assert_eq!(said["type"], "welcome", "{said}");
                }
                false => late.at.is_out(late.device, &late.key, late.members).await,
            }
            let again = late.at.started_again().await;
            again.is_out(late.device, &late.key, late.members).await;
            // It may ask again by the same invitation.
            if late.yes && !kept {
                let said = late.at.heard(&late.key, &late.secret).await;
                assert_eq!(said["type"], "paired", "{said}");
            }
        })
        .await;
    }

    /// The Person was taken in as the machine stopped, before its file had
    /// their device; an older Banda, its clock set back, paired the key for
    /// another and removed it. Nothing comes in by it after.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_key_an_older_banda_removed_by_a_clock_set_back_stays_out() {
        let mut late = Late::word(Some(Role::Member), true).await;
        let file = Unwritten::of(&late.at.paired);
        late.says().await;
        assert_eq!(next(&mut late.socket).await["type"], "paired");
        file.back();
        // What the older one left, written by hand.
        let file = &late.at.paired.0.members_devices_file;
        let mut apart: Vec<PairedDevice> = read_or_none(file);
        let mut anew = late.at.record(&late.key).unwrap();
        (anew.id, anew.person) = (DeviceId::new(), Some(PersonId::new()));
        anew.added_at -= 3_600_000;
        anew.removed_at = Some(anew.added_at + 1000);
        apart.push(anew.clone());
        keep_json(file, &apart).unwrap();

        let again = late.at.started_again().await;
        refused(&again.hello(late.device, &late.key).await, "forbidden");
        refused(&again.hello(anew.id, &late.key).await, "revoked");
        let (mut socket, said) = again.asks(&late.key, None).await;
        assert_eq!(said["type"], "asked", "{said}");
        assert!(waits(&mut socket).await, "a Person allows it, or no one");
    }
}
