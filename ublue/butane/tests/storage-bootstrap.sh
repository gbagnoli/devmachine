#!/usr/bin/env bash
set -euo pipefail
source_dir="$(realpath "$(dirname "${BASH_SOURCE[0]}")/..")"
tmp="$(mktemp -d)"
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/bin"
yq -r '.storage.files[] | select(.path == "/var/usrlocal/bin/skillet-data-top") | .contents.inline' \
  "$source_dir/includes/data-storage.bu" > "$tmp/top.sh"
cat > "$tmp/bin/findmnt" <<'MOCK'
#!/usr/bin/env bash
case "$*" in *FSTYPE*) echo btrfs ;; *UUID*) echo fixture-uuid ;; *) exit 2 ;; esac
MOCK
cat > "$tmp/bin/blkid" <<'MOCK'
#!/usr/bin/env bash
echo fixture-uuid
MOCK
cat > "$tmp/bin/mount" <<'MOCK'
#!/usr/bin/env bash
path="${!#}"
case "$CASE_MODE" in
  fresh) ;;
  plain-data) mkdir "$path/data" ;;
  *) mkdir "$path/data"; touch "$path/data/.subvolume"
     case "$CASE_MODE" in
       existing-both) mkdir "$path/data/containers"; touch "$path/data/containers/.subvolume" ;;
       plain-containers) mkdir "$path/data/containers" ;;
     esac ;;
esac
MOCK
cat > "$tmp/bin/btrfs" <<'MOCK'
#!/usr/bin/env bash
[[ "$1" == subvolume ]] || exit 2
case "$2" in
  show) [[ -f "$3/.subvolume" ]] ;;
  create) mkdir "$3"; touch "$3/.subvolume"; basename "$3" >> "$CASE_LOG" ;;
  *) exit 2 ;;
esac
MOCK
cat > "$tmp/bin/mountpoint" <<'MOCK'
#!/usr/bin/env bash
exit 0
MOCK
cat > "$tmp/bin/umount" <<'MOCK'
#!/usr/bin/env bash
[[ "$1" == "$CASE_DIR"/mount.* ]] || exit 2
rm -rf -- "$1/data"
MOCK
chmod +x "$tmp/bin/"*
check() {
  local mode="$1" expected="$2" expected_exit="$3" status=0
  local directory="$tmp/$mode"
  mkdir "$directory"
  sed "s@/run/skillet-data-top.XXXXXX@$directory/mount.XXXXXX@g" "$tmp/top.sh" > "$directory/run.sh"
  CASE_MODE="$mode" CASE_DIR="$directory" CASE_LOG="$directory/created" PATH="$tmp/bin:$PATH" \
    bash "$directory/run.sh" > "$directory/output" 2>&1 || status=$?
  [[ "$status" == "$expected_exit" && "$(cat "$directory/created" 2>/dev/null || true)" == "$expected" ]] || {
    cat "$directory/output" >&2; echo "FAIL $mode" >&2; exit 1;
  }
  echo "PASS $mode"
}
check fresh $'data\ncontainers' 0
check existing-data containers 0
check existing-both '' 0
check plain-data '' 1
check plain-containers '' 1
yq -e '.systemd.units[] | select(.name == "ucore-bootstrap.service") | .dropins[] | .contents | contains("Requires=var-lib-data.mount")' \
  "$source_dir/includes/data-storage.bu" >/dev/null

mirror="$source_dir/includes/mirrored-data.bu"
yq -r '.storage.files[] | select(.path == "/var/usrlocal/bin/skillet-mirror-select") | .contents.inline' "$mirror" > "$tmp/mirror.sh"
cat > "$tmp/bin/findmnt" <<'MOCK'
#!/usr/bin/env bash
echo 'btrfs skillet-data /'
MOCK
cat > "$tmp/bin/mountpoint" <<'MOCK'
#!/usr/bin/env bash
[[ "$CASE_MODE" == already-mounted ]]
MOCK
cat > "$tmp/bin/restorecon" <<'MOCK'
#!/usr/bin/env bash
exit 0
MOCK
cat > "$tmp/bin/cp" <<'MOCK'
#!/usr/bin/env bash
[[ "$CASE_MODE" != interrupted ]] || exit 1
# The fixture has no SELinux labels. Exercise file and mode preservation.
shift 2
exec /usr/bin/cp -a "$@"
MOCK
chmod +x "$tmp/bin/"*
mirror_case() {
  local mode="$1" directory="$2"
  sed -e "s@/var/lib/data@$directory/data@g" -e "s@/var/home@$directory/original@g" \
    "$tmp/mirror.sh" > "$directory/run.sh"
  CASE_MODE="$mode" CASE_LOG="$directory/created" PATH="$tmp/bin:$PATH" \
    bash "$directory/run.sh" prepare-home
}
directory="$tmp/mirror"
mkdir -p "$directory/data" "$directory/original/core/.ssh"
printf 'bootstrap-key\n' > "$directory/original/core/.ssh/authorized_keys"
chmod 0600 "$directory/original/core/.ssh/authorized_keys"
if mirror_case already-mounted "$directory"; then exit 1; fi
if mirror_case interrupted "$directory"; then exit 1; fi
[[ -d "$directory/data/.skillet-home-bootstrap" && ! -e "$directory/data/home" ]]
mirror_case retry "$directory"
key="$directory/data/home/core/.ssh/authorized_keys"
[[ "$(cat "$key")" == bootstrap-key && "$(stat -c %a "$key")" == 600 ]]
printf 'changed-key\n' > "$key"
mirror_case repeat "$directory"
[[ "$(cat "$key")" == changed-key ]]
mkdir -p "$tmp/plain/data/home"
if mirror_case plain "$tmp/plain"; then exit 1; fi
yq -e '.systemd.units[] | select(.name == "var-home.mount") | .contents | (contains("RequiredBy=local-fs.target") and contains("After=var-lib-data.mount skillet-home-prepare.service"))' "$mirror" >/dev/null
echo 'PASS mirrored home bootstrap'
