#!/usr/bin/env bash
# One run: probe/run.sh off|on
set -uo pipefail
P=/root/probe; S=$1; V=0.5693.0; here=$(cd "$(dirname "$0")" && pwd)
phase() { echo "$1" > $P/phase; echo "[$(date +%T)] $1"; }
person() { bash $here/person.sh "$@"; }
curl -sSfL -o /home/person/banda.AppImage https://github.com/0x1oceanlabs/banda/releases/download/v$V/banda-$V-x86_64.AppImage
sha256sum /home/person/banda.AppImage > $P/sha256; chown person /home/person/banda.AppImage; chmod +x /home/person/banda.AppImage
(cd $here && npm i --silent --no-save playwright-core@1.56.1 >/dev/null 2>&1)
(person Xvfb :99 -screen 0 1440x1000x24 > $P/xvfb.log 2>&1 < /dev/null &); sleep 2
phase first-launch
(person ./banda.AppImage --remote-debugging-port=9222 > $P/banda.log 2>&1 < /dev/null &)
for _ in $(seq 90); do curl -s -o /dev/null http://127.0.0.1:9222/json/version && break; sleep 1; done
sleep 8; node $here/drive.mjs shot=1-first
if [ "$S" = on ]; then node $here/drive.mjs 'click=role=checkbox >> nth=0' 'click=role=checkbox >> nth=1' shot=2-ticked; fi
node $here/drive.mjs 'click=role=button[name="Continue"]' sleep=3 shot=3-answered; echo "drove: $?"
person cat .config/banda/sharing.toml > $P/sharing.toml 2>&1
phase idle; sleep ${IDLE:-420}
node $here/drive.mjs shot=4-idle
person ps -u person -o pid,ppid,args --width 260 > $P/ps.txt; ls -R /home/person/.config/banda /home/person/.local/share/banda 2>/dev/null | head -200 > $P/files.txt
phase end
