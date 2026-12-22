#!/usr/bin/env bash
# One run: probe/run.sh off|on|long|switches|older|fixed. off and on walk the same way with
# Sharing off and on; long leaves Banda alone past an hourly look.
set -uo pipefail
P=/root/probe; S=$1; V=0.5693.0; case $S in older|fixed) V=0.5449.0;; esac; here=$(cd "$(dirname "$0")" && pwd)
phase() { echo "$1" > $P/phase; echo "[$(date +%T)] $1"; }
person() { bash $here/person.sh "$@"; }
drive() { node $here/drive.mjs "$@" >> $P/drive.log 2>&1 || echo "a step of the window failed: $1"; }
call() { person .local/bin/banda call "$@" 2>&1 | tee -a $P/calls.log; }
id() { grep -oE "\"$1\":\"[^\"]+\"" | head -1 | cut -d'"' -f4; }
curl -sSfL -o /home/person/banda.AppImage https://github.com/0x1oceanlabs/banda/releases/download/v$V/banda-$V-x86_64.AppImage
sha256sum /home/person/banda.AppImage > $P/sha256; chown person /home/person/banda.AppImage; chmod +x /home/person/banda.AppImage
(cd $here && npm i --silent --no-save playwright-core@1.56.1 >/dev/null 2>&1)
ls -la /home/person /home/person/.config > $P/home.txt; chown -R person: /home/person
(person Xvfb :99 -screen 0 1440x1000x24 > $P/xvfb.log 2>&1 < /dev/null &); sleep 2

if [ "$S" = switches ]; then   # the fetches turned off before the first start
  person mkdir -p .config/banda; echo 'updates = "off"' | person tee .config/banda/machine.toml >/dev/null; echo 'blocker = false' | person tee .config/banda/browser.toml >/dev/null
fi
phase 1-first-launch
app=./banda.AppImage
if [ "$S" = fixed ]; then   # the same Stable, its window with this fix put in
  bash $here/patch-app.sh /home/person/banda.AppImage /home/person/fixed > $P/patch.log 2>&1; tail -3 $P/patch.log; chown -R person: /home/person/fixed
  app="env APPIMAGE=/home/person/banda.AppImage /home/person/fixed/squashfs-root/AppRun"
fi
(person $app --remote-debugging-port=9222 > $P/banda.log 2>&1 < /dev/null &)
for _ in $(seq 90); do curl -s -o /dev/null http://127.0.0.1:9222/json/version && break; sleep 1; done
sleep 25; drive shot=1-first
phase 2-idle
if [ "$S" = long ]; then sleep 4200; drive shot=2-idle; phase end; exit 0; fi
if [ "$S" = older ] || [ "$S" = fixed ]; then sleep 420; drive shot=2-idle; ls -la /home/person/.config/Banda* /home/person/.config/banda* > $P/kept.txt 2>&1; phase end; exit 0; fi   # one release behind: the update found and taken
if [ "$S" = switches ]; then sleep 150; drive shot=2-idle; phase end; exit 0; fi
sleep 80

phase 3-project
person mkdir -p MARKPROJECT; echo "MARKCONTENT lives here" | person tee MARKPROJECT/MARKFILE.txt >/dev/null
(cd /; person git -C MARKPROJECT init -q; person git -C MARKPROJECT -c user.name=MARKNAME -c user.email=markmail@example.com add -A; person git -C MARKPROJECT -c user.name=MARKNAME -c user.email=markmail@example.com commit -qm MARKCOMMIT)
project=$(call projects.add '{"folder":"/home/person/MARKPROJECT","trusted":true}' | id id); sleep 6; drive shot=3-question
if [ "$S" = on ]; then drive 'click=role=checkbox >> nth=0' 'click=role=checkbox >> nth=1' shot=3-ticked; fi
drive 'click=role=button[name="Continue"]' sleep=3 shot=3-answered
person cat .config/banda/sharing.toml > $P/sharing.toml 2>&1; sleep 10

