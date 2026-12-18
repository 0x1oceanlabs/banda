//! Who went from here: the fact [`REMOVED`], said once for each device and
//! each other machine of the network that is here no more, whichever road
//! it went by. A removal on another machine, which the network's log
//! brings, is said as one made here is. A device known by another ID now
//! has not gone: that is the fact [`ID_CHANGED`], said once too.
//!
//! Who was here is kept in the machine's store and compared with who is at
//! each change: the fact and what it is read from change in one
//! transaction, so a stop between the two neither loses it nor says it
//! twice. `network.remove` says it itself, in its own change, by its caller.

use crate::{ID_CHANGED, Paired, REMOVED, VERSION};
use banda_kernel::{DeviceId, Error, Participant, Tx, WeakModuleProject};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::Duration;

/// How long after a look that failed the next one comes, where nothing
/// changes first.
const AGAIN: Duration = Duration::from_secs(60);

/// Who was here at the last look: each device and each other machine by
/// the ID it was at this machine's door, with its key, and the ID it
/// stood by then, another where a join or a merge gave it one.
pub(crate) const HERE: &str = "CREATE TABLE network_here (
  id TEXT PRIMARY KEY,
  key TEXT NOT NULL,
  stands TEXT NOT NULL
)";

impl Paired {
    /// Who is here now: each device paired and each other machine of the
    /// network, by the ID it is at this machine's door, with its key.
    fn here_now(&self) -> BTreeMap<String, String> {
        let devices = (self.listed().into_iter())
            .chain(self.listed_apart())
            .map(|one| (one.id, one.key));
        let machines = (self.machines().into_iter())
            .filter(|one| !one.here)
            .map(|one| (DeviceId::of_machine(&one.host_key), one.host_key));
        (devices.chain(machines))
            .map(|(id, key)| (id.to_string(), key))
            .collect()
    }

    /// The ID the device of `key` that stood here by `id` stands by now,
    /// another; none for one that went.
    fn stands_by(&self, id: &str, key: &str) -> Option<String> {
        let is = |one: DeviceId| one.to_string() == id;
        let log = self.0.log.lock().unwrap();
        let read = log.read();
        // Two machines paired it apart, and the network has it by one ID.
        let host_key = self.host_key_text();
        if let Some((_, now)) = read.renamed(&host_key).find(|(was, _)| is(*was)) {
            return Some(now.to_string());
        }
        // The network joined has it by an ID of its own, and says nothing
        // of the one it had here. A member's device is in no network.
        let known = read.devices.iter().any(|one| is(one.device.id));
        if known || (self.0.members_devices.lock().unwrap().iter()).any(|one| is(one.id)) {
            return None;
        }
        let now = self.listed().into_iter().find(|one| one.key == key);
        now.map(|one| one.id.to_string())
    }
}

/// Says that `id` went, by `by`, and keeps it as here no more.
pub(crate) fn say(tx: &mut Tx<'_>, id: &str, by: Participant) -> Result<(), Error> {
    tx.sql()
        .execute("DELETE FROM network_here WHERE id = ?1", [id])?;
    tx.emit(REMOVED, VERSION, Some(id), by, &Value::Null)?;
    Ok(())
}

/// Says each device and machine that went since the last look, and keeps
/// who is here for the next. A device known by another ID now has not
/// gone, and what it shows runs on: the new ID is said, and the one before
/// goes as the device does. They are said by the machine's owner, whose
/// network it is.
fn look(tx: &mut Tx<'_>, paired: &Paired) -> Result<(), Error> {
    let was: Vec<[String; 3]> = (tx.sql())
        .prepare("SELECT id, key, stands FROM network_here")?
        .query_map([], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?]))?
        .collect::<Result<_, _>>()?;
    let here = paired.here_now();
    let owner = Participant::Person(paired.0.owner);
    for [id, key, stood] in &was {
        if here.contains_key(stood) {
            continue;
        }
        match paired.stands_by(stood, key) {
            Some(now) => {
                let stands = "UPDATE network_here SET stands = ?2 WHERE id = ?1";
                tx.sql().execute(stands, [id, &now])?;
                // Each ID the device had before keeps its row: only the
                // one it stood by itself says that it changed.
                if id == stood {
                    let now = json!({ "now": now });
                    tx.emit(ID_CHANGED, VERSION, Some(id), owner, &now)?;
                }
            }
            None => say(tx, id, owner)?,
        }
    }
    for (id, key) in here {
        tx.sql().execute(
            "INSERT OR IGNORE INTO network_here (id, key, stands) VALUES (?1, ?2, ?1)",
            [id, key],
        )?;
    }
    Ok(())
}

