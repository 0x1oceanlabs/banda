//! Who is a member of a test's machine, written before it opens.

use banda_kernel::{PersonId, now_ms};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

/// Writes `person`'s `role` on the machine whose store is in `machine`, by
/// hand in its log as an invitation will (S3), for the kernel to read as
/// it opens; a `null` role takes theirs away.
pub fn write_role(machine: &Path, by: PersonId, person: PersonId, role: Value) {
    write_member(machine, by, person, role, None);
}

/// The same, and with `root`, the root of the network that brought them
/// (#2771), as an invitation from their own Banda will write it.
pub fn write_member(
    machine: &Path,
    by: PersonId,
    person: PersonId,
    role: Value,
    root: Option<&str>,
) {
    write_member_at(machine, by, person, (role, now_ms()), root);
}

/// The same, said at that time, as by a clock that was set since.
pub fn write_member_at(
    machine: &Path,
    by: PersonId,
    person: PersonId,
    (role, at): (Value, i64),
    root: Option<&str>,
) {
    let mut said = json!({ "person": person, "role": role });
    if let Some(root) = root {
        said["root"] = json!(root);
    }
    let sql = rusqlite::Connection::open(machine.join("project.sqlite3")).unwrap();
    sql.execute(
        "INSERT INTO kernel_events (id, module, kind, version, subject, author_kind, author_id, at, payload)
         VALUES (?1, 'members', 'changed', 1, ?2, 'person', ?3, ?4, ?5)",
        rusqlite::params![
            Uuid::now_v7().to_string(),
            person.to_string(),
            by.to_string(),
            at,
            said.to_string()
        ],
    )
    .unwrap();
}
