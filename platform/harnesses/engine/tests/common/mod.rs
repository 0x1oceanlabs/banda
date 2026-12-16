//! A viewer of a machine: a Person who had it first, and whom the next
//! owner lowered.

use banda_kernel::{CommandId, Kernel, Participant, PersonId};
use serde_json::json;
use std::path::Path;
use std::time::Duration;

/// Waits until the kernel that had `root`'s machine let it go, for
/// another to open it.
pub async fn let_go(root: &Path) {
    let lock = root.join("machine/project.lock");
    while !std::fs::File::open(&lock).is_ok_and(|file| file.try_lock().is_ok()) {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// `first`, who had this machine before `owner`, is a viewer now.
pub async fn lowered(kernel: &Kernel, owner: PersonId, first: PersonId) {
    stands(kernel, owner, first, "viewer").await;
}

/// `first`, who had this machine before `owner`, stands as `role` now.
pub async fn stands(kernel: &Kernel, owner: PersonId, first: PersonId, role: &str) {
    let lower = json!({ "person": first, "role": role });
    let (by, command) = (Participant::Person(owner), Some(CommandId::new()));
    let call = kernel.call(by, "members.role", None, command, lower);
    call.await.unwrap();
}
