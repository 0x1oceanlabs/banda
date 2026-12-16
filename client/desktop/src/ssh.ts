/**
 * The arguments of the one ssh the window makes: a Terminal's, where the
 * Person sits at it. Every other is started by this machine's engine
 * (#3380; `platform/network/engine/src/ssh.rs`), and a test holds the two
 * to the same options.
 */

/** What every ssh is given: no agent, no X11, no tunnel, no command of the
 * config's own, no connection shared with another ssh, the log level that
 * shows Tailscale's sign-in link, and a machine that does not answer in
 * 10 s given up (#824). */
const PLAIN_SSH = [
  "-a",
  "-x",
  "-o",
  "RemoteCommand=none",
  "-o",
  "Tunnel=no",
  "-o",
  "LogLevel=INFO",
  "-o",
  "ForwardAgent=no",
  "-o",
  "ForwardX11=no",
  "-o",
  "ConnectTimeout=10",
  "-o",
  "ControlPath=none",
  "-o",
  "ControlMaster=no",
]

/** It asks the machine every 15 s whether it is there, which keeps the
 * link open through a router, and gives up after about 12 minutes of
 * silence. Before it is in, ssh waits that long for each answer too
 * (OpenSSH), and Tailscale SSH says nothing while the Person signs in. */
const PATIENT = ["-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=48"]

/** A terminal's arguments: `remote` run at `ssh` on a terminal there,
 * with every option the engine's ssh has but `-T` and BatchMode, so ssh
 * may ask what it needs, as a passphrase, and the program there has a
 * terminal: "Sign in to Claude on <name>" runs `claude` so (ADR 0119,
 * decision 8). */
export const terminalArgs = (ssh: string, remote: string) => [
  "-t",
  ...PLAIN_SSH,
  ...PATIENT,
  "-o",
  "ClearAllForwardings=yes",
  "--",
  ssh,
  remote,
]
