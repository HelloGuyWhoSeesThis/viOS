#!/bin/sh
# M1 gate, phone variant (docs/plan-ios-boot-v2440.md). Runs the same five boots as upstream's
# runtime/xnuhost/testkernel/check-arm64.sh, from the directory the CI artifact was pushed into:
#
#   adb push xnuhost-gate-aarch64/. /data/local/tmp/xh-gate/
#   adb shell "cd /data/local/tmp/xh-gate && mkdir -p testimage && cp kernel.kc os.img testimage/ && sh xnuhost-gate-phone.sh"
#
# It differs from upstream in one place, boot 2 (ram=auto), and only to say why:
#   On a phone, xnuhost matches the host row (ro.product.model) and takes its defaults.  This port's
#   row carries ram-session-reserve=2048M, as every phone row upstream does, so ram=auto leaves
#   2048 MiB of headroom.  On a faked 4 GiB host that is (3584 - 2048 - 256 GPU - 256 tasks) = 1024 MiB
#   of fit, less 7% hold = 957 MiB, under the 1 GiB floor: ram=auto refuses, which is correct.
#   check-arm64.sh expects 1024 MiB because a bare Linux host has no host row and keeps the 1792 MiB
#   default.  Boot 2a runs it as upstream writes it (the refusal, expected on a phone); boot 2b runs
#   the same host with the bare-host headroom and must give 1024 MiB and boot.
#
# No display (--display none: /dev/dri is never opened), no GPU, no image set, nothing flashed.
# Everything it writes stays in this directory and dies with a reboot.
set -u
dir=$(cd "$(dirname "$0")" && pwd)
work=$dir/work
X=$dir/xnuhost
IMG=$dir/testimage
pass=0
fail=0

ok() { echo "PASS: $1"; pass=$((pass + 1)); }
no() { echo "FAIL: $1"; fail=$((fail + 1)); }

# run_to LOG TIMEOUT ARGS...: one boot, common flags first.
run_to() {
  _log=$1 _secs=$2
  shift 2
  timeout "$_secs" "$X" --mode bench --image "$IMG" --display none --no-input \
    --width 64 --height 64 "$@" > "$_log" 2>&1
}

mkdir -p "$work/testdata"
printf 'MemTotal:        4194304 kB\nMemAvailable:    3670016 kB\n' > "$work/meminfo-3g"
echo "xnuhost-gate-phone: $dir"
echo "xnuhost-gate-phone: kernel $(uname -r)"

# 1. the normal boot: 3 vCPUs, 256 MiB, ram-giveback=1
rm -f "$work/testdata/data.img"
run_to "$work/check.log" 30 --data "$work/testdata" --cpus 3 --ram 256M --set ram-giveback=1
if grep -q 'TESTKERNEL: all passed' "$work/check.log"; then
  ok "boot 1: 3 vCPUs, 256 MiB, TESTKERNEL: all passed"
else
  no "boot 1"; tail -5 "$work/check.log"
fi

# 2a. ram=auto on a faked 4 GiB host, as upstream writes it: the phone's 2048 MiB headroom refuses
rm -f "$work/testdata/data.img"
run_to "$work/ramauto-refuse.log" 30 --data "$work/testdata" --cpus 3 --ram auto \
  --set "ram-meminfo=$work/meminfo-3g" --set ram-tasks=64
rc=$?
if [ "$rc" -ne 0 ] && grep -q "is less than the guest's 1 GiB" "$work/ramauto-refuse.log"; then
  ok "boot 2a: ram=auto refuses 1 GiB on a faked 4 GiB host with the phone's 2048 MiB headroom (correct)"
else
  no "boot 2a: expected the refusal, exit $rc"; tail -5 "$work/ramauto-refuse.log"
fi

# 2b. the same, with the bare-host headroom check-arm64.sh assumes: 1024 MiB, and it boots
rm -f "$work/testdata/data.img"
run_to "$work/ramauto.log" 60 --data "$work/testdata" --cpus 3 --ram auto \
  --set "ram-meminfo=$work/meminfo-3g" --set ram-tasks=64 --set ram-session-reserve=1792M
if grep -q 'host MemTotal 4096 MiB, MemAvailable 3584 MiB; the guest gets 1024 MiB' "$work/ramauto.log" &&
  grep -q 'TESTKERNEL: all passed' "$work/ramauto.log"; then
  ok "boot 2b: ram=auto gives 1024 MiB with the 1792 MiB headroom, TESTKERNEL: all passed"
else
  no "boot 2b"; grep -E 'ram=auto|memory: the guest|TESTKERNEL' "$work/ramauto.log" | tail -5
fi

# 3. a guest that keeps restarting: xnuhost starts again in place 8 times, then exit 3
rm -f "$work/testdata/data.img"
run_to "$work/restart.log" 60 --data "$work/testdata" --cpus 1 --ram 256M --boot-args testkernel-restart
rc=$?
starts=$(grep -c 'TESTKERNEL: restart' "$work/restart.log")
if [ "$rc" = 3 ] && [ "$starts" = 9 ]; then
  ok "boot 3: nine restarts in place, exit 3"
else
  no "boot 3: exit $rc, $starts restarts"; tail -5 "$work/restart.log"
fi

# 4. the last words: SIGUSR1 from outside to a running xnuhost
rm -f "$work/testdata/data.img"
"$X" --mode bench --image "$IMG" --display none --no-input --width 64 --height 64 \
  --data "$work/testdata" --cpus 1 --ram 256M --boot-args testkernel-hold > "$work/lastwords.log" 2>&1 &
pid=$!
n=0
while [ "$n" -lt 600 ] && kill -0 "$pid" 2>/dev/null && ! grep -q 'TESTKERNEL: holding' "$work/lastwords.log"; do
  sleep 0.1
  n=$((n + 1))
done
if grep -q 'TESTKERNEL: holding' "$work/lastwords.log"; then
  kill -USR1 "$pid"
  wait "$pid"
  rc=$?
  if [ "$rc" = 138 ] && grep -Eq "fatal signal 10 \(SIGUSR1\) on thread '[^']*' \(tid [0-9]+\): code 0, sent by pid $$ uid [0-9]+" "$work/lastwords.log"; then
    ok "boot 4: SIGUSR1 prints its last words and dies of it (status 138)"
  else
    no "boot 4: status $rc, or no fatal signal line"; grep -E 'xnuhost !!|TESTKERNEL' "$work/lastwords.log" | tail -5
  fi
else
  kill -9 "$pid" 2>/dev/null
  wait "$pid" 2>/dev/null
  no "boot 4: the test kernel did not get to its hold"; tail -5 "$work/lastwords.log"
fi

# 5. the trim: an idle task loses its host mappings; its next run faults and is filled again
rm -f "$work/testdata/data.img"
run_to "$work/trim.log" 60 --data "$work/testdata" --cpus 1 --ram 256M \
  --set ram-giveback=1 --set task-trim-idle=1 --boot-args testkernel-trim
if grep -q 'TESTKERNEL: all passed' "$work/trim.log" &&
  grep -Eq 'tasks: trim: the first: pid [0-9]+ after [0-9]+ s with no release' "$work/trim.log"; then
  ok "boot 5: the trim, TESTKERNEL: all passed"
else
  no "boot 5: the trim"; grep -E 'trim|TESTKERNEL' "$work/trim.log" | tail -5
fi

echo "xnuhost-gate-phone: $pass passed, $fail failed; logs in $work"
[ "$fail" -eq 0 ]
