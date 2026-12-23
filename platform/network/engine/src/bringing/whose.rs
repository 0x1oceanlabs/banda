//! Whose row of `hosts.toml` a host key is (#5301): whether another row
//! proved it, and which row `network.machines` says each machine is.
//!
//! A row is the machine it proved by the ssh it has now, whatever its door
//! says. Where that proved none yet, or with no ssh, it is the machine at
//! the row's door, else the one a window handed by the row's name: at the
//! row's relay, or, with no ssh in the row, at any, as one invited anew at
//! another door. The refusal asks for less: a row with no ssh refuses the
//! key of every machine handed by its name or at its door.

use super::Brought;
use crate::ssh::{Here, Listed, Row};
use crate::{Machine, Member, Paired, PairedDevice};
use banda_kernel::Refusal;
use std::collections::HashSet;

/// What a row is a machine by, the strongest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum By {
    Ssh,
    Door,
    Relay,
    Name,
}

impl Brought {
    /// Whether it was brought by `row`, by the ssh that has now.
    pub(super) fn came_by(&self, row: &Listed) -> bool {
        self.name == row.name && Some(&self.ssh) == row.ssh.as_ref()
    }
}

/// What tells whose machine a row is, of one device.
struct Known<'a> {
    /// What ssh brought, in the order it came.
    brought: &'a [Brought],
    /// The members of this network, at each door they say now.
    members: &'a [Member],
    /// The machines the device reaches: a door its machine said is in no
    /// hand.
    reached: &'a [Machine],
    /// What a window handed it.
    handed: &'a [Machine],
}

impl<'a> Known<'a> {
    /// The host key of the machine `row` is, and by what: of two that fit
    /// alike, the last.
    fn of(&self, row: &Listed) -> Option<(By, &'a str)> {
        if let Some(one) = self.brought.iter().rfind(|one| one.came_by(row)) {
            return Some((By::Ssh, &one.host_key));
        }
        // The log says where a member is now, one admitted anew the last:
        // one handed there before may be gone.
        let last = |fits: &dyn Fn(&&Machine) -> bool| {
            let member =
                |one: &&Machine| (self.members.iter()).any(|it| it.host_key == one.host_key);
            (self.reached.iter().rfind(|one| member(one) && fits(one)))
                .or_else(|| self.reached.iter().rfind(|one| fits(one)))
                .or_else(|| self.handed.iter().rfind(|one| fits(one)))
                .map(|one| &one.host_key)
        };
        let at_door = |door: &String| {
            (self.members.iter().rfind(|one| one.doors.contains(door)))
                .map(|one| &one.host_key)
                .or_else(|| last(&|one| one.door.as_ref() == Some(door)))
        };
        let named = |one: &&Machine| one.name == row.name;
        let at_relay = |relay: &String| last(&|one| named(one) && one.at_relay(relay));
        // By its name alone where no other has it: a machine joined at its
        // door is handed by the name it says itself.
        let alone = || {
            let mut all = (self.handed.iter()).filter(|one| row.ssh.is_none() && named(one));
            (all.next().filter(|_| all.next().is_none())).map(|one| &one.host_key)
        };
        let found = |by, key: Option<&'a String>| Some((by, key?.as_str()));
        found(By::Door, row.door.as_ref().and_then(at_door))
            .or_else(|| found(By::Relay, row.relay.as_ref().and_then(at_relay)))
            .or_else(|| found(By::Name, alone()))
    }
}

impl Paired {
    /// The other row of `hosts.toml` whose machine proved `host_key`
    /// ([`Paired::another_of`]). Or that the file does not read.
    pub(super) fn proved_by_another(
        &self,
        here: &Here,
        name: &str,
        host_key: &str,
    ) -> Result<Option<String>, Refusal> {
        self.another_of(&crate::ssh::rows(&here.config)?, name, host_key)
    }

    /// The row of `rows` but `name` whose machine proved `host_key`: one
    /// brought by ssh, or one with no ssh that a window handed. Or why they
    /// cannot say it: they have no row `name` either, as a file emptied to
    /// be written.
    pub(super) fn another_of(
        &self,
        rows: &[Listed],
        name: &str,
        host_key: &str,
    ) -> Result<Option<String>, Refusal> {
        Row::among(rows.to_vec(), name)?;
        let brought = self.0.brought.lock().unwrap().clone();
        let known = self.0.known.lock().unwrap();
        let handed = |row: &Listed| {
            let mut machines = (known.iter()).flat_map(|one| &one.machines);
            machines.any(|one| {
                one.host_key == host_key
                    && (one.name == row.name || (row.door.is_some() && one.door == row.door))
            })
        };
        let proved = |row: &Listed| match row.ssh {
            Some(_) => (brought.iter()).any(|one| one.came_by(row) && one.host_key == host_key),
            None => handed(row),
        };
        Ok((rows.iter())
            .find(|row| row.name != name && proved(row))
            .map(|row| row.name.clone()))
    }