phase 4-install-agents   # each vendor's own line, as Banda's Set up runs it
person bash -c 'curl -fsSL https://claude.ai/install.sh | bash' > $P/claude-install.log 2>&1
person bash -c 'curl -fsSL https://chatgpt.com/codex/install.sh | sh' > $P/codex-install.log 2>&1
person bash -c 'echo made-up-key | codex login --with-api-key' > $P/codex-login.log 2>&1
person bash -c 'claude --version; codex --version' > $P/agents.txt 2>&1
# Claude Code takes the made-up key by its own setting.
person mkdir -p .claude; echo '{"apiKeyHelper":"echo made-up-key"}' | person tee .claude/settings.json >/dev/null
phase 5-agents-found; sleep 45; call harnesses.list '{}' > /dev/null; drive shot=5-found

phase 6-task-claude
task=$(call agents.send '{"harness":"claude","text":"MARKPROMPT: say what MARKFILE.txt holds"}' --project "$project" | id task)
sleep 75; drive shot=6-task
phase 7-switch-codex
call agents.switch "{\"thread\":\"$task\",\"harness\":\"codex\"}" --project "$project" > /dev/null
call agents.send "{\"thread\":\"$task\",\"text\":\"MARKSECOND: go on\"}" --project "$project" > /dev/null
sleep 75; drive shot=7-switched

phase 8-remote
IV=1.7.0; mkdir -p $P/relay; curl -sSfL https://github.com/n0-computer/iroh/releases/download/v$IV/iroh-relay-v$IV-x86_64-unknown-linux-gnu.tar.gz | tar xz -C $P/relay
(setsid $(find $P/relay -name iroh-relay -type f) --dev > $P/relay.log 2>&1 < /dev/null &)
T=/home/person/far; person mkdir -p $T/config $T/root $T/data $T/state $T/cache $T/home; echo 'relay = "http://127.0.0.1:3340"' | person tee $T/config/machine.toml >/dev/null
B=$(ls -d /home/person/.local/share/banda/engine/*/banda | tail -1)
FAR="HOME=$T/home BANDA_CONFIG=$T/config BANDA_ROOT=$T/root BANDA_DATA=$T/data BANDA_STATE=$T/state BANDA_CACHE=$T/cache BANDA_KEYRING=off"
(person env $FAR sh -c "tail -f /dev/null | $B serve --with-parent" > $P/far.log 2>&1 < /dev/null &); sleep 12
far=$(person env $FAR $B call network.invite '{}' | tee -a $P/calls.log | id id); sleep 2
link=$(person env $FAR $B call network.invitation "{\"id\":\"$far\"}" | tee -a $P/calls.log | grep -oE 'http[^"]+' | head -1)
drive 'click=role=button[name="Settings"]' 'click=role=button[name="Machines"]' sleep=1 shot=8-machines "fill=role=textbox[name=\"Address of the machine to add\"]|$link" 'click=role=button[name="Connect"]' sleep=12 shot=8-joined
sleep 60; drive shot=8-after press=Escape

phase 9-browser
person .local/bin/banda act browser.open --args '{"address":"https://example.com/MARKPAGE"}' 2>&1 | tee -a $P/calls.log >/dev/null; sleep 15; drive shot=9-browser; sleep 20
phase 10-crash
pkill -KILL -u person -f 'type=renderer'; sleep 45; drive shot=10-crash
call problems.list '{}' > /dev/null; call sharing.state '{}' > /dev/null
phase 11-next-day
timedatectl set-ntp false 2>/dev/null; date -s "tomorrow 00:02" >/dev/null; sleep 5
call agents.send "{\"thread\":\"$task\",\"text\":\"MARKTHIRD: go on\"}" --project "$project" > /dev/null; sleep 40
date -s "tomorrow 00:05" >/dev/null; sleep 5
# A Problem heard makes the running engine look at the day before (#5224).
pkill -KILL -u person -f 'type=renderer'; sleep 45; call sharing.state '{}' > /dev/null
phase 12-new-start; person .local/bin/banda stop >> $P/calls.log 2>&1; sleep 5; pkill -u person -f remote-debugging; sleep 4
(person ./banda.AppImage --remote-debugging-port=9222 > $P/banda2.log 2>&1 < /dev/null &)
sleep 100; drive shot=11-day
call problems.list '{}' > /dev/null; call sharing.state '{}' > /dev/null
ps -u person -o pid,ppid,args --width 260 > $P/ps.txt; cp -r /home/person/.config/banda $P/config 2>/dev/null
phase end
