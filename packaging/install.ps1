<#
.SYNOPSIS
  One-line installer for Kempt on Windows 10 / 11. Downloads the newest release, checks it against SHA256SUMS
  and runs the real installer from the zip.

.EXAMPLE
  irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1 | iex
  & ([scriptblock]::Create((irm https://github.com/infrahomeserver-max/kempt/releases/latest/download/install.ps1))) -NoContextMenu
#>
[CmdletBinding()]
param(
  [string]$Tag,               # e.g. v0.2.4 (default: newest)
  [switch]$NoContextMenu,     # skip the "Open with Kempt" right-click entry (added by default)
  [switch]$System,            # all users (needs an administrator PowerShell)
  [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest is far faster without the progress bar
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$Repo = 'infrahomeserver-max/kempt'

function Say($m) { Write-Host "==> $m" -ForegroundColor Cyan }
$script:Step = 0; $script:Total = 5
function Step($m) { $script:Step++; Write-Host ("==> [{0}/{1}] {2}" -f $script:Step, $script:Total, $m) -ForegroundColor Cyan }
# Downloads with a live bar (percent, size, speed). Falls back to the plain download if the bar version cannot run.
function Get-File($url, $out) {
  try {
    Add-Type -AssemblyName System.Net.Http
    $c = New-Object System.Net.Http.HttpClient; $c.Timeout = [TimeSpan]::FromMinutes(30)
    $r = $c.GetAsync($url, [System.Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
    [void]$r.EnsureSuccessStatusCode()
    $total = [double]$r.Content.Headers.ContentLength
    $in = $r.Content.ReadAsStreamAsync().GetAwaiter().GetResult()
    $fs = [IO.File]::Create($out); $buf = New-Object byte[] 65536; $got = 0.0; $sw = [Diagnostics.Stopwatch]::StartNew(); $last = -1000
    try {
      while (($n = $in.Read($buf, 0, $buf.Length)) -gt 0) {
        $fs.Write($buf, 0, $n); $got += $n
        if ($sw.ElapsedMilliseconds - $last -ge 150) {
          $last = $sw.ElapsedMilliseconds; $secs = [math]::Max($sw.Elapsed.TotalSeconds, 0.05)
          $pct = if ($total -gt 0) { [int](100 * $got / $total) } else { 0 }; $fill = [int]($pct * 30 / 100)
          Write-Host -NoNewline ("`r[{0}{1}] {2,3}%  {3:N1} of {4:N1} MB  {5:N1} MB/s   " -f ('#' * $fill), ('-' * (30 - $fill)), $pct, ($got / 1MB), ($total / 1MB), (($got / 1MB) / $secs))
        }
      }
    } finally { $fs.Close(); $in.Dispose() }
    Write-Host ("`r[{0}] 100%  {1:N1} MB in {2:N1}s                              " -f ('#' * 30), ($got / 1MB), $sw.Elapsed.TotalSeconds)
  } catch {
    Write-Host ''; Write-Host "(progress bar not available: $($_.Exception.Message); downloading without it)" -ForegroundColor DarkGray
    Invoke-WebRequest $url -OutFile $out -UseBasicParsing
  }
}
function Die($m) { Write-Host "error: $m" -ForegroundColor Red; throw $m }

if ($env:OS -ne 'Windows_NT') { Die 'This installer is for Windows. On Linux/macOS use install.sh.' }

$base = if ($Tag) { "https://github.com/$Repo/releases/download/$Tag" } else { "https://github.com/$Repo/releases/latest/download" }
$work = Join-Path $env:TEMP ('kempt-install-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory $work | Out-Null
try {
  Step 'Looking up the newest release'
  $sums = (Invoke-WebRequest "$base/SHA256SUMS" -UseBasicParsing).Content
  if ($sums -is [byte[]]) { $sums = [Text.Encoding]::UTF8.GetString($sums) }
  $line = ($sums -split "`n") | Where-Object { $_ -match 'kempt-.*-windows-x86_64\.zip' } | Select-Object -First 1
  if (-not $line) { Die 'No Windows build was found in this release.' }
  $hash = ($line.Trim() -split '\s+')[0].ToLower()
  $name = ($line.Trim() -split '\s+')[-1].TrimStart('*')

  Step "Downloading $name"
  $zip = Join-Path $work $name
  Get-File "$base/$name" $zip

  Step 'Checking the download against the published checksum'
  $got = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
  if ($got -ne $hash) { Die "Checksum mismatch (expected $hash, got $got). Nothing was installed." }

  Expand-Archive $zip -DestinationPath $work -Force
  $inst = Get-ChildItem $work -Recurse -Filter install.ps1 | Select-Object -First 1
  if (-not $inst) { Die 'install.ps1 was not found inside the zip.' }

  $args2 = @{}
  if (-not $NoContextMenu) { $args2.ContextMenu = $true }
  if ($System) { $args2.System = $true }
  if ($DryRun) { $args2.DryRun = $true }
  Step 'Installing (copying files, adding Kempt to PATH, Start menu entry)'
  & powershell -NoProfile -ExecutionPolicy Bypass -File $inst.FullName @(foreach ($k in $args2.Keys) { "-$k" })
  if ($LASTEXITCODE) { Die "The installer failed (exit $LASTEXITCODE)." }
  Step 'Done. Start Kempt from the Start menu, or open a new PowerShell window and run:  kempt gui'
} finally {
  Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
