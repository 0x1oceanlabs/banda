#!/usr/bin/env bash
# Runs a command as the test's user, with nothing of the runner's environment.
U=$(id -u person); cd /home/person
exec sudo -u person env -i HOME=/home/person USER=person LOGNAME=person SHELL=/bin/bash PATH=/home/person/.local/bin:/usr/local/bin:/usr/bin:/bin \
  LANG=de_DE.UTF-8 XDG_RUNTIME_DIR=/run/user/$U DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$U/bus DISPLAY=:99 \
  ANTHROPIC_API_KEY=made-up-key NODE_EXTRA_CA_CERTS=/usr/local/share/ca-certificates/probe.crt "$@"
