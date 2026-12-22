#!/usr/bin/env bash
# The record leaves this machine sealed: a public repository's logs and
# artifacts are public. Only counts are printed.
P=/root/probe; cd $P; journalctl -k --no-pager | grep PROBE- > kernel.log; journalctl --no-pager _UID=$(id -u person) > person.log 2>/dev/null
cp /home/person/.local/state/banda/logs/*.log . 2>/dev/null
wc -l flows.jsonl dns.log kernel.log
tar cz --exclude=venv --exclude=ca . > /tmp/out.tgz; mkdir -p /tmp/sealed; openssl rand -hex 32 > /tmp/k
openssl enc -aes-256-cbc -pbkdf2 -in /tmp/out.tgz -out /tmp/sealed/out.enc -pass file:/tmp/k
openssl pkeyutl -encrypt -pubin -inkey "$1" -pkeyopt rsa_padding_mode:oaep -in /tmp/k -out /tmp/sealed/k.enc; chmod -R a+r /tmp/sealed; ls -la /tmp/sealed
