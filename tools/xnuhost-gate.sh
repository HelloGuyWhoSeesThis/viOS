#!/bin/sh
# M1 gate for the vivo V50 Lite 5G (docs/plan-ios-boot-v2440.md): boot the OneiOS test
# kernel under xnuhost on the phone's own Android kernel.
#
# Run it from the directory the build artifact was pushed into, as root:
#   adb push xnuhost-gate-aarch64/. /data/local/tmp/xh-gate/
#   adb shell su -c "sh /data/local/tmp/xh-gate/xnuhost-gate.sh"
#
# It runs upstream runtime/xnuhost/testkernel/check-arm64.sh unchanged: five boots, the
# test kernel's own self test, no Apple image, no display, no input. Everything it writes
# stays in that directory and dies with a reboot. Nothing is flashed and no device node is
# opened beyond the process's own memory.
#
# Exit status: 0 only when every boot passed. The log is kept next to the script.
set -u
dir=$(cd "$(dirname "$0")" && pwd)
work=$dir/work
log=$dir/gate.log

mkdir -p "$work/testdata"

echo "xnuhost-gate: $dir"
echo "xnuhost-gate: uname $(uname -s)/$(uname -m), page size $(getconf PAGE_SIZE 2>/dev/null || echo '?') bytes"
echo "xnuhost-gate: kernel $(uname -r)"
echo "xnuhost-gate: files: $(ls "$dir" | tr '\n' ' ')"

sh "$dir/check-arm64.sh" "$dir/xnuhost" "$dir/testimage" "$work" > "$log" 2>&1
rc=$?

echo "xnuhost-gate: ---- key lines ----"
grep -E 'TESTKERNEL: (all passed|FAIL|restart|holding)|perf: |tasks: trim|fatal signal|ram=auto|not locked|memory: the guest' "$log" | tail -n 40
echo "xnuhost-gate: ---- log: $log ----"

if [ "$rc" -eq 0 ] && grep -q 'TESTKERNEL: all passed' "$log"; then
  echo "xnuhost-gate: GATE PASS"
else
  echo "xnuhost-gate: GATE FAIL (check-arm64 exit $rc)"
  tail -n 20 "$log"
fi
exit "$rc"
