#!/bin/sh
# Host tests for cyore-audio's "jack" subcommand (owner request 2026-11-12, change
# headphone-mic-jack): a fake amixer on PATH records every call and lists only some controls. The
# script must flip only switches that exist, never guess a control, and never run a PCM tool
# (speaker-test/raw hw:0,x hang the legacy driver). Run by tests/shell/run.sh.
cd "$(dirname "$0")/../.." || exit 1
S=$PWD/config/rootfs/usr/local/sbin
A=$S/cyore-audio
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
FAIL=0
ok()  { echo "PASS $1"; }
bad() { echo "FAIL $1: got '$2' want '$3'"; FAIL=$((FAIL+1)); }
eq()  { [ "$2" = "$3" ] && ok "$1" || bad "$1" "$2" "$3"; }

sh -n "$A" && ok "syntax cyore-audio" || bad "syntax cyore-audio" error ok
[ -x "$A" ] && ok "cyore-audio is executable" || bad "cyore-audio is executable" no yes

B=$T/bin; R=$T/root
mkdir -p "$B" "$R/dev/snd"
: > "$R/dev/snd/controlC0"
export CYORE_AUDIO_ROOT=$R
# the fake card has every control cyore-audio names, except Headset_PGAL_GAIN (not on every
# board): a missing control must be skipped, never guessed.
cat > "$B/amixer" <<'EOF'
#!/bin/sh
echo "amixer $*" >> "$T_CALLS"
case "$3" in
  controls)
    for n in Speaker_Amp_Switch Ext_Speaker_Amp_Switch Audio_Amp_L_Switch Audio_Amp_R_Switch \
             Lineout_PGAL_GAIN Lineout_PGAR_GAIN Headset_Speaker_Amp_Switch Headset_PGAR_GAIN \
             Audio_ADC_1_Switch Audio_ADC_2_Switch Audio_Preamp1_Switch Audio_Preamp2_Switch \
             Audio_MIC1_Mode_Select Audio_MIC2_Mode_Select Audio_MicSource1_Setting; do
      echo "numid=1,iface=MIXER,name='$n'"
    done ;;
  -s)
    while IFS= read -r line; do
      echo "amixer -c 0 $line" >> "$T_CALLS"
    done ;;
esac
exit 0
EOF
chmod +x "$B/amixer"
for t in aplay arecord speaker-test; do
  printf '#!/bin/sh\necho %s >> "$T_BAD"\n' "$t" > "$B/$t"; chmod +x "$B/$t"
done
export T_CALLS=$T/calls T_BAD=$T/bad
run() { : > "$T_CALLS"; PATH=$B:$PATH sh "$A" "$@" 2>&1; }

# --- default (no args): speaker + headset path on
OUT=$(run)
echo "$OUT" | grep -q 'speaker on' && ok "default: speaker on" || bad "default: speaker on" "$OUT" "speaker on"
grep -q "name=Speaker_Amp_Switch On" "$T_CALLS" && ok "default: speaker amp on" || bad "default: speaker amp on" "$(cat "$T_CALLS")" set

# --- jack headphone + headset mic: speaker off, headset amp on, ADC1 + preamp1 IN_ADC2, mic source ADC2
OUT=$(run jack headphone headset)
echo "$OUT" | grep -q 'Speaker_Amp_Switch = Off' && ok "headphone: speaker off" || bad "headphone: speaker off" "$OUT" Off
echo "$OUT" | grep -q 'Audio_Amp_L_Switch = On' && ok "headphone: headset L amp on" || bad "headphone: headset L amp on" "$OUT" On
echo "$OUT" | grep -q 'Audio_Amp_R_Switch = On' && ok "headphone: headset R amp on" || bad "headphone: headset R amp on" "$OUT" On
# bug fixed 2026-11-27 (owner report, plug/unplug: "i don't get any sound"): Headset_Speaker_Amp_Switch
# is the whole headphone analog amp power-up (Headset_Speaker_Amp_Change() in the vendor driver);
# this case used to set it Off, so headphones were never actually powered.
eq "headphone: headset amp bounces Off then On" "$(echo "$OUT" | grep -E '^cyore-audio: Headset_Speaker_Amp_Switch' | tr '\n' '|')" "cyore-audio: Headset_Speaker_Amp_Switch = Off|cyore-audio: Headset_Speaker_Amp_Switch = On|"
grep -q "name=Headset_Speaker_Amp_Switch On" "$T_CALLS" && ok "headphone: headset amp cset ends on" || bad "headphone: headset amp cset ends on" "$(cat "$T_CALLS")" set
echo "$OUT" | grep -q 'no control Headset_PGAL_GAIN (skipped)' && ok "headphone: missing control skipped, not guessed" || bad "headphone: missing control skipped" "$OUT" skipped
! grep -q "name=Headset_PGAL_GAIN" "$T_CALLS" && ok "headphone: never csets a control that does not exist" || bad "headphone: never csets a missing control" set skipped
# mic path (fixed 2026-12-08, from the vendor driver's TurnOnADcPowerACC() and the tablet's own
# /vendor/etc/audio_device.xml builtin_Mic_DualMic / headset_mic_input paths, not from this
# script): both ADCs Off, modes + source (read only at power-on), ADCs On, then the preamps
# (IN_ADC1 = AIN0 main mic, IN_ADC2 = AIN1 headset, IN_ADC3 = AIN2 second mic).
mic_seq() { echo "$1" | grep -E '^cyore-audio: Audio_(ADC_[12]_Switch|Preamp[12]_Switch|MIC[12]_Mode_Select|MicSource1_Setting)' | sed 's/^cyore-audio: //' | tr '\n' '|'; }
eq "headset mic: driver order" "$(mic_seq "$OUT")" "Audio_ADC_1_Switch = Off|Audio_ADC_2_Switch = Off|Audio_MIC1_Mode_Select = ACCMODE|Audio_MIC2_Mode_Select = ACCMODE|Audio_MicSource1_Setting = ADC2|Audio_ADC_1_Switch = On|Audio_ADC_2_Switch = On|Audio_Preamp1_Switch = IN_ADC2|Audio_Preamp2_Switch = IN_ADC2|"
echo "$OUT" | grep -q 'jack route=headphone mic=headset' && ok "headphone+headset: summary line" || bad "summary line" "$OUT" "route=headphone mic=headset"

