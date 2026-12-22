#!/usr/bin/env bash
# The watching of one user's traffic on a machine thrown away after (#5224).
set -euo pipefail
P=/root/probe; mkdir -p $P; echo setup > $P/phase; cp probe/addon.py $P/
export DEBIAN_FRONTEND=noninteractive
apt-get -qq update >/dev/null; apt-get -qq install -y xvfb fuse3 libnss3-tools dnsmasq-base tcpdump python3-venv iptables dbus-user-session >/dev/null 2>&1
python3 -m venv $P/venv; $P/venv/bin/pip -q install mitmproxy==12.1.2
sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0   # Chromium's own sandbox, off by Ubuntu's rule else
useradd -m -s /bin/bash person; U=$(id -u person); loginctl enable-linger person
(setsid $P/venv/bin/mitmdump -q --mode transparent --listen-host 127.0.0.1 -p 8080 --set confdir=$P/ca --set stream_large_bodies=5m -s $P/addon.py > $P/mitm.log 2>&1 < /dev/null &)
for _ in $(seq 60); do [ -f $P/ca/mitmproxy-ca-cert.pem ] && break; sleep 0.5; done
cp $P/ca/mitmproxy-ca-cert.pem /usr/local/share/ca-certificates/probe.crt; update-ca-certificates >/dev/null 2>&1
sudo -u person mkdir -p /home/person/.pki/nssdb /home/person/.config/environment.d
sudo -u person certutil -d sql:/home/person/.pki/nssdb -N --empty-password
sudo -u person certutil -d sql:/home/person/.pki/nssdb -A -t C,, -n probe -i /usr/local/share/ca-certificates/probe.crt
printf 'NODE_EXTRA_CA_CERTS=/usr/local/share/ca-certificates/probe.crt\nANTHROPIC_API_KEY=made-up-key\n' | sudo -u person tee /home/person/.config/environment.d/ca.conf >/dev/null
up=$(sed -n 's/^nameserver //p' /run/systemd/resolve/resolv.conf | head -1)
(setsid dnsmasq -k -p 5353 --listen-address=127.0.0.1 --bind-interfaces --no-resolv --server=${up:-1.1.1.1} --log-queries --log-facility=$P/dns.log > /dev/null 2>&1 < /dev/null &)
me="-m owner --uid-owner $U"
iptables -t nat -A OUTPUT $me -p udp --dport 53 -j REDIRECT --to-ports 5353
iptables -t nat -A OUTPUT $me -p tcp --dport 53 -j REDIRECT --to-ports 5353
iptables -t nat -A OUTPUT $me -d 127.0.0.0/8 -j RETURN
iptables -t nat -A OUTPUT $me -p tcp -j REDIRECT --to-ports 8080
# What is no TCP is let go but counted; QUIC is refused, so it falls back to TCP.
iptables -A OUTPUT $me ! -o lo -p udp -j LOG --log-prefix "PROBE-UDP "
iptables -A OUTPUT $me ! -o lo -p udp --dport 443 -j REJECT
iptables -A OUTPUT $me ! -o lo -p icmp -j LOG --log-prefix "PROBE-ICMP "
ip6tables -A OUTPUT $me ! -o lo -j LOG --log-prefix "PROBE-V6 " || true
ip6tables -A OUTPUT $me ! -o lo -j REJECT || true
(setsid tcpdump -i any -nn -w $P/all.pcap -s 256 'not (host 127.0.0.1) and (udp or tcp[tcpflags] & tcp-syn != 0)' > /dev/null 2>&1 < /dev/null &)
# Does the watching see one request, and whose it is?
echo proof > $P/phase; sudo -u person env -i HOME=/home/person PATH=/usr/bin:/bin curl -sS -o /dev/null https://example.com/proof
grep -q example.com/proof $P/flows.jsonl && grep -q curl $P/flows.jsonl && echo "watching works"
