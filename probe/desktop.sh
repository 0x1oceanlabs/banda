#!/usr/bin/env bash
# The first launch and an idle while on macOS and Windows: probe/desktop.sh mac|win <out>
set -uo pipefail
S=$1; export PROBE=$2; V=0.5693.0; here=$(cd "$(dirname "$0")" && pwd); P=$PROBE; mkdir -p "$P"
phase() { echo "$1" > "$P/phase"; echo "[$(date +%T)] $1"; }
phase setup
python3 -m venv "$P/venv" 2>/dev/null || python -m venv "$P/venv"; BIN="$P/venv/bin"; [ -d "$BIN" ] || BIN="$P/venv/Scripts"
"$BIN/python" -m pip -q install mitmproxy==12.1.2 psutil 2>&1 | tail -1
(cd "$here" && npm i --silent --no-save playwright-core@1.56.1 >/dev/null 2>&1)
if [ "$S" = mac ]; then
  "$BIN/mitmdump" -q --set confdir="$P/ca" -p 0 --set server=false > /dev/null 2>&1 & sleep 6; kill $! 2>/dev/null
  sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$P/ca/mitmproxy-ca-cert.pem"
  brew install --cask 0x1oceanlabs/banda/banda > "$P/brew.log" 2>&1; ls /Applications > "$P/apps.txt"
  sudo sh -c "PROBE='$P' '$BIN/mitmdump' -q --set confdir='$P/ca' --listen-host 127.0.0.1 -p 8080 --set stream_large_bodies=5m -s '$here/addon.py' > '$P/mitm.log' 2>&1 &"
  sudo tcpdump -i any -nn -s 700 -w "$P/all.pcap" 'udp port 53 or udp port 443 or (tcp[tcpflags] & tcp-syn != 0) or (tcp dst port 443 and greater 200 and less 800)' > /dev/null 2>&1 &
  sleep 5; net=$(networksetup -listallnetworkservices | sed -n 2p); echo "$net" > "$P/net.txt"
  sudo networksetup -setwebproxy "$net" 127.0.0.1 8080; sudo networksetup -setsecurewebproxy "$net" 127.0.0.1 8080; sudo networksetup -setproxybypassdomains "$net" localhost 127.0.0.1
  phase proof; curl -s -o /dev/null -x http://127.0.0.1:8080 https://example.com/proof
  phase 1-first-launch
  (env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" TMPDIR="$TMPDIR" PATH=/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin LANG=de_DE.UTF-8 \
    /Applications/Banda.app/Contents/MacOS/Banda --remote-debugging-port=9222 > "$P/banda.log" 2>&1 < /dev/null &)
else
  W=$(cygpath -w "$P"); curl -sSfL -o "$P/banda.exe" https://github.com/0x1oceanlabs/banda/releases/download/v$V/banda-$V-x64.exe
  (PROBE="$W" "$BIN/mitmdump" -q --set confdir="$W\\ca" --mode local --set stream_large_bodies=5m -s "$(cygpath -w "$here/addon.py")" > "$P/mitm.log" 2>&1 &)
  sleep 12; certutil -addstore -f Root "$W\\ca\\mitmproxy-ca-cert.cer" > "$P/cert.txt" 2>&1
  phase proof; curl -s -o /dev/null https://example.com/proof
  phase 0-install; "$P/banda.exe" /S > "$P/install.log" 2>&1; sleep 5
  ls "$LOCALAPPDATA/Programs" > "$P/apps.txt" 2>&1; exe=$(find "$LOCALAPPDATA/Programs" -maxdepth 3 -iname 'Banda.exe' | head -1); echo "$exe" >> "$P/apps.txt"
  phase 1-first-launch
  (env -u GITHUB_TOKEN "$exe" --remote-debugging-port=9222 > "$P/banda.log" 2>&1 < /dev/null &)
fi
for _ in $(seq 60); do curl -s --noproxy '*' -o /dev/null http://127.0.0.1:9222/json/version && break; sleep 1; done
sleep 25; node "$here/drive.mjs" shot=1-first > "$P/drive.log" 2>&1 || echo "no picture"
phase 2-idle; sleep 180; node "$here/drive.mjs" shot=2-idle >> "$P/drive.log" 2>&1
phase end; wc -l "$P/flows.jsonl"; grep -c example.com/proof "$P/flows.jsonl"
if [ "$S" = mac ]; then ps axo pid,ppid,args | grep -i banda | cut -c1-260 > "$P/ps.txt"; else tasklist > "$P/ps.txt"; taskkill //F //IM mitmdump.exe > /dev/null 2>&1; taskkill //F //IM python.exe > /dev/null 2>&1; sleep 3; fi
mkdir -p "$P/sealed"; cd "$P"; tar czf out.tgz --exclude=venv --exclude=ca --exclude=banda.exe --exclude=sealed --exclude=out.tgz . 2>/dev/null
openssl rand -hex 32 > k; openssl enc -aes-256-cbc -pbkdf2 -in out.tgz -out sealed/out.enc -pass file:k
openssl pkeyutl -encrypt -pubin -inkey "$here/key.pub" -pkeyopt rsa_padding_mode:oaep -in k -out sealed/k.enc; ls -la sealed; rm -f k
exit 0