/// Looks now, for who went while the engine was stopped, and at each
/// change of who is here, until one comes once the machine's store closed.
pub(crate) async fn follow(paired: Paired, machine: WeakModuleProject) {
    let mut changes = paired.changes();
    loop {
        let Some(open) = machine.upgrade() else {
            return;
        };
        let now = paired.clone();
        let looked = open.write(move |tx| look(tx, &now)).await;
        drop(open);
        if let Err(error) = looked {
            tracing::warn!(%error, "who went from the network is not said yet");
            let _ = tokio::time::timeout(AGAIN, changes.changed()).await;
        } else {
            let _ = changes.changed().await;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::URL_SAFE_NO_PAD;
    use crate::invited::Owner;
    use crate::joining::tests::{machine, pair as joins};
    use crate::tests::{add, kernel};
    use banda_kernel::{Kernel, PersonId};
    use base64::Engine as _;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Pairs the device of `byte`'s key on `paired`, as `person`.
    fn pair(paired: &Paired, byte: u8, person: PersonId) -> DeviceId {
        let add = add(&URL_SAFE_NO_PAD.encode([byte; 32]), "A device");
        paired.add_as(add, None, person).unwrap().id
    }

    async fn asks(kernel: &Kernel, paired: &Paired, method: &str, params: Value) {
        let person = Participant::Person(paired.0.owner);
        let command = Some(banda_kernel::CommandId::new());
        let method = format!("network.{method}");
        let answer = kernel.answer(person, &method, None, command, params).await;
        answer.unwrap();
    }

    /// Waits until a look kept `id` as who is here.
    async fn seen(root: &Path, id: &str) {
        let store = rusqlite::Connection::open(root.join("machine/project.sqlite3")).unwrap();
        for _ in 0..500 {
            let row = "SELECT 1 FROM network_here WHERE id = ?1";
            if store.query_row(row, [id], |_| Ok(())).is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("no look kept {id}");
    }

    /// Waits until the kernel dropped lets go of the machine's store.
    async fn let_go(root: &Path) {
        let lock = root.join("machine/project.lock");
        while std::fs::File::open(&lock).unwrap().try_lock().is_err() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Who the machine's log says went, and by whom, once it says `many`.
    async fn went(kernel: &Kernel, paired: &Paired, many: usize) -> Vec<(String, Participant)> {
        let said = said(kernel, paired, REMOVED, many).await;
        (said.into_iter().map(|(id, by, _)| (id, by))).collect()
    }

    /// Each fact of `kind` the machine's log says, by its subject, its
    /// author and what it holds, once it says `many`, and a moment after,
    /// so one said twice is seen.
    pub(crate) async fn said(
        kernel: &Kernel,
        paired: &Paired,
        kind: &str,
        many: usize,
    ) -> Vec<(String, Participant, Value)> {
        let person = Participant::Person(paired.0.owner);
        let said = async || {
            let log = kernel.follow(person, kernel.machine().unwrap()).await;
            let events = log.unwrap().events_after(0, Default::default(), 100).await;
            (events.unwrap().into_iter())
                .filter(|event| event.module == "network" && event.kind == kind)
                .map(|event| (event.subject.unwrap(), event.author, event.payload))
                .collect::<Vec<_>>()
        };
        for _ in 0..500 {
            if said().await.len() >= many {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        said().await
    }

    /// `to` takes what the log of `from` says.
    fn shares(from: &Paired, to: &Paired) {
        to.take(Owner::machine(), from.entries()).unwrap();
    }

    #[tokio::test]
    async fn who_went_is_said_once_by_whichever_road_it_went() {
        let ((at_arc, arc), (_at_mac, mac)) = (machine(), machine());
        let phone = pair(&arc, 1, arc.0.owner);
        let tablet = pair(&arc, 2, arc.0.owner);
        let ann = PersonId::new();
        let anns = pair(&arc, 3, ann);
        joins(&arc, &mac);
        let there = DeviceId::of_machine(&mac.host_key_text()).to_string();
        let here = kernel(at_arc.path(), &arc).await;
        for id in [&there, &anns.to_string()] {
            seen(at_arc.path(), id).await;
        }
        let mut said = Vec::new();

        // Removed on another machine, which its log says here.
        shares(&arc, &mac);
        mac.remove(Owner::machine(), tablet, None).unwrap();
        shares(&mac, &arc);
        said.push(tablet.to_string());
        went(&here, &arc, said.len()).await;
        // The device of one who is no member here any more, though the
        // owner paired its key on the other machine.
        pair(&mac, 3, mac.0.owner);
        shares(&mac, &arc);
        arc.members_now(&BTreeSet::from([arc.0.owner])).unwrap();
        said.push(anns.to_string());
        went(&here, &arc, said.len()).await;
        // A machine, then a device, removed here.
        let machine = json!({ "host_key": mac.host_key_text() });
        asks(&here, &arc, "remove_machine", machine).await;
        said.push(there);
        went(&here, &arc, said.len()).await;
        asks(&here, &arc, "remove", json!({ "device": phone })).await;
        said.push(phone.to_string());

        let owner = Participant::Person(arc.0.owner);
        let said: Vec<_> = said.into_iter().map(|id| (id, owner)).collect();
        assert_eq!(went(&here, &arc, said.len()).await, said);
    }

    #[tokio::test]
    async fn a_machine_the_network_removed_says_all_the_others_went() {
        let ((_at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let phone = pair(&arc, 1, arc.0.owner);
        joins(&arc, &mac);
        let there = kernel(at_mac.path(), &mac).await;
        let other = DeviceId::of_machine(&arc.host_key_text()).to_string();
        seen(at_mac.path(), &phone.to_string()).await;
        arc.remove_machine(Owner::machine(), &mac.host_key_text(), None)
            .unwrap();
        shares(&arc, &mac);
        let said = went(&there, &mac, 2).await;
        assert_eq!(said.len(), 2, "{said:?}");
        let ids: BTreeSet<String> = said.into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, BTreeSet::from([phone.to_string(), other]));
    }

    #[tokio::test]
    async fn a_device_known_by_another_id_now_has_not_gone() {
        let ((_at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let on_arc = pair(&arc, 1, arc.0.owner);
        let on_mac = pair(&mac, 1, mac.0.owner);
        // One arc's network removed is not let in by the join.
        let lost = pair(&arc, 2, arc.0.owner);
        arc.remove(Owner::machine(), lost, None).unwrap();
        let lost = pair(&mac, 2, mac.0.owner);
        let there = kernel(at_mac.path(), &mac).await;
        for id in [on_mac, lost] {
            seen(at_mac.path(), &id.to_string()).await;
        }
        // The join gave the phone the ID the network has it by.
        joins(&arc, &mac);
        seen(at_mac.path(), &on_arc.to_string()).await;
        let ids = async |many: usize| {
            let said = went(&there, &mac, many).await;
            (said.into_iter().map(|(id, _)| id)).collect::<Vec<_>>()
        };
        assert_eq!(ids(1).await, [lost.to_string()]);
        let owner = Participant::Person(mac.0.owner);
        let now = json!({ "now": on_arc });
        assert_eq!(
            said(&there, &mac, ID_CHANGED, 1).await,
            [(on_mac.to_string(), owner, now)]
        );

        // Once it goes, so does the ID it had here before, though its key
        // was paired again by the time this machine hears of it.
        shares(&mac, &arc);
        arc.remove(Owner::machine(), on_arc, None).unwrap();
        pair(&arc, 1, arc.0.owner);
        shares(&arc, &mac);
        let said: BTreeSet<String> = ids(3).await.into_iter().collect();
        let all = [on_arc, on_mac, lost].map(|id| id.to_string());
        assert_eq!(said, BTreeSet::from(all));
    }

    #[tokio::test]
    async fn each_id_a_device_is_known_by_is_said_once_as_it_changes_and_goes_with_it() {
        let ((_at_arc, arc), (at_mac, mac)) = (machine(), machine());
        let (_at_tab, tab) = machine();
        joins(&arc, &mac);
        joins(&arc, &tab);
        // Three machines pair one phone while apart: the network has it by
        // the ID of the one that paired it first.
        let mut ids = Vec::new();
        for paired in [&tab, &arc, &mac] {
            ids.push(pair(paired, 1, paired.0.owner).to_string());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let [on_tab, on_arc, on_mac] = &ids[..] else {
            unreachable!()
        };
        let there = kernel(at_mac.path(), &mac).await;
        seen(at_mac.path(), on_mac).await;

        // The mac hears of the one machine, then of the other.
        let owner = Participant::Person(mac.0.owner);
        let mut changes = vec![(on_mac.clone(), owner, json!({ "now": on_arc }))];
        shares(&arc, &mac);
        assert_eq!(said(&there, &mac, ID_CHANGED, 1).await, changes);
        changes.push((on_arc.clone(), owner, json!({ "now": on_tab })));
        shares(&tab, &mac);
        assert_eq!(said(&there, &mac, ID_CHANGED, 2).await, changes);
        assert_eq!(went(&there, &mac, 0).await, []);

        // It goes by every ID it had here, and none of them changes again.
        let on = mac
            .listed()
            .into_iter()
            .find(|one| one.id.to_string() == *on_tab);
        mac.remove(Owner::machine(), on.unwrap().id, None).unwrap();
        let gone: BTreeSet<_> = (went(&there, &mac, 3).await.into_iter())
            .map(|(id, _)| id)
            .collect();
        assert_eq!(gone, ids.iter().cloned().collect());
        assert_eq!(said(&there, &mac, ID_CHANGED, 2).await, changes);
    }

    #[tokio::test]
    async fn who_went_while_the_engine_was_stopped_is_said_as_it_starts() {
        let (at_arc, arc) = machine();
        let phone = pair(&arc, 1, arc.0.owner);
        let first = kernel(at_arc.path(), &arc).await;
        seen(at_arc.path(), &phone.to_string()).await;
        drop(first);
        let_go(at_arc.path()).await;
        arc.remove(Owner::machine(), phone, None).unwrap();
        for _ in 0..2 {
            let again = kernel(at_arc.path(), &arc).await;
            let owner = Participant::Person(arc.0.owner);
            let said = went(&again, &arc, 1).await;
            assert_eq!(said, [(phone.to_string(), owner)]);
            drop(again);
            let_go(at_arc.path()).await;
        }
    }
}
