#!/bin/sh
# Host tests for cyore-mic (owner request 2026-12-08): the capture feeder must run only while an app
# records from the "cyore_mic" PulseAudio source, never because of the speaker bridge's own parec
# (which records cyore.monitor), and stop when the last recording stream goes. Fake pactl, arecord
# and a scratch run dir; no device, no real PCM. Run by tests/shell/run.sh.
cd "$(dirname "$0")/../.." || exit 1
M=$PWD/config/rootfs/usr/local/sbin/cyore-mic
T=$(mktemp -d)
FAIL=0
ok()  { echo "PASS $1"; }
bad() { echo "FAIL $1: got '$2' want '$3'"; FAIL=$((FAIL+1)); }
eq()  { [ "$2" = "$3" ] && ok "$1" || bad "$1" "$2" "$3"; }
sh -n "$M" && ok "syntax cyore-mic" || bad "syntax cyore-mic" error ok
[ -x "$M" ] && ok "cyore-mic is executable" || bad "cyore-mic is executable" no yes

B=$T/bin; RUN=$T/run; mkdir -p "$B" "$RUN"
mkfifo "$RUN/mic.fifo"
# PulseAudio keeps the FIFO open for reading on the tablet; stand in for it (else the writer blocks)
( exec 3<>"$RUN/mic.fifo"; cat <&3 >/dev/null ) & READER=$!
# fake pactl: sources 0 = monitor, 1 = cyore_mic; source-outputs from $T/outputs
cat > "$B/pactl" <<'P'
#!/bin/sh
case "$*" in
  "list short sources") printf '0\tcyore.monitor\tmodule-null-sink.c\n1\tcyore_mic\tmodule-pipe-source.c\n' ;;
  "list short source-outputs") cat "$T_OUT" 2>/dev/null ;;
  info) exit 0 ;;
esac
P
# fake arecord: stays alive until killed (like a running capture), logs that it ran
cat > "$B/arecord" <<'P'
#!/bin/sh
echo started >> "$T_AREC"
exec sleep 30
P
chmod +x "$B/pactl" "$B/arecord"
export T_OUT=$T/outputs T_AREC=$T/arec CYORE_MIC_RUN=$RUN CYORE_MIC_ONCE=1
run() { PATH=$B:$PATH sh "$M" "$@" 2>&1; }
alive() { p=$(cat "$RUN/mic-feed.pid" 2>/dev/null) && [ -n "$p" ] && kill -0 "$p" 2>/dev/null; }

# only the speaker bridge (source 0) records: no feeder
printf '0\t0\t7\tprotocol-native.c\n' > "$T_OUT"
run watch >/dev/null
alive && bad "speaker bridge alone starts no feeder" running idle || ok "speaker bridge alone starts no feeder"
run status >/dev/null; eq "status idle exits 1" $? 1

# an app records from cyore_mic (source 1): feeder starts and runs arecord on hw:0,1
printf '0\t0\t7\tprotocol-native.c\n3\t1\t9\tprotocol-native.c\n' > "$T_OUT"
run watch >/dev/null
alive && ok "app recording starts the feeder" || bad "app recording starts the feeder" idle running
i=0; while [ $i -lt 20 ] && [ ! -s "$T_AREC" ]; do sleep 0.1; i=$((i+1)); done
[ -s "$T_AREC" ] && ok "feeder runs arecord" || bad "feeder runs arecord" none started
run status >/dev/null; eq "status feeding exits 0" $? 0
grep -q 'arecord -q -D hw:0,1 -f S16_LE -r 44100 -c 2 -t raw -d 3600' "$M" && ok "fixed safe capture format" || bad "capture format" other "hw:0,1 S16_LE 44100 2ch"
grep -q -- '--period-size=1024 --buffer-size=8192' "$M" && ok "safe buffer sizes" || bad "buffer sizes" other "1024/8192"

# the app stops: feeder stops (and its arecord with it)
p=$(cat "$RUN/mic-feed.pid")
printf '0\t0\t7\tprotocol-native.c\n' > "$T_OUT"
run watch >/dev/null
sleep 0.3
kill -0 "$p" 2>/dev/null && bad "last stream gone stops the feeder" running stopped || ok "last stream gone stops the feeder"
pgrep -f "^sleep 30$" >/dev/null 2>&1 && pgrep -P "$p" >/dev/null 2>&1 && bad "arecord stopped with the feeder" running stopped || ok "arecord stopped with the feeder"
[ -e "$RUN/mic-feed.pid" ] && bad "pid file removed" present absent || ok "pid file removed"

# no FIFO (source not loaded): nothing starts
rm -f "$RUN/mic.fifo"
printf '3\t1\t9\tprotocol-native.c\n' > "$T_OUT"
OUT=$(run watch)
alive && bad "no fifo: no feeder" running idle || ok "no fifo: no feeder"
case $OUT in *"no $RUN/mic.fifo"*) ok "no fifo: says so" ;; *) bad "no fifo: says so" "$OUT" "no fifo" ;; esac
run bogus >/dev/null; eq "unknown subcommand refused" $? 2

# cleanup any leftover process group
p=$(cat "$RUN/mic-feed.pid" 2>/dev/null); [ -n "$p" ] && kill -TERM "$p" 2>/dev/null
kill "$READER" 2>/dev/null; pkill -P "$READER" 2>/dev/null
rm -rf "$T"
[ "$FAIL" -eq 0 ]
