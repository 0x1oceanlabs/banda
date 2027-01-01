# Relay

The relay a machine and its devices meet through when no direct path is
found, and that carries a browser's every byte (ADR 0177, decision 6;
the spike's [research](../../docs/research/2026-12-09-a-machine-dialled-by-its-key.md)).
It is n0's `iroh-relay`, pinned by version, and Banda runs it at
`relay.banda.so`. It is Banda Cloud's, and this page is how we run
ours (ADR 0180, decision 4).

This page describes the existing relay. The planned managed relay
([ADR 0239](../../docs/adr/0239-a-managed-relay-grant-only-carries-traffic.md))
has a separate access check and deployment.

It sees which keys talk to which, when, and how many bytes. It never
sees what they say: the connection is QUIC with TLS end to end, keyed by
the machine and the device. It keeps no state, so a relay lost is a
relay started again.

## What it needs

- A Linux VM with a public IPv4 (and IPv6, if it has one), Docker, and
  1 vCPU and 2 GB: one relay holds tens of thousands of connections.
- A DNS name pointing at it, an `A` record (and `AAAA`), with no proxy
  in front: a proxy that ends TLS breaks it.
- Open: TCP 80 (Let's Encrypt), TCP 443 (the relay, over WebSocket),
  UDP 7842 (QUIC address discovery, where hole punching starts).

## The server

A relay that is broken into sees what the relay sees: which keys
connect, from which addresses, when, and how many bytes; and it can
refuse to carry them. It reads no traffic, which is end to end, and
opens no machine's door, which asks for a device's key. Still, the VM
is kept as a server facing the world is:

- **Sign-in by key only:** `PasswordAuthentication no` and
  `KbdInteractiveAuthentication no` in `/etc/ssh/sshd_config`, then
  `systemctl reload ssh`.
- **A firewall** that lets in TCP 22, 80 and 443 and UDP 7842, and
  nothing else: `ufw allow 22/tcp`, `ufw allow 80/tcp`,
  `ufw allow 443/tcp`, `ufw allow 7842/udp`, `ufw enable`. The relay
  needs no other UDP port: iroh-relay has no STUN.
- **Security updates by themselves:** the `unattended-upgrades`
  package, enabled (`dpkg-reconfigure -plow unattended-upgrades`).
- **The container with little:** `compose.yaml` drops every capability
  but binding ports below 1024, and gives it a file system it cannot
  write but its certificates.

## Files

| File | What it is |
| --- | --- |
| `compose.yaml` | The container: n0's image, host networking, the certificates in a volume |
| `config.toml` | Its name, Let's Encrypt, who may use it (`access`), and how much one client may send (`limits`) |

## Starting it on a new server

1. Make the VM, keep it as [the server](#the-server) says, and point
   the name at it.
2. Copy this folder to it. `hostname` and `contact` in `config.toml`
   are `relay.banda.so` and `hi@banda.so`, the address Let's Encrypt
   is given.
3. Who may use it, in `config.toml`: the keys listed
   (`[access] allowlist`), by hand until the account lets in what it
   knows (ADR 0177, decision 6). A machine that answers is listed by
   its host key, which `banda status` says; a device that dials, by
   its device key, which `banda devices list` says on a machine it
   paired with (ADR 0177, decision 4). Both are base64url there; the
   list takes them in hex.
4. `docker compose up -d` in the folder. The first start asks Let's
   Encrypt for the certificate, which takes a few seconds.
5. `curl https://relay.banda.so/healthz` answers `{"status":"ok",…}`.
6. Each machine's `relay` setting names it (ADR 0177, decision 3).

An update is a new pinned version in `compose.yaml`, tag and digest,
then `docker compose up -d` again. The digest is the image index's, for
every platform at once: `docker buildx imagetools inspect
docker.io/n0computer/iroh-relay:<tag>` prints it as `Digest:`.
Read it the day the version is raised, and check the release notes.

## What was tried

On arc, 2026-12-09, the pinned image under Podman with this config and
ports moved up (18080, 18443, 17842) and a certificate of a test CA in
place of Let's Encrypt: `/healthz` answered; a machine's stand-in went
online in 0.25 s; a client dialled it through the relay alone and read
the real door's answer; the limit held one client to 89 Mbit/s; with an
allow list, the listed machine went online and a key not listed was
refused. Let's Encrypt, the ports below 1024 and another network were
not tried: they need the VM. The same day the image by its digest,
with every capability dropped but binding low ports and a read-only
file system, answered `/healthz` on port 80 under Podman, with no TLS
configured. With TLS, as on the VM, `/healthz` answers on 443 alone:
port 80 serves Let's Encrypt's challenge and answers 404 to the rest.

On the VM, 2026-12-09: the same container under Docker, read-only with
every capability dropped but binding low ports, started and read the
certificate already in its volume; `https://relay.banda.so/healthz`
answered. A key not on the list was refused there: the client's iroh
says `The relay denied our authentication (not authorized)` and stays
offline, retrying.

Not tried: Let's Encrypt writing a renewed certificate into the volume
under these limits. The relay renews once two thirds of a
certificate's life are past, 30 days before a 90-day one ends (first
about 2027-02-07), and tries again with a backoff. A renewal that fails
is said in its log at `ERROR` as `error: …` (`docker compose logs
relay`); the certificate's end shows from anywhere with
`openssl s_client -connect <name>:443 </dev/null | openssl x509 -noout -enddate`.
