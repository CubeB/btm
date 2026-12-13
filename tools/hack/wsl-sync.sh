#!/bin/bash
# Mirror the Windows working tree /mnt/c/BTM into ~/btm-play (CR-stripped text files). Run inside WSL.
set -e
SRC=/mnt/c/BTM
RAW=$HOME/.btm-raw
DST=$HOME/btm-play
mkdir -p "$RAW" "$DST"
EX=(--exclude=.git --exclude=target/ --exclude='/target*' --exclude='*.wasm' --exclude=linuxhost/shots)
# Stage 1: exact copy (quick-check on size+mtime keeps repeat runs fast); log changed/deleted files.
rsync -rlt --delete "${EX[@]}" --out-format='%i %n' "$SRC/" "$RAW/" > /tmp/btm-sync.$$ || [ $? = 24 ]
# Stage 2: binary/other files straight through, text files only when stage 1 changed them.
TXT='\.(sh|py|toml|rs|json|csv|md|lock)$'
rsync -rlt --delete "${EX[@]}" --exclude=/modules --exclude='*.sh' --exclude='*.py' --exclude='*.toml' --exclude='*.rs' \
  --exclude='*.json' --exclude='*.csv' --exclude='*.md' --exclude='*.lock' "$RAW/" "$DST/"
while read -r flags name; do
  case "$flags" in
    '*deleting') rm -f "$DST/$name" ;;
    *) echo "$name" | grep -Eq "$TXT" && [ -f "$RAW/$name" ] && {
         mkdir -p "$DST/$(dirname "$name")"
         sed 's/\r$//' "$RAW/$name" > "$DST/$name.tmp" && touch -r "$RAW/$name" "$DST/$name.tmp" && mv "$DST/$name.tmp" "$DST/$name"
         case "$name" in *.sh) chmod +x "$DST/$name" ;; esac
       } ;;
  esac
done < /tmp/btm-sync.$$ || true
# text files deleted from RAW are handled above; remove stale text files not present in RAW
(cd "$DST" && find . \( -name target -o -name .git -o -path ./linuxhost/shots \) -prune -o -type f -regextype posix-extended -regex ".*$TXT" -print) | while read -r f; do
  [ -e "$RAW/$f" ] || rm -f "$DST/$f"
done
rm -f /tmp/btm-sync.$$
