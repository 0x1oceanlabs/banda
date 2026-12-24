//! Reading a link is separate from making an invitation. Only its maker
//! can read it and only while it is open. The read gives the relay time
//! to take the pass without keeping the link in a command's receipt.

use super::*;
use vouched::LetsIn;

impl NetworkModule {
    /// The secret of an invitation the caller made, and its links to the
    /// places its door is served now: its maker's alone to read.
    pub(crate) async fn invitation(
        &self,
        call: Call,
        InvitationId { id }: InvitationId,
    ) -> Result<Link, Refusal> {
        // A viewer reads no link of one made while they were a member.
        brings_in(&call).await?;
        self.link(&id, person(&call)?).await
    }

    /// Refused where an invitation made now would have no link to hand.
    pub(super) async fn way_in(&self) -> Result<(), Refusal> {
        if self.paired.relay().is_some() {
            return Ok(());
        }
        match self.doors_said().await {
            Some(doors) if !doors.is_empty() => Ok(()),
            doors => Err(no_way_in(doors.is_none())),
        }
    }

    /// Wait for this pass while looking up the doors on the tailnet.
    /// Read the secret only afterwards, as the invitation can be dropped,
    /// used or expire while the list is on its way.
    async fn link(&self, id: &str, maker: PersonId) -> Result<Link, Refusal> {
        let pass = (self.paired).read_open(id, maker, |one| (one.pass, one.until))?;
        let started = tokio::time::Instant::now();
        let doors = self.doors_said().await;
        let silent = doors.is_none();
        let relay = self.paired.relay_for_link(pass, started).await;
        let secret = self.paired.secret(id, maker)?;
        let host_key = self.paired.host_key_text();
        let link = |door: String| format!("{door}/#{host_key}.{secret}");
        let relay_refuses = matches!(relay, Some((_, LetsIn::No)));
        let relay_link = relay.as_ref().map(|(at, _)| link(at.clone()));
        let (links, relay_silent) = handed(relay, doors.unwrap_or_default());
        // The door it was made for went since.
        if links.is_empty() {
            return Err(no_way_in(silent));
        }
        let links = links.into_iter().map(link).collect();
        Ok(Link {
            secret,
            links,
            relay_link,
            relay_refuses,
            relay_silent,
        })
    }
}

/// The refusal of an invitation with no link to hand, as it is made or as
/// its link is read (#5132): no relay is named, and no door is served, or
/// Tailscale is `silent` on where, which it may say yet.
fn no_way_in(silent: bool) -> Refusal {
    if silent {
        return Refusal::conflict(
            "Tailscale on this machine did not answer, so there is no link to hand out. Check that \
             Tailscale runs there and that \"Reach this machine from your other devices\" is on in \
             Settings → Machines, then try again.",
        );
    }
    Refusal::conflict(
        "Nothing serves this machine's door beyond the machine itself, so no other device could \
         use an invitation. Turn on \"Reach this machine from your other devices\" in Settings \
         → Machines. A relay set for this machine does too (`banda settings`).",
    )
}

/// Where an invitation's links go, the first the one a Person is handed:
/// the relay, but the door on the tailnet where the relay lacks this
/// invitation's pass, or most likely does (`Paired::relay_for_link`, #5168).
/// With them, whether the first is the relay's and it has yet to say (#5222).
fn handed(relay: Option<(String, LetsIn)>, mut links: Vec<String>) -> (Vec<String>, bool) {
    let Some((relay, lets_in)) = relay else {
        return (links, false);
    };
    let first = links.is_empty() || matches!(lets_in, LetsIn::Yes | LetsIn::Unsaid);
    let silent = first && matches!(lets_in, LetsIn::Unsaid | LetsIn::Unlikely);
    links.insert(if first { 0 } else { links.len() }, relay);
    (links, silent)
}

