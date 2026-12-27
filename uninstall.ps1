<#
.SYNOPSIS
  Kempt uninstaller for Windows: removes exactly what install.ps1 recorded, then any folders it created (if empty).

.EXAMPLE
  .\uninstall.ps1            # asks first
  .\uninstall.ps1 -DryRun    # show what would be removed
  .\uninstall.ps1 -Yes       # no questions
#>
[CmdletBinding()]
param(
  [string]$Prefix,       # the install folder (default: the folder this script is in)
  [switch]$Yes,
  [switch]$DryRun,
  [switch]$PurgeSettings,   # also delete Kempt's saved settings, checklist, notes, calendar and key (%APPDATA%\kempt)
  [switch]$Relaunched    # internal
)
$ErrorActionPreference = 'Stop'
function Say($m)  { Write-Host "==> $m" -ForegroundColor Cyan }
function Warn($m) { Write-Host "warning: $m" -ForegroundColor Yellow }
$IsWin = ($env:OS -eq 'Windows_NT') -and -not $env:KEMPT_TEST_NOWIN

if (-not $Prefix) { $Prefix = $PSScriptRoot }
$Prefix = $Prefix.TrimEnd('\','/')
$Manifest = Join-Path $Prefix 'manifest.txt'

# a script cannot delete the folder it runs from: continue from a temporary copy
if (-not $Relaunched -and -not $DryRun) {
  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("kempt-uninstall-" + [guid]::NewGuid().ToString('N') + '.ps1')
  Copy-Item -LiteralPath $PSCommandPath -Destination $tmp
  $argl = @('-NoProfile','-ExecutionPolicy','Bypass','-File',$tmp,'-Prefix',$Prefix,'-Relaunched')
  if ($Yes) { $argl += '-Yes' }
  if ($PurgeSettings) { $argl += '-PurgeSettings' }
  $exe = (Get-Process -Id $PID).Path
  & $exe @argl
  $rc = $LASTEXITCODE
  Remove-Item -LiteralPath $tmp -Force -ErrorAction SilentlyContinue
  exit $rc
}

if (-not (Test-Path -LiteralPath $Manifest)) { Write-Host "Kempt does not seem to be installed in $Prefix (no manifest.txt)."; exit 1 }
$lines = Get-Content -LiteralPath $Manifest
$files = @($lines | Where-Object { $_ -like 'file:*' } | ForEach-Object { $_.Substring(5) })
$dirs  = @($lines | Where-Object { $_ -like 'dir:*'  } | ForEach-Object { $_.Substring(4) } | Sort-Object Length -Descending)
$paths = @($lines | Where-Object { $_ -like 'path:*' } | ForEach-Object { $_.Substring(5) })
$regs  = @($lines | Where-Object { $_ -like 'reg:*'  } | ForEach-Object { $_.Substring(4) })

Say "Kempt in $Prefix will be removed:"
foreach ($f in $files) { if (Test-Path -LiteralPath $f) { Write-Host "  $f" } }
if (Test-Path (Join-Path $Prefix 'tools')) { Write-Host "  $(Join-Path $Prefix 'tools')\   (helper formatters)" }
foreach ($p in $paths) { Write-Host "  PATH entry: $($p.Split('|')[1])" }
foreach ($r in $regs)  { Write-Host "  registry:   $r" }
if ($DryRun) { Write-Host "(dry run: nothing was removed)"; exit 0 }
$KeepTools = $false
$tdir = Join-Path $Prefix 'tools'
if (-not $Yes -and (Test-Path -LiteralPath $tdir)) {
  $mb = [math]::Round(((Get-ChildItem -LiteralPath $tdir -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object Length -Sum).Sum) / 1MB)
  $a = Read-Host "Also remove the helper formatters inside Kempt's folder ($mb MB)? [Y/n]"; if ($a -match '^[Nn]') { $KeepTools = $true }
}
if (-not $Yes) { $a = Read-Host 'Continue? [y/N]'; if ($a -notmatch '^[Yy]') { Write-Host 'aborted'; exit 1 } }

# Writes the PATH value straight into the registry and then tells running programs, with a short time limit. The usual
# [Environment]::SetEnvironmentVariable waits for every open window to answer, and one busy window (an editor, say) can stall it for minutes.
function SetPathValue($scope, $value) {
  if ($scope -eq 'Machine') { $root = [Microsoft.Win32.Registry]::LocalMachine; $sub = 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment' }
  else { $root = [Microsoft.Win32.Registry]::CurrentUser; $sub = 'Environment' }
  $k = $root.OpenSubKey($sub, $true)
  try {
    if ([string]::IsNullOrEmpty($value)) { if ($null -ne $k.GetValue('Path', $null)) { $k.DeleteValue('Path') } }
    else { $k.SetValue('Path', $value, [Microsoft.Win32.RegistryValueKind]::ExpandString) }
  } finally { $k.Close() }
  try {
    Add-Type -Namespace KemptWin -Name Bcast -ErrorAction Stop -MemberDefinition '[DllImport("user32.dll", SetLastError=true, CharSet=CharSet.Auto)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, UIntPtr w, string l, uint f, uint t, out UIntPtr r);'
    $r = [UIntPtr]::Zero
    [void][KemptWin.Bcast]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 1500, [ref]$r)
  } catch { }
}

# stop a running Kempt from this folder so its files can be deleted
if ($IsWin) {
  Get-Process kempt -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($Prefix, [StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { try { $_.Kill(); $_.WaitForExit(3000) | Out-Null } catch { } }
  foreach ($r in $regs) { if (Test-Path -LiteralPath $r) { Remove-Item -LiteralPath $r -Recurse -Force } }
  foreach ($p in $paths) {
    $scope, $dir = $p.Split('|', 2)
    $cur = [Environment]::GetEnvironmentVariable('Path', $scope)
    if ($cur) {
      # drop only our own entry; everything else (including empty entries) is left exactly as it was
      $new = (@($cur.Split(';') | Where-Object { $_ -ne $dir })) -join ';'
      SetPathValue $scope $(if ($new) { $new } else { $null })
    }
  }
}
Set-Location ([IO.Path]::GetTempPath())
foreach ($f in $files) {
  if ($f -eq $Manifest) { continue }
  try { Remove-Item -LiteralPath $f -Force -ErrorAction Stop } catch { if (Test-Path -LiteralPath $f) { Warn "could not delete $f (is Kempt still running? close its console window and try again)" } }
}
$tools = Join-Path $Prefix 'tools'
if (-not $KeepTools -and (Test-Path -LiteralPath $tools)) { Remove-Item -LiteralPath $tools -Recurse -Force -ErrorAction SilentlyContinue }
Get-ChildItem -LiteralPath $Prefix -Filter '*.old*' -Force -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue   # copies moved aside by an update
Remove-Item -LiteralPath $Manifest -Force -ErrorAction SilentlyContinue
foreach ($d in $dirs) { if ((Test-Path -LiteralPath $d) -and -not (Get-ChildItem -LiteralPath $d -Force -ErrorAction SilentlyContinue)) { Remove-Item -LiteralPath $d -Force -ErrorAction SilentlyContinue } }
Say "Kempt has been removed."
$cfg = if ($env:KEMPT_CONFIG_DIR) { $env:KEMPT_CONFIG_DIR } elseif ($env:APPDATA) { Join-Path $env:APPDATA 'kempt' } else { Join-Path $HOME '.config/kempt' }
if (Test-Path -LiteralPath (Join-Path $cfg 'state.json')) {
  if ($PurgeSettings) { Remove-Item -LiteralPath $cfg -Recurse -Force -ErrorAction SilentlyContinue; Write-Host "Saved settings deleted ($cfg)." }
  else { Write-Host "Your saved settings, checklist, notes and calendar were kept in $cfg - run again with -PurgeSettings to delete them." }
}