    /// The machines `device` reaches, `reached`, each with the row of
    /// `hosts.toml` it is, for a program on this machine: with them, those only a
    /// row's ssh reaches, by no road of their own, one this network removed
    /// too while its row stays.
    pub(crate) fn by_row(
        &self,
        device: &PairedDevice,
        reached: Vec<Machine>,
    ) -> Vec<(Machine, Option<String>)> {
        // By whichever device of this machine's it came last, as whose row
        // it is does not turn on who asks; not by one removed since.
        let mut brought = self.0.brought.lock().unwrap().clone();
        {
            let known = self.0.known.lock().unwrap();
            brought.retain(|row| known.iter().any(|one| one.brings(&row.key)));
        }
        let members = self.0.members.borrow().clone();
        let known = Known {
            brought: &brought,
            members: &members,
            reached: &reached,
            handed: &device.machines,
        };
        let rows = self.rows_read();
        let rows: Vec<_> = (rows.iter())
            .filter_map(|row| Some((known.of(row)?, row)))
            .collect();
        // Two rows may fit one machine: it is the one that fits it best.
        let row_of = |host_key: &str| {
            (rows.iter())
                .filter(|((_, key), _)| *key == host_key)
                .min_by_key(|((by, _), _)| *by)
                .map(|(_, row)| row.name.clone())
        };
        let mut seen: HashSet<_> = reached.iter().map(|one| one.host_key.clone()).collect();
        seen.insert(self.host_key_text());
        let by_ssh_alone = (rows.iter())
            .filter_map(|((_, key), row)| {
                let own = |one: &&Brought| {
                    one.came_by(row) && one.host_key == *key && device.brings(&one.key)
                };
                Some(brought.iter().rfind(own)?.machine())
            })
            .filter(|one| seen.insert(one.host_key.clone()));
        (reached.iter().cloned().chain(by_ssh_alone))
            .map(|one| {
                let row = row_of(&one.host_key);
                (one, row)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Seed;
    use crate::bringing::tests::{ARC, adopt, at_arc, key};
    use crate::invited::Owner;
    use banda_kernel::DeviceId;

    const HARBOR: &str = "https://harbor.example.ts.net";
    const RELAY: &str = "https://relay.example.net";

    fn machine(host: u8, name: &str, door: Option<&str>, relay: Option<&str>) -> Machine {
        Machine {
            name: name.to_owned(),
            host_key: key(host),
            door: door.map(str::to_owned),
            relay: relay.map(str::to_owned),
            device: DeviceId::new(),
        }
    }

    /// The row of `hosts.toml` at the door [`HARBOR`].
    fn harbor_row() -> String {
        format!("[[hosts]]\nname = \"harbor\"\ndoor = \"{HARBOR}\"\n")
    }

    /// Every kind of row, and what of it is proof.
    #[test]
    fn a_row_is_the_machine_its_ssh_proved_else_the_one_at_its_door_else_of_its_name() {
        let brought = |ssh: &str, host| Brought {
            name: "harbor".to_owned(),
            ssh: ssh.to_owned(),
            key: key(7),
            host_key: key(host),
            device: DeviceId::new(),
        };
        let brought = [brought("harbor", 1), brought("was", 2)];
        const OTHER: &str = "https://other.example.net";
        const MEMBER: &str = "https://member.example.ts.net";
        let handed = [
            machine(3, "harbor", None, Some(RELAY)),
            machine(4, "harbor", None, Some(OTHER)),
            machine(5, "attic", Some(HARBOR), None),
        ];
        let reached = [
            machine(5, "attic", Some(HARBOR), None),
            machine(8, "gone", Some(MEMBER), None),
            machine(6, "quay", Some(MEMBER), None),
            machine(9, "cove", None, Some(RELAY)),
        ];
        let known = Known {
            brought: &brought,
            members: &[],
            reached: &reached,
            handed: &handed,
        };
        let by = |by, host: u8| Some((by, key(host)));
        for (ssh, door, relay, is) in [
            // By ssh, whatever its door says.
            ("harbor", "", "", by(By::Ssh, 1)),
            ("harbor", HARBOR, RELAY, by(By::Ssh, 1)),
            // An address that proved none yet, as one just changed: no
            // machine by its name alone.
            ("elsewhere", "", "", None),
            ("elsewhere", HARBOR, "", by(By::Door, 5)),
            ("elsewhere", "https://was.example.ts.net", "", None),
            ("elsewhere", "", RELAY, by(By::Relay, 3)),
            ("elsewhere", "", "https://was.example.net", None),
            // At its door, a member's too, which no window handed.
            ("", HARBOR, "", by(By::Door, 5)),
            ("", MEMBER, "", by(By::Door, 6)),
            // Of two by its name, the one at its relay, or none.
            ("", "https://was.example.ts.net", "", None),
            ("", "", "https://was.example.net", None),
            ("", "", RELAY, by(By::Relay, 3)),
            ("", "", "https://relay.example.net/", by(By::Relay, 3)),
        ] {
            let said = |text: &str| Some(text.to_owned()).filter(|text| !text.is_empty());
            let mut row: Listed = toml::from_str("name = \"harbor\"").unwrap();
            (row.ssh, row.door, row.relay) = (said(ssh), said(door), said(relay));
            let proved = known.of(&row).map(|(by, key)| (by, key.to_owned()));
            assert_eq!(proved, is, "{row:?}");
        }
        // Of two members, the one admitted last, whatever was handed since.
        let member = |host: u8| Member {
            host_key: key(host),
            name: None,
            here: false,
            added_at: 0,
            doors: vec![HARBOR.to_owned()],
            relay: None,
        };
        let known = Known {
            members: &[member(9), member(6)],
            reached: &[
                machine(9, "harbor", None, Some(RELAY)),
                machine(6, "harbor", None, Some(RELAY)),
                machine(3, "harbor", None, Some(RELAY)),
            ],
            ..known
        };
        for road in [
            format!("door = \"{HARBOR}\""),
            format!("relay = \"{RELAY}\""),
        ] {
            let row = toml::from_str(&format!("name = \"harbor\"\n{road}")).unwrap();
            assert_eq!(known.of(&row).unwrap().1, key(6), "{row:?}");
        }
    }

    #[test]
    fn a_row_with_other_roads_is_still_the_machine_of_its_name() {
        let handed = [machine(5, "attic", Some(HARBOR), None)];
        let reached = [machine(9, "cove", None, Some(RELAY))];
        let known = Known {
            brought: &[],
            members: &[],
            reached: &reached,
            handed: &handed,
        };
        // Invited anew at another door or relay, it is still the one of its
        // name. A member says its relay itself, in no hand.
        for (row, is) in [
            ("name = \"attic\"\ndoor = \"https://was.example.ts.net\"", 5),
            ("name = \"attic\"\nrelay = \"https://was.example.net\"", 5),
            (
                "name = \"cove\"\nssh = \"cove\"\nrelay = \"https://relay.example.net\"",
                9,
            ),
        ] {
            let row = toml::from_str(row).unwrap();
            assert_eq!(known.of(&row).unwrap().1, key(is), "{row:?}");
        }
    }

    #[test]
    fn a_program_here_hears_each_machine_s_row_and_those_only_ssh_reaches() {
        let (dir, paired, _seed, window) = at_arc();
        let file = dir.path().join("hosts.toml");
        let harbor = harbor_row();
        std::fs::write(&file, format!("{ARC}{harbor}")).unwrap();
        let handed = [
            machine(3, "quay", Some(HARBOR), None),
            machine(4, "attic", Some("https://attic.example.ts.net"), None),
        ];
        paired
            .hand(Owner::machine(), window, handed.to_vec())
            .unwrap();
        let said = || {
            let device = paired.paired_by(&key(7)).unwrap();
            (paired
                .by_row(&device, paired.reached(Some(window)))
                .into_iter())
            .map(|(one, row)| (one.name.clone(), one.has_road(), row))
            .collect::<Vec<_>>()
        };
        let by =
            |name: &str, road, row: Option<&str>| (name.to_owned(), road, row.map(str::to_owned));
        let all = [
            by("quay", true, Some("harbor")),
            by("attic", true, None),
            by("arc", false, Some("arc")),
        ];
        assert_eq!(said(), all);
        // A device is told of none only ssh reaches.
        assert_eq!(paired.reached(Some(window)), handed);
        // Whichever device asks, a row is the machine its ssh proved; one
        // only ssh reaches is of the device it was brought for alone.
        let other = crate::tests::add(&key(3), "other");
        let other = paired.add_as(other, None, paired.0.owner).unwrap();
        let arc = machine(2, "quay", Some("https://arc.example.ts.net"), None);
        let row = |reached| paired.by_row(&other, reached);
        assert!(row(Vec::new()).is_empty());
        assert_eq!(row(vec![arc.clone()]), [(arc, Some("arc".to_owned()))]);
        // Half written, it says nothing: the rows are those last read.
        std::fs::write(&file, format!("{ARC}[[hosts]]\nname = \"har")).unwrap();
        assert_eq!(said(), all);
        // Nor does one with roads it said itself lose them meanwhile.
        let relay = Some(RELAY.to_owned());
        let roads = crate::handed::Said { door: None, relay };
        paired.says_roads(&key(2), roads).unwrap();
        assert_eq!(said()[2], by("arc", true, Some("arc")));
        paired
            .says_roads(&key(2), crate::handed::Said::default())
            .unwrap();
        // Nor does one emptied, as an editor does before it writes.
        std::fs::write(&file, "").unwrap();
        assert_eq!(said(), all);
        // Gone elsewhere by ssh, a row has proved nothing yet.
        let moved = ARC.replace("roma@arc", "roma@elsewhere");
        std::fs::write(&file, format!("{moved}{harbor}")).unwrap();
        assert_eq!(said(), all[..2]);
    }

    #[test]
    fn of_two_rows_one_machine_fits_it_is_the_one_it_fits_best() {
        let (dir, paired, _seed, window) = at_arc();
        let file = dir.path().join("hosts.toml");
        let quay = "[[hosts]]\nname = \"quay\"\ndoor = \"https://quay.example.ts.net\"\n";
        let harbor = harbor_row();
        let named = "[[hosts]]\nname = \"before\"\nrelay = \"https://relay.example.net\"\n";
        std::fs::write(&file, format!("{quay}{harbor}{named}{ARC}")).unwrap();
        let handed = vec![
            machine(3, "quay", Some(HARBOR), None),
            machine(2, "before", None, Some(RELAY)),
        ];
        paired.hand(Owner::machine(), window, handed).unwrap();
        let device = paired.paired_by(&key(7)).unwrap();
        let rows = |reached| -> Vec<_> {
            (paired.by_row(&device, reached).into_iter())
                .map(|(_, row)| row.unwrap())
                .collect()
        };
        assert_eq!(rows(paired.reached(Some(window))), ["harbor", "arc"]);
        // One that has no road of its own left is still its ssh row's.
        assert_eq!(rows(Vec::new()), ["arc"]);
    }

    /// A machine set up anew has another host key: its row is the one that
    /// came by ssh last, to whichever device here, but to one let go of.
    #[test]
    fn a_row_is_the_machine_that_came_by_its_ssh_last_to_a_device_still_paired() {
        let (_dir, paired, _seed, _window) = at_arc();
        let cli = crate::Add {
            kind: crate::DeviceKind::Cli,
            origin: None,
            ..crate::tests::add(&key(9), "cli")
        };
        let cli = paired.add_as(cli, None, paired.0.owner).unwrap().id;
        adopt(&paired, &Seed([9; 32]), key(4));
        let door = Some("https://arc.example.ts.net");
        let both = [machine(2, "was", door, None), machine(4, "is", door, None)];
        let rows = || -> Vec<_> {
            let device = paired.paired_by(&key(7)).unwrap();
            (paired.by_row(&device, both.to_vec()).into_iter())
                .map(|(one, row)| (one.name, row.is_some()))
                .collect()
        };
        let is = |was, is| vec![("was".to_owned(), was), ("is".to_owned(), is)];
        // Remembered alone, it is older than what ssh heard.
        assert_eq!(rows(), is(true, false));
        let [cli_s, window_s] = &paired.brought_rows()[..] else {
            panic!("one of each device");
        };
        for (heard, now) in [
            (cli_s, is(false, true)),
            (window_s, is(true, false)),
            (cli_s, is(false, true)),
        ] {
            paired.heard_again(heard);
            assert_eq!(rows(), now);
        }
        paired.remove(Owner::machine(), cli, None).unwrap();
        assert_eq!(rows(), is(true, false));
    }

    #[test]
    fn a_member_is_the_row_of_any_door_it_says() {
        use crate::joining::tests::{machine as a_machine, pair};
        let (dir, paired, _seed, window) = at_arc();
        let harbor = harbor_row();
        std::fs::write(dir.path().join("hosts.toml"), harbor).unwrap();
        let (_far, far) = a_machine();
        pair(&paired, &far);
        far.served_at(vec!["https://a.example.ts.net".into(), HARBOR.into()]);
        far.say_doors().unwrap();
        paired.take(Owner::machine(), far.entries()).unwrap();
        let reached = paired.reached(Some(window));
        assert_eq!(
            reached[0].door.as_deref(),
            Some("https://a.example.ts.net"),
            "its first"
        );
        let device = paired.paired_by(&key(7)).unwrap();
        let said = paired.by_row(&device, reached.clone());
        assert_eq!(said, [(reached[0].clone(), Some("harbor".to_owned()))]);
    }
}
