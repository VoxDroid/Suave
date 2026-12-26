# Suave: a new taskbar, Start menu and window switcher for Windows 11.
#
#   irm https://raw.githubusercontent.com/VoxDroid/Suave/main/install.ps1 | iex
#
# Installs, updates or removes it, for you alone and without administrator rights.

# In a block of its own: it runs only when it has arrived whole, and leaves no variables, functions or settings in your window.
& {
    Set-StrictMode -Off
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell spends most of a download on drawing its progress.
    $ProgressPreference = 'SilentlyContinue'

    $source = 'https://github.com/VoxDroid/Suave/releases/latest/download'
    $here = Join-Path $env:LOCALAPPDATA 'Programs\Suave\suave.exe'

    function Say([string] $text = '', [string] $colour) {
        if ($colour) { Write-Host "  $text" -ForegroundColor $colour } else { Write-Host "  $text" }
    }
    # One key out of these; the first is what Enter means.
    function Ask([string] $question, [string] $keys, [string] $escape) {
        Write-Host "  $question " -NoNewline -ForegroundColor Cyan
        while ($true) {
            try {
                $k = [Console]::ReadKey($true)
                $c = switch ($k.Key) {
                    'Enter' { $keys[0] }
                    'Escape' { $escape }
                    # The key and not only its letter, which is another one on a Russian, Greek or Turkish keyboard.
                    default { if ($keys.Contains([string] $k.Key)) { [string] $k.Key } else { $k.KeyChar } }
                }
            } catch {
                # A window without a keyboard of its own, such as the ISE.
                $line = "$(Read-Host)".Trim()
                $c = if ($line) { $line[0] } else { $escape }
            }
            $c = ([string] $c).ToUpperInvariant()
            if ($c -and $keys.Contains($c)) {
                Write-Host $c
                return $c
            }
        }
    }
    # Runs suave.exe in this window and waits for it, but not for what it starts.
    function Run([string] $exe, [string] $arguments) {
        $how = New-Object System.Diagnostics.ProcessStartInfo $exe, $arguments
        $how.UseShellExecute = $false
        try {
            $p = [System.Diagnostics.Process]::Start($how)
        } catch {
            # The numbers by which Windows says that somebody forbids it. A kind of error of its own: a fresh copy would fare no better.
            $why = switch ($_.Exception.GetBaseException().NativeErrorCode) {
                { $_ -in 4551, 4556, 4557, 4558, 4559 } {
                    'Smart App Control, or a rule of your organisation, blocks programs without a known signature. See Windows Security > App & browser control.'
                }
                1260 { 'A rule of your organisation does not allow it.' }
                { $_ -in 225, 226 } { 'Your virus scanner has blocked it. Its log says why.' }
            }
            if ($why) { throw (New-Object UnauthorizedAccessException "Windows did not let Suave start. $why") }
            throw
        }
        if (-not $p.WaitForExit(60000)) { throw 'Suave does not answer. Please try again.' }
        if ($p.ExitCode -ne 0) { throw 'Not everything worked; the lines above say why.' }
    }
    # The newest release, checked, in the folder $folder.
    function Get-Suave([string] $folder) {
        $exe = Join-Path $folder 'suave.exe'
        try {
            Invoke-WebRequest "$source/suave.exe" -OutFile $exe -UseBasicParsing
            Invoke-WebRequest "$source/suave.exe.sha256" -OutFile "$exe.sha256" -UseBasicParsing
        } catch {
            if ([int] $_.Exception.Response.StatusCode -eq 404) { throw 'There is no finished release of Suave to fetch at the moment. Please try again later.' }
            throw "Suave could not be fetched from GitHub: $($_.Exception.Message)"
        }
        $right = [regex]::Match([IO.File]::ReadAllText("$exe.sha256"), '\b[0-9A-Fa-f]{64}\b').Value
        # Not Get-FileHash: a Windows PowerShell that was started from PowerShell 7 does not find it.
        $sha = [Security.Cryptography.SHA256]::Create()
        $file = [IO.File]::OpenRead($exe)
        try { $is = [BitConverter]::ToString($sha.ComputeHash($file)) -replace '-' } finally { $file.Dispose(); $sha.Dispose() }
        if (-not $right -or $is -ne $right) {
            throw 'The download is damaged and was thrown away. Please try again in a minute.'
        }
        return $exe
    }

    # Hardly anything below works there, not even tidying up.
    if ($ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') {
        Say 'This computer only runs scripts and programs that its organisation has approved, so Suave cannot be installed or removed from here. Nothing was changed.' 'Yellow'
        return
    }

    $folder = $null
    try {
        Write-Host
        Say 'Suave' 'Cyan'
        Say 'A new taskbar, Start menu and window switcher for Windows 11.'
        Write-Host

        # The registry and not the environment, which has the wrong answer in a 32-bit window.
        $machine = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE
        if ([Environment]::OSVersion.Version.Build -lt 22000) {
            Say 'Suave needs Windows 11, and this is an older Windows. Nothing was changed.' 'Yellow'
            return
        }
        if ($machine -ne 'AMD64') {
            Say "Suave needs a computer with an Intel or AMD processor (x64), and this one is $machine. Nothing was changed." 'Yellow'
            return
        }

        $there = Test-Path -LiteralPath $here
        if ($there) {
            $version = (Get-Item -LiteralPath $here).VersionInfo.ProductVersion
            Say "Suave $version is installed."
            Write-Host
            Say '[U]  Update or repair it'
            Say '[R]  Remove it and get the taskbar of Windows back'
            Say '[C]  Cancel'
        } else {
            Say 'What it will do:'
            Say '  - put one program in your own folder, AppData\Local\Programs\Suave'
            Say '  - hide the taskbar of Windows and take its place, as well as that of the Start menu and of Alt+Tab'
            Say '  - show notifications itself, in place of the banners of Windows'
            Say '  - start by itself when you sign in'
            Say 'What it will not do: change or delete any file of Windows, touch other users, or ask for administrator rights.'
            Write-Host
            Say 'How to undo it: run this same line again and press R. That puts everything back as it was.'
            Say 'If Suave ever fails, it gives the taskbar of Windows back by itself. In safe mode Windows does not start it.'
            Write-Host
            Say '[I]  Install Suave'
            Say '[C]  Cancel'
        }
        Write-Host
        $choice = if ($there) { Ask 'Your choice:' 'URC' 'C' } else { Ask 'Your choice:' 'IC' 'C' }
        if ($choice -eq 'C') {
            Say 'Nothing was changed.'
            return
        }
        $arguments = '--install'
        if ($choice -eq 'R') {
            $arguments = '--uninstall --keep'
            if ((Ask 'Keep your settings of Suave, in case you come back? [Y]es [N]o' 'YN' 'Y') -eq 'N') { $arguments = '--uninstall' }
        }
        Write-Host

        if ($choice -eq 'R') {
            try {
                Run $here $arguments
            } catch [UnauthorizedAccessException] {
                throw
            } catch {
                # Gone but for something that a fresh copy could not do either?
                if (-not (Test-Path -LiteralPath $here)) { throw }
                Say $_.Exception.Message 'Yellow'
                Say 'Trying again with a fresh copy ...'
                $folder = Join-Path ([IO.Path]::GetTempPath()) "suave-$([Guid]::NewGuid().ToString('N'))"
                New-Item -ItemType Directory $folder | Out-Null
                Run (Get-Suave $folder) $arguments
            }
        } else {
            $folder = Join-Path ([IO.Path]::GetTempPath()) "suave-$([Guid]::NewGuid().ToString('N'))"
            New-Item -ItemType Directory $folder | Out-Null
            Say 'Fetching the newest Suave from GitHub ...'
            try {
                Run (Get-Suave $folder) $arguments
            } catch [UnauthorizedAccessException] {
                throw "$($_.Exception.Message) Nothing was changed."
            }
            Write-Host
            Say 'To update or remove it, run this same line again.'
        }
    } catch {
        Write-Host
        Say $_.Exception.Message 'Yellow'
    } finally {
        # A program that removes itself can only move out of the way.
        foreach ($f in [IO.Path]::GetTempPath(), (Join-Path $env:LOCALAPPDATA 'Programs')) {
            Remove-Item (Join-Path $f 'suave-removed-*.tmp') -Force -ErrorAction SilentlyContinue
        }
        # A scanner for viruses may still be looking at it.
        for ($i = 0; $folder -and $i -lt 10 -and (Test-Path -LiteralPath $folder); $i++) {
            if ($i) { Start-Sleep -Milliseconds 300 }
            Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
        }
        Write-Host
    }
}
