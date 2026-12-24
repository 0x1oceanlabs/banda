#!/usr/bin/env bash
# Pulls ci/Dockerfile's Ubuntu, as it is, and prints the name to run it by:
#
#   ci/ubuntu.sh [docker|podman]
#
# It comes by its digest from the first that gives it of three registries
# that hold Docker's official images: Docker Hub is the last, as it refused
# the login GitHub's runners share, and the merge queue stood.
set -euo pipefail
ubuntu=$(sed -n 's/^FROM //p' "$(dirname "$0")/Dockerfile" | head -1)
for from in public.ecr.aws/docker mirror.gcr.io docker.io; do
  image=$from/library/$ubuntu
  if "${1:-docker}" pull --quiet "$image" >/dev/null; then
    echo "$image"
    exit
  fi
done
echo "ci/ubuntu.sh: no registry gave $ubuntu" >&2
exit 1
