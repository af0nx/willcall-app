# Installs Willcall on Windows, or puts the newest version in its place. Only for you: no administrator, and nothing outside your own folders.
#
#   irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1 | iex
#
# It downloads one file from github.com/af0nx/willcall-app/releases, checks that it arrived whole and that GitHub built it from this code, and opens Willcall the first time.
# To take it off again:
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/af0nx/willcall-app/main/install.ps1))) -Remove
# Only plain letters in here: the PowerShell that comes with Windows reads a curly quote as the end of a text.
param([string]$Version = '', [switch]$Remove, [switch]$NoOpen)

# Everything is inside a function, so half a download does nothing.
function Install-App([string]$Version, [bool]$Remove, [bool]$NoOpen) {
  $ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  $title = 'Willcall'; $id = 'willcall'; $repo = 'af0nx/willcall-app'
  $github = "https://github.com/$repo"; $api = "https://api.github.com/repos/$repo"; $file = "$id-windows-x86_64.zip"
  # The tests put a made-up GitHub on this same computer. No other address is taken.
  if ($env:INSTALL_TEST_SITE -match '^http://127\.0\.0\.1:\d+$') { $github = "$env:INSTALL_TEST_SITE/$repo"; $api = "$env:INSTALL_TEST_SITE/repos/$repo" }
  $dir = Join-Path $env:LOCALAPPDATA "Programs\$title"; $exe = Join-Path $dir "$id.exe"; $menu = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\$title.lnk"
  $open = Get-Process $id -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }
  if ($open) { throw "$title is in use. Press Quit $title at the bottom of its page, close the agents that are connected to it, and run this again. Nothing changed." }

  # The list of folders where Windows looks for a program by its name. Read and written without filling in what is between % signs, and with the ; at its end if it had one.
  $key = 'HKCU:\Environment'; $path = [string](Get-Item $key).GetValue('Path', '', 'DoNotExpandEnvironmentNames'); $folders = @($path -split ';' | Where-Object { $_ })
  function Set-Folders($l) { Set-ItemProperty $key Path (($l -join ';') + $(if ($path.EndsWith(';')) { ';' })) -Type ExpandString; [Environment]::SetEnvironmentVariable('INSTALL_X', $null, 'User') }
  if ($Remove) {
    Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue; Remove-Item $menu -Force -ErrorAction SilentlyContinue
    if ($folders -contains $dir) { Set-Folders @($folders | Where-Object { $_ -ne $dir }) }
    Write-Host "$title is gone."; Write-Host "Your bets and results are still in $(Join-Path $env:LOCALAPPDATA $title). Delete that folder if you don't want them."; return
  }
  if ($env:PROCESSOR_ARCHITECTURE -eq 'x86' -and -not $env:PROCESSOR_ARCHITEW6432) { throw "This Windows is 32-bit, and $title needs a 64-bit one." }

  $want = $Version -replace '^v', ''
  if (-not $want) {
    # GitHub sends whoever asks for the latest one to an address that ends in its number.
    $q = [Net.HttpWebRequest]::Create("$github/releases/latest"); $q.AllowAutoRedirect = $false; $q.UserAgent = "$id-install"; $q.Timeout = 30000
    try { $r = $q.GetResponse(); $to = [string]$r.Headers['Location']; $r.Close() } catch { throw "We couldn't reach GitHub. Nothing changed." }
    if ($to -eq "$github/releases") { throw "There's no version to download yet. You can build it: $github#build-it" }
    if (-not $to.StartsWith("$github/releases/tag/v")) { throw "GitHub's answer made no sense, so nothing changed." }
    $want = $to.Substring("$github/releases/tag/v".Length)
  }
  if ($want -notmatch '\A[0-9]{1,5}\.[0-9]{1,5}\.[0-9]{1,5}\z') { throw "That isn't a version of $title. Nothing changed." }

  $tmp = Join-Path ([IO.Path]::GetTempPath()) ("$id-" + [Guid]::NewGuid().ToString('N')); New-Item -ItemType Directory $tmp | Out-Null
  try {
    Write-Host "Downloading $title $want"
    foreach ($f in $file, 'SHA256SUMS.txt') { try { Invoke-WebRequest -UseBasicParsing "$github/releases/download/v$want/$f" -OutFile (Join-Path $tmp $f) } catch { throw "We couldn't download $f. Nothing changed." } }
    $zip = Join-Path $tmp $file; $sum = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    if (@(Get-Content (Join-Path $tmp 'SHA256SUMS.txt')) -notcontains "$sum  $file") { throw "The file isn't the one in the release. It may have been cut short, or changed. Nothing was installed." }
    # The list above comes from the same place as the file. This doesn't: GitHub keeps what its own machines built, and from which code.
    $built = $null; try { $built = Invoke-RestMethod "$api/attestations/sha256:$sum" -UserAgent "$id-install" -TimeoutSec 30 } catch { if ([int]$_.Exception.Response.StatusCode -eq 404) { $built = @{ attestations = @() } } }
    if ($null -eq $built -or $null -eq $built.attestations) { Write-Host "GitHub couldn't say right now if it built this file. It did arrive whole. To check it later: $github/blob/main/docs/DOWNLOAD.md#check-the-file" }
    elseif (@($built.attestations).Count -eq 0) { throw "GitHub says it didn't build this file. Nothing was installed. Please tell us: $github/security" }
    else { Write-Host 'Checked: GitHub built this file from the code you can read there.' }

    Expand-Archive $zip (Join-Path $tmp 'new'); $from = Join-Path $tmp "new\$title"
    # The program has to run here and say the version we asked for, before it takes the place of the old one.
    $said = (& (Join-Path $from "$id.exe") --version | Out-String).Trim(); if ($said -ne "$id $want") { throw "The program says it's '$said', not $want. Nothing was installed." }
    # The new one is all there before the old one goes.
    $new = -not (Test-Path $dir); $next = "$dir.new"; Remove-Item $next -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory (Split-Path $dir) -Force | Out-Null; Copy-Item $from $next -Recurse
    if (-not $new) { Remove-Item $dir -Recurse -Force }; Move-Item $next $dir
    New-Item -ItemType Directory (Split-Path $menu) -Force | Out-Null; $s = (New-Object -ComObject WScript.Shell).CreateShortcut($menu); $s.TargetPath = $exe; $s.WorkingDirectory = $dir; $s.Description = 'Practice bets at real prices'; $s.Save()
    if ($folders -notcontains $dir) { Set-Folders ($folders + $dir) }
  } finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
  Write-Host "$title $want is in $dir"
  if ($new -and -not $NoOpen) { Write-Host 'Opening it. Next time, open it from the Start menu.'; Start-Process $exe } else { Write-Host "Open it from the Start menu. In a new terminal, typing $id works too." }
}
try { Install-App $Version $Remove.IsPresent $NoOpen.IsPresent } catch { Write-Host $_.Exception.Message -ForegroundColor Red; if ($MyInvocation.MyCommand.Path) { exit 1 } }
