//! Which process of this machine listens on a port of its loopback, for the
//! line an ssh of ours makes (`ssh.rs`).

/// Whether process `pid` itself listens on loopback `port` here: ssh's
/// arguments show the port to every user of this machine, and the page
/// would say its hello to what answers there. Not known is no.
pub(crate) async fn listens(pid: u32, port: u16) -> bool {
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || listens_by_proc(pid, port))
            .await
            .unwrap_or(false)
    }
    #[cfg(target_os = "macos")]
    {
        let at = format!("-iTCP@127.0.0.1:{port}");
        let pid = pid.to_string();
        let args = ["-nP", "-a", "-p", &pid, &at, "-sTCP:LISTEN", "-t"];
        let said = says("/usr/sbin/lsof", &args).await;
        said.lines().any(|line| line == pid)
    }
    #[cfg(windows)]
    {
        let said = says("netstat", &["-ano", "-p", "TCP"]).await;
        listeners_in(&said, port).contains(&pid)
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (pid, port);
        false
    }
}

/// What the host's `program` printed; nothing where it did not run, or did
/// not end in time.
#[cfg(any(target_os = "macos", windows))]
async fn says(program: &str, args: &[&str]) -> String {
    let said = crate::printed::printed(program, args, std::time::Duration::from_secs(10)).await;
    said.map_or_else(
        |_| String::new(),
        |said| String::from_utf8_lossy(&said.stdout).into_owned(),
    )
}

#[cfg(target_os = "linux")]
fn listens_by_proc(pid: u32, port: u16) -> bool {
    // The table says an address as this machine keeps it.
    let at = format!("{:08X}:{port:04X}", u32::from_ne_bytes([127, 0, 0, 1]));
    let table = std::fs::read_to_string("/proc/net/tcp").unwrap_or_default();
    let sockets: Vec<String> = (table.lines().skip(1))
        .map(|row| row.split_whitespace().collect::<Vec<_>>())
        .filter(|row| row.get(1) == Some(&&*at) && row.get(3) == Some(&"0A"))
        .filter_map(|row| Some(format!("socket:[{}]", row.get(9)?)))
        .collect();
    let files = std::fs::read_dir(format!("/proc/{pid}/fd"));
    (files.into_iter().flatten().flatten())
        .filter_map(|file| std::fs::read_link(file.path()).ok())
        .any(|file| sockets.iter().any(|socket| file.as_os_str() == &**socket))
}

/// The processes `netstat -ano` says listen on loopback `port`: a TCP line
/// from `127.0.0.1:<port>` to `0.0.0.0:0`, whatever word the system's
/// language has for its state, its pid last.
#[cfg(any(windows, test))]
fn listeners_in(said: &str, port: u16) -> Vec<u32> {
    let at = format!("127.0.0.1:{port}");
    (said.lines())
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|row| row.len() > 3 && row[0] == "TCP" && row[1] == at && row[2] == "0.0.0.0:0")
        .filter_map(|row| row.last()?.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_listens_on_windows_is_read_whatever_word_its_language_has() {
        let said = "\n  Proto  Local Address  Foreign Address  State  PID\n  \
                    TCP    127.0.0.1:40001   0.0.0.0:0   ABH\u{d6}REN   812\n  \
                    TCP    127.0.0.1:40001   127.0.0.1:5  HERGESTELLT  99\n  \
                    TCP    0.0.0.0:40001   0.0.0.0:0   LISTENING   7\n  \
                    UDP    127.0.0.1:40001   *:*   5\n";
        assert_eq!(listeners_in(said, 40001), [812]);
        assert_eq!(listeners_in(said, 4000), Vec::<u32>::new());
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn only_the_process_that_listens_there_is_taken_for_it() {
        let at = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = at.local_addr().unwrap().port();
        assert!(listens(std::process::id(), port).await);
        let mut other = tokio::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap();
        assert!(!listens(other.id().unwrap(), port).await);
        other.kill().await.unwrap();
        drop(at);
        assert!(!listens(std::process::id(), port).await);
    }
}
