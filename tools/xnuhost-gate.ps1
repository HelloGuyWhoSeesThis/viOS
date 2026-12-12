# M1 gate driver (Windows): push the xnuhost-gate artifact to the phone and run it as root.
#
#   .\tools\xnuhost-gate.ps1 -ArtifactDir .\artifacts\xnuhost-gate-aarch64
#
# The artifact is the "xnuhost-gate-aarch64" download from the Build xnuhost gate (V2440)
# workflow. This script only writes under /data/local/tmp/xh-gate, which is cleared by a
# reboot; it never touches a partition, a flashed image or a vendor file.
#
# Exit code: 0 only when the gate passed on the phone.

[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$ArtifactDir,
  [string]$Adb = "E:\Control center stuff\platform-tools\adb.exe",
  [string]$DeviceDir = "/data/local/tmp/xh-gate",
  [string]$OutDir = "artifacts"
)

$ErrorActionPreference = "Stop"

function Fail($msg) { Write-Host "xnuhost-gate: $msg" -ForegroundColor Red; exit 1 }

if (-not (Test-Path $Adb)) { Fail "adb not found: $Adb" }
if (-not (Test-Path $ArtifactDir)) { Fail "artifact dir not found: $ArtifactDir" }
foreach ($f in @("xnuhost", "check-arm64.sh", "xnuhost-gate.sh", "testimage\kernel.kc", "testimage\os.img")) {
  if (-not (Test-Path (Join-Path $ArtifactDir $f))) { Fail "artifact is missing $f" }
}

$devices = & $Adb devices | Select-String -Pattern "`tdevice$"
if (-not $devices) { Fail "no adb device attached" }
Write-Host "xnuhost-gate: device $($devices[0].ToString().Split('`t')[0])"

# Root is required: Android sets vm.unprivileged_userfaultfd=0, and the test boots guest RAM.
$id = (& $Adb shell "su -c id" 2>&1) -join " "
if ($id -notmatch "uid=0") {
  Fail "no root shell yet (su -c id returned: $id). Activate DFRoot/KazeSU and grant root to Shell."
}
Write-Host "xnuhost-gate: root: $id"

& $Adb shell "rm -rf $DeviceDir; mkdir -p $DeviceDir" | Out-Null
& $Adb push (Join-Path $ArtifactDir "xnuhost") "$DeviceDir/xnuhost" | Out-Null
& $Adb push (Join-Path $ArtifactDir "check-arm64.sh") "$DeviceDir/check-arm64.sh" | Out-Null
& $Adb push (Join-Path $ArtifactDir "xnuhost-gate.sh") "$DeviceDir/xnuhost-gate.sh" | Out-Null
& $Adb shell "mkdir -p $DeviceDir/testimage" | Out-Null
& $Adb push (Join-Path $ArtifactDir "testimage\kernel.kc") "$DeviceDir/testimage/kernel.kc" | Out-Null
& $Adb push (Join-Path $ArtifactDir "testimage\os.img") "$DeviceDir/testimage/os.img" | Out-Null
& $Adb shell "chmod 755 $DeviceDir/xnuhost $DeviceDir/check-arm64.sh $DeviceDir/xnuhost-gate.sh" | Out-Null

Write-Host "xnuhost-gate: running the five boots (this takes a minute)"
$out = & $Adb shell "su -c `"sh $DeviceDir/xnuhost-gate.sh`"" 2>&1
$out | ForEach-Object { Write-Host $_ }
$ok = ($LASTEXITCODE -eq 0) -and (($out -join "`n") -match "GATE PASS")

$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$dest = Join-Path $OutDir "xnuhost-gate-$stamp"
New-Item -ItemType Directory -Force -Path $dest | Out-Null
($out -join "`n") | Set-Content -Encoding utf8 (Join-Path $dest "phone-output.txt")
& $Adb shell "su -c 'cat $DeviceDir/gate.log'" 2>&1 | Set-Content -Encoding utf8 (Join-Path $dest "gate.log")
& $Adb shell "su -c 'ls -l $DeviceDir/work'" 2>&1 | Set-Content -Encoding utf8 (Join-Path $dest "work-list.txt")
Write-Host "xnuhost-gate: saved to $dest"

if ($ok) { Write-Host "xnuhost-gate: GATE PASS" -ForegroundColor Green; exit 0 }
Fail "gate did not pass; see $dest\gate.log"
