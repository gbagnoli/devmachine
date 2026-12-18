#!/usr/bin/env bash
# Run interactively on the selected Skillet host after applying Dreeve.
set -euo pipefail

slot="${1:-primary}"
case "$slot" in
    primary|secondary) ;;
    *) printf 'Usage: %s [primary|secondary]\n' "$0" >&2; exit 2 ;;
esac
if [[ ! -t 0 ]]; then
    printf 'Run this script in an interactive terminal.\n' >&2
    exit 1
fi
sudo -v

root="/var/lib/data/dreeve/$slot"
tokens="$root/garmin-tokens"
unit="dreeve-$slot-garmin.service"
web="dreeve-$slot"
image='ghcr.io/dreeveapp/dreeve-garmin-connector@sha256:d0da6b23995e48ccf9efaeeb22b6591f4ab7f870e75f756cd26037037dabf9e6'

# Existing application state supplies the actual selected storage identity.
sudo test -d "$tokens"
sudo test ! -L "$tokens"
uid=$(sudo stat -c %u "$tokens")
gid=$(sudo stat -c %g "$tokens")
if [[ "$uid" = 0 || "$gid" = 0 ]]; then
    printf 'Apply the Dreeve account before enrolling Garmin.\n' >&2
    exit 1
fi
sudo podman container exists "$web"
if sudo systemctl is-active --quiet "$unit"; then
    printf 'Stop %s before re-enrolling. Its sync ledger will be reused.\n' "$unit" >&2
    exit 1
fi

read -r -p 'Garmin email (same as KeePass Username): ' garmin_email
if [[ ! "$garmin_email" =~ ^[^[:space:]@]+@[^[:space:]@]+$ ]]; then
    printf 'Enter a complete email address.\n' >&2
    exit 1
fi
read -r -s -p 'Garmin password: ' garmin_password
printf '\n'
if [[ -z "$garmin_password" ]]; then
    printf 'A password is required for enrollment.\n' >&2
    exit 1
fi

email_secret="dreeve-enroll-email-$(cat /proc/sys/kernel/random/uuid)"
password_secret="dreeve-enroll-password-$(cat /proc/sys/kernel/random/uuid)"
cleanup() {
    unset garmin_password
    sudo podman secret rm "$email_secret" "$password_secret" >/dev/null 2>&1 || true
}
trap cleanup EXIT
printf '%s' "$garmin_email" |
    sudo podman secret create "$email_secret" - >/dev/null
printf '%s' "$garmin_password" |
    sudo podman secret create "$password_secret" - >/dev/null
unset garmin_password

sudo podman run --rm -it     --secret "$email_secret,target=garmin-email"     --secret "$password_secret,target=garmin-password"     -e GARMIN_EMAIL_FILE=/run/secrets/garmin-email     -e GARMIN_PASSWORD_FILE=/run/secrets/garmin-password     -e "PUID=$uid" -e "PGID=$gid"     -v "$tokens:/tokens:Z"     "$image" login

# Publish the receipt only after the connector confirms successful login.
receipt=$(sudo mktemp "$tokens/.skillet-enrolled.XXXXXXXX")
trap 'sudo rm -f -- "$receipt"; cleanup' EXIT
printf '%s' "$garmin_email" | sudo tee "$receipt" >/dev/null
sudo chmod 600 "$receipt"
sudo chown root:root "$receipt"
sudo mv -T -- "$receipt" "$tokens/skillet-enrolled"
printf 'Garmin enrollment saved. Reapply this host from your workstation to start sync.\n'