# --- jack speaker + builtin mic: back to normal
OUT=$(run jack speaker builtin)
# bug fixed 2026-11-26 (owner report: "sound issue was not solved"): Audio_Amp_L/R_Switch is the
# master playback-enable (GetDLStatus() in the vendor driver); leaving it Off here silenced the
# speaker on every cyore-core start with no headphones plugged in. It must bounce Off then On,
# same as the other amps below, and end up On.
eq "speaker: L amp bounces Off then On" "$(echo "$OUT" | grep -E '^cyore-audio: Audio_Amp_L_Switch' | tr '\n' '|')" "cyore-audio: Audio_Amp_L_Switch = Off|cyore-audio: Audio_Amp_L_Switch = On|"
eq "speaker: R amp bounces Off then On" "$(echo "$OUT" | grep -E '^cyore-audio: Audio_Amp_R_Switch' | tr '\n' '|')" "cyore-audio: Audio_Amp_R_Switch = Off|cyore-audio: Audio_Amp_R_Switch = On|"
grep -q "name=Audio_Amp_L_Switch On" "$T_CALLS" && ok "speaker: L amp cset ends on" || bad "speaker: L amp cset ends on" "$(cat "$T_CALLS")" set
grep -q "name=Audio_Amp_R_Switch On" "$T_CALLS" && ok "speaker: R amp cset ends on" || bad "speaker: R amp cset ends on" "$(cat "$T_CALLS")" set
echo "$OUT" | grep -q 'Speaker_Amp_Switch = On' && ok "speaker: speaker amp on" || bad "speaker: speaker amp on" "$OUT" On
echo "$OUT" | grep -q 'Ext_Speaker_Amp_Switch = On' && ok "speaker: ext speaker amp on" || bad "speaker: ext speaker amp on" "$OUT" On
eq "speaker: amps bounce Off then On (DAC power is applied on a change, as at boot)" "$(echo "$OUT" | grep -E '^cyore-audio: (Ext_)?Speaker_Amp_Switch' | tr '\n' '|')" "cyore-audio: Speaker_Amp_Switch = Off|cyore-audio: Speaker_Amp_Switch = On|cyore-audio: Ext_Speaker_Amp_Switch = Off|cyore-audio: Ext_Speaker_Amp_Switch = On|"
eq "builtin mic: driver order" "$(mic_seq "$OUT")" "Audio_ADC_1_Switch = Off|Audio_ADC_2_Switch = Off|Audio_MIC1_Mode_Select = ACCMODE|Audio_MIC2_Mode_Select = ACCMODE|Audio_MicSource1_Setting = ADC1|Audio_ADC_1_Switch = On|Audio_ADC_2_Switch = On|Audio_Preamp1_Switch = IN_ADC1|Audio_Preamp2_Switch = IN_ADC3|"

# --- bad args
run jack loudspeaker builtin > "$T/o"; rc=$?
eq "bad route is refused" "$rc" 2
run jack headphone loudspeaker > "$T/o"; rc=$?
eq "bad mic is refused" "$rc" 2
run badcmd > "$T/o"; rc=$?
eq "unknown subcommand is refused" "$rc" 2

# --- no sound card: nothing is run, exit 0
rm "$R/dev/snd/controlC0"
OUT=$(run jack headphone headset); rc=$?
eq "no card: exit 0" "$rc" 0
echo "$OUT" | grep -q 'no sound card' && ok "no card: says so" || bad "no card: says so" "$OUT" "no sound card"
[ ! -s "$T_CALLS" ] && ok "no card: amixer never called" || bad "no card: amixer never called" called none

# --- never a PCM tool, never a raw hw:0,x device
[ ! -e "$T_BAD" ] && ok "no PCM tool is ever run" || bad "no PCM tool is ever run" "$(cat "$T_BAD")" none
! sed 's/#.*$//' "$A" | grep -q -E 'aplay|arecord|speaker-test|hw:0' && ok "script has no PCM commands" || bad "script has no PCM commands" present absent

exit $FAIL
