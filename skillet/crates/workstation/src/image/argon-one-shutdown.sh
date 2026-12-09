#!/bin/sh
# systemd invokes this hook after services stop and filesystems are quiesced.
exec /usr/bin/skillet-roberto argon-power shutdown --host roberto "$1"