impl Paired {
    /// Reads the invitation told by `id`, for `person`, who made
    /// it, while it waits to be used. Refused alike where a device used
    /// it, its time is out, it was dropped, the engine started again since,
    /// or another made it: no word says which.
    fn read_open<T>(
        &self,
        id: &str,
        person: PersonId,
        read: impl FnOnce(&Invited) -> T,
    ) -> Result<T, Refusal> {
        let now = now_ms();
        let invitations = self.0.invitations.lock().unwrap();
        let waits = |one: &&Invited| {
            one.id == id && one.until > now && one.used_by.is_none() && one.holds.person == person
        };
        let one = invitations.iter().find(waits).ok_or_else(|| {
            Refusal::not_found(
                "This invitation was used already, its time is out, or Banda there started \
                 again since: make a new one.",
            )
        })?;
        Ok(read(one))
    }

    /// The secret while the invitation still waits for a device.
    fn secret(&self, id: &str, person: PersonId) -> Result<String, Refusal> {
        self.read_open(id, person, |one| URL_SAFE_NO_PAD.encode(one.secret))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_maker_reads_an_invitation_s_secret_and_only_while_it_waits() {
        let state = tempfile::tempdir().unwrap();
        let paired = Paired::open(state.path(), PersonId::new()).unwrap();
        let (maker, other) = (PersonId::new(), PersonId::new());
        let (id, secret, _) = paired.invite(None, maker, None, None).unwrap();
        assert_eq!(paired.secret(&id, maker).unwrap(), secret);
        assert!(paired.secret(&id, other).is_err());
        assert!(paired.secret("unknown", maker).is_err());
        // Used by a device, it is read no more, though it is kept.
        (paired.0.invitations.lock().unwrap())[0].used_by = Some("key".into());
        assert!(paired.secret(&id, maker).is_err());
        // Its time out, or dropped, it is read no more.
        let (id, _, _) = paired.invite(None, maker, None, None).unwrap();
        (paired.0.invitations.lock().unwrap())[1].until = now_ms();
        assert!(paired.secret(&id, maker).is_err());
        let (id, _, _) = paired.invite(None, maker, None, None).unwrap();
        paired.uninvite(&id).unwrap();
        let refused = paired.secret(&id, maker).unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::NotFound);
    }
    #[tokio::test(start_paused = true)]
    async fn a_link_waits_for_its_own_pass_before_its_maker_can_read_it() {
        use std::time::Duration;
        use tokio::time::timeout;

        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let (_set, relay) = watch::channel(Some("https://relay.banda.so".to_owned()));
        paired.0.relay.set(relay).unwrap();
        let told = &paired.0.invitations.told;
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            paired.vouches(),
        ));
        let _first = paired.invite(None, owner, None, None).unwrap();
        let first = paired.vouches();
        let (id, secret, _) = paired.invite(None, owner, None, None).unwrap();
        let network = NetworkModule::new(paired.clone(), 443);
        let read = network.link(&id, owner);
        tokio::pin!(read);
        let soon = Duration::from_millis(100);
        assert!(
            timeout(soon, &mut read).await.is_err(),
            "before the relay took it"
        );
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            first,
        ));
        assert!(
            timeout(soon, &mut read).await.is_err(),
            "only the first pass"
        );
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            paired.vouches(),
        ));
        assert_eq!(timeout(soon, read).await.unwrap().unwrap().secret, secret);
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_relay_the_link_names_can_say_it_took_the_pass() {
        use std::time::Duration;
        use tokio::time::timeout;

        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let (a, b) = ("http://127.0.0.1:8123", "http://127.0.0.1:8124");
        let (set, relay) = watch::channel(Some(a.to_owned()));
        paired.0.relay.set(relay).unwrap();
        let network = NetworkModule::new(paired.clone(), 443);
        let (id, _, _) = paired.invite(None, owner, None, None).unwrap();
        let read = network.link(&id, owner);
        tokio::pin!(read);
        let soon = Duration::from_millis(100);
        assert!(timeout(soon, &mut read).await.is_err());
        set.send_replace(Some(b.to_owned()));
        let told = &paired.0.invitations.told;
        told.send_replace(vouched::Latest::Taken(a.into(), paired.vouches()));
        assert!(timeout(soon, &mut read).await.is_err(), "the old relay");
        told.send_replace(vouched::Latest::Taken(b.into(), paired.vouches()));
        let link = timeout(soon, read).await.unwrap().unwrap();
        assert!(link.links[0].starts_with(b));
    }

    #[tokio::test(start_paused = true)]
    async fn a_link_is_read_only_while_it_still_waits_after_the_relay_answers() {
        use std::time::Duration;
        use tokio::time::timeout;

        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let (_set, relay) = watch::channel(Some("http://127.0.0.1:8123".to_owned()));
        paired.0.relay.set(relay).unwrap();
        let network = NetworkModule::new(paired.clone(), 443);
        let soon = Duration::from_millis(100);
        let invitations = &paired.0.invitations;
        for why in ["dropped", "used", "expired"] {
            let (id, _, _) = paired.invite(None, owner, None, None).unwrap();
            let sent = paired.vouches();
            let read = network.link(&id, owner);
            tokio::pin!(read);
            assert!(timeout(soon, &mut read).await.is_err());
            match why {
                "dropped" => paired.uninvite(&id).unwrap(),
                "used" => {
                    invitations.lock().unwrap().last_mut().unwrap().used_by =
                        Some("phone".to_owned())
                }
                _ => invitations.lock().unwrap().last_mut().unwrap().until = now_ms(),
            }
            // No list need change if the invitation went before the
            // relay heard of it.
            if why != "dropped" {
                invitations
                    .told
                    .send_replace(vouched::Latest::Taken("http://127.0.0.1:8123".into(), sent));
            }
            let refused = timeout(soon, read).await.unwrap().unwrap_err();
            assert_eq!(refused.code, banda_kernel::Code::NotFound, "{why}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_relay_cannot_hold_up_a_link_forever_or_one_whose_pass_it_never_takes() {
        use std::time::Duration;
        use tokio::time::timeout;

        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let network = NetworkModule::new(paired.clone(), 443);
        let (id, secret, _) = paired.invite(None, owner, None, None).unwrap();
        let soon = Duration::from_millis(100);
        let link = || timeout(soon, network.link(&id, owner));
        // No door is served either: there is no link to hand (#5132).
        let refused = link().await.unwrap().unwrap_err();
        assert_eq!(refused.code, banda_kernel::Code::Conflict, "no way in");
        assert_eq!(refused.message, no_way_in(false).message);
        let (set, relay) = watch::channel(Some("https://relay.example.net".to_owned()));
        paired.0.relay.set(relay).unwrap();
        let first = link().await.unwrap().unwrap();
        assert_eq!(first.secret, secret, "never told");
        assert_eq!(first.relay_link.as_ref(), first.links.first(), "#5382");

        set.send_replace(Some("https://relay.banda.so".to_owned()));
        let guest = PersonId::new();
        let (theirs, _, _) = paired.invite(None, guest, None, None).unwrap();
        let (role, _, _) = paired
            .invite(None, owner, Some(Role::Member), Some("Sam".into()))
            .unwrap();
        let wrong = network.link(&id, guest);
        assert!(timeout(soon, wrong).await.unwrap().is_err());

        // Each waits for the relay's word: whether the relay lacks its
        // pass says which link comes first (#5168).
        let link_by = Duration::from_secs(4);
        for (id, maker) in [(&id, owner), (&role, owner), (&theirs, guest)] {
            let read = network.link(id, maker);
            tokio::pin!(read);
            assert!(
                timeout(soon, &mut read).await.is_err(),
                "first list pending"
            );
            let link = timeout(link_by, read).await.unwrap().unwrap();
            assert!(!link.relay_refuses && link.relay_silent, "it has not said");
        }
        let told = &paired.0.invitations.told;
        told.send_replace(vouched::Latest::Taken(
            "https://relay.banda.so".into(),
            paired.vouches(),
        ));
        // The answer says where the relay's link lets no new device in,
        // for a machine that serves no door to hand instead (#5174).
        let refuses = async |id: &str, maker: PersonId| {
            let read = timeout(soon, network.link(id, maker)).await.unwrap();
            let link = read.unwrap();
            assert!(!link.relay_silent, "it has said");
            link.relay_refuses
        };
        for (id, maker) in [(&id, owner), (&role, owner), (&theirs, guest)] {
            assert!(!refuses(id, maker).await, "it took each pass");
        }
        told.send_replace(vouched::Latest::NoList("https://relay.banda.so".into()));
        assert_eq!(link().await.unwrap().unwrap().secret, secret, "stock");
        assert!(!refuses(&role, owner).await, "a list kept by hand");
        told.send_replace(vouched::Latest::Devices(
            "https://relay.banda.so".into(),
            paired.vouches().told_as(true),
        ));
        assert_eq!(link().await.unwrap().unwrap().secret, secret, "older relay");
        for (id, maker) in [(&id, owner), (&role, owner), (&theirs, guest)] {
            assert!(refuses(id, maker).await, "a relay that takes no passes");
        }
    }

    /// #5168: the door's link is handed first only where Banda's relay is
    /// known to lack the invitation's pass, whoever it is for: the owner's
    /// own device, a member's own, or one with a role. Any keeps the
    /// relay's where it took the pass, keeps its own list or takes none.
    #[tokio::test(start_paused = true)]
    async fn the_doors_link_comes_first_where_the_relay_lacks_the_pass() {
        let (_at, paired) = crate::joining::tests::machine();
        let owner = paired.0.owner;
        let (own, banda) = ("https://relay.example.net", "https://relay.banda.so");
        let door = "https://arc.t.ts.net";
        let (set, relay) = watch::channel(Some(banda.to_owned()));
        paired.0.relay.set(relay).unwrap();
        let guest = PersonId::new();
        let (mine, _, _) = paired.invite(None, owner, None, None).unwrap();
        let (theirs, _, _) = paired.invite(None, guest, None, None).unwrap();
        let (role, _, _) = paired
            .invite(None, owner, Some(Role::Member), Some("Sam".into()))
            .unwrap();
        let told = &paired.0.invitations.told;
        let first = async |id: &str, maker: PersonId| {
            let pass = (paired.read_open(id, maker, |one| (one.pass, one.until))).unwrap();
            let now = tokio::time::Instant::now();
            let relay = paired.relay_for_link(pass, now).await;
            handed(relay, vec![door.to_owned()]).0.remove(0)
        };
        let all = async |at: &str, why: &str| {
            for (id, maker) in [(&mine, owner), (&theirs, guest), (&role, owner)] {
                assert_eq!(first(id, maker).await, at, "{why}");
            }
        };
        told.send_replace(vouched::Latest::Taken(banda.into(), paired.vouches()));
        all(banda, "it took the pass").await;
        // A relay from before passes, which said so and is told the
        // devices alone next.
        told.send_replace(vouched::Latest::NoPasses(banda.into()));
        all(door, "it takes no passes").await;
        told.send_replace(vouched::Latest::Devices(
            banda.into(),
            paired.vouches().told_as(true),
        ));
        all(door, "a relay with no passes").await;
        // It said nothing in time, and may take each pass yet.
        told.send_replace(vouched::Latest::Pending);
        all(banda, "no word yet").await;
        // The stock relay, whose list is kept by hand.
        told.send_replace(vouched::Latest::NoList(banda.into()));
        all(banda, "takes no list").await;
        set.send_replace(Some(own.to_owned()));
        all(own, "keeps its own list").await;
        assert_eq!(handed(None, vec![door.to_owned()]).0, [door], "no relay");
    }

    /// #5222: the dialog reads the link again while its relay is silent,
    /// so silence is said only of a link that goes through the relay.
    #[test]
    fn a_silent_relay_is_said_where_its_link_is_the_one_handed() {
        let at = |lets_in| Some(("https://relay.banda.so".to_owned(), lets_in));
        let door = || vec!["https://arc.t.ts.net".to_owned()];
        assert!(handed(at(LetsIn::Unsaid), door()).1, "told, no word yet");
        assert!(!handed(at(LetsIn::Unlikely), door()).1, "the door's first");
        assert!(handed(at(LetsIn::Unlikely), Vec::new()).1, "no door");
        assert!(!handed(at(LetsIn::Yes), Vec::new()).1);
        assert!(!handed(at(LetsIn::No), Vec::new()).1);
        assert!(!handed(None, door()).1);
    }
}
