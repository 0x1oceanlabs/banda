//! Who is a member of a test's machine, written before it opens.

use banda_kernel::{PersonId, now_ms};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

/// Writes `person`'s `role` on the machine whose store is in `machine`, by
/// hand in its log as an invitation will (S3), for the kernel to read as
/// it opens; a `null` role takes theirs away.
pub fn write_role(machine: &Path, by: PersonId, person: PersonId, role: Value) {
    let sql = rusqlite::Connection::open(machine.join("project.sqlite3")).unwrap();
    sql.execute(
        "INSERT INTO kernel_events (id, module, kind, version, subject, author_kind, author_id, at, payload)
         VALUES (?1, 'members', 'changed', 1, ?2, 'person', ?3, ?4, ?5)",
        rusqlite::params![
            Uuid::now_v7().to_string(),
            person.to_string(),
            by.to_string(),
            now_ms(),
            json!({ "person": person, "role": role }).to_string()
        ],
    )
    .unwrap();
}
