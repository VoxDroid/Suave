# Publishes the release of a tag under the name of whoever is signed in to gh, from the files that the workflow release.yml has built.
# The workflow does it by itself, with -Built and -Run. By hand:
#   pwsh .github/release.ps1 v0.4.0            publish it
#   pwsh .github/release.ps1 v0.4.0 -Preview   only show its text
param([Parameter(Mandatory)][ValidatePattern('^v\d+\.\d+\.\d+(-[\w.]+)?$')][string] $Tag, [switch] $Preview, [string] $Built, [string] $Run)
$ErrorActionPreference = 'Stop'
$repo = 'VoxDroid/Suave'
$page = "https://github.com/$repo"
function Check([string] $what) { if ($LASTEXITCODE) { throw "$what did not work." } }

$who = gh api user -q .login; Check 'Asking who is signed in'
if ($who -ne 'VoxDroid') { throw "gh is signed in as $who. Releases are published by VoxDroid." }
$commit = gh api "repos/$repo/commits/$Tag" -q .sha; Check "Looking for $Tag"
$from = if ($Run) { $Run } else { (gh run list --repo $repo --workflow release.yml --commit $commit --json databaseId,conclusion,headBranch | ConvertFrom-Json |
    Where-Object { $_.headBranch -eq $Tag -and $_.conclusion -eq 'success' } | Select-Object -First 1).databaseId }
if (-not $from) { throw "There is no finished build of $Tag." }

$out = Join-Path ([IO.Path]::GetTempPath()) "suave-release-$([guid]::NewGuid().ToString('N'))"
try {
    if ($Built) { Copy-Item $Built $out -Recurse } else { gh run download $from --repo $repo --name suave --dir $out; Check 'Fetching the build' }
    $hash = (Get-FileHash "$out/suave.exe" -Algorithm SHA256).Hash.ToLowerInvariant()
    if ((Get-Content "$out/suave.exe.sha256" -Raw).Trim() -ne "$hash  suave.exe") { throw 'suave.exe is not the file that was built.' }
    $size = '{0:0.0} MB' -f ((Get-Item "$out/suave.exe").Length / 1e6)
    $before = gh release list --repo $repo --limit 20 --exclude-drafts --exclude-pre-releases --json tagName -q '.[].tagName' | Where-Object { $_ -ne $Tag } | Select-Object -First 1
    $details = if (Test-Path "$out/details.md") { (Get-Content "$out/details.md" -Raw).Trim() } elseif ($Preview) { '*(details)*' } else { throw 'The build has no details.md.' }
    $text = @"
## What is new

$((Get-Content "$out/notes.md" -Raw).Trim())

$details

## Install or update

Paste this into PowerShell. It asks before it changes anything, needs no administrator rights and keeps your settings:

``````powershell
irm https://raw.githubusercontent.com/$repo/main/install.ps1 | iex
``````

If you have Suave already, *Settings*, *About* updates it too. [Install, update and remove]($page/blob/$Tag/docs/install.md) has every step,
also how to go back.

## Good to know

| | |
|---|---|
| Needs | Windows 11 on an Intel or AMD processor (x64) |
| Tested with | One and two screens. Each has a bar and a dock of its own |
| Signature | None yet: Windows may warn, and Smart App Control blocks it where that is on |

## Files

| File | |
|---|---|
| ``suave.exe`` | The whole program, $size |
| ``suave.exe.sha256`` | Its checksum |
| ``CHANGELOG.md`` | What every version brought |

SHA-256 of ``suave.exe``: ``$hash``

Built by [this run]($page/actions/runs/$from) from [$($commit.Substring(0, 7))]($page/commit/$commit).

[Guide]($page/blob/$Tag/docs/guide.md) · [Settings]($page/blob/$Tag/docs/settings.md) · [Shortcuts]($page/blob/$Tag/docs/shortcuts.md) · [Troubleshooting]($page/blob/$Tag/docs/troubleshooting.md) · [All changes since $before]($page/compare/$before...$Tag)
"@
    if ($Preview) { return $text }
    [IO.File]::WriteAllText("$out/text.md", "$text`n")
    # Whoever asks for the newest release must never find one of the files missing.
    gh release create $Tag "$out/suave.exe" "$out/suave.exe.sha256" "$out/CHANGELOG.md" --repo $repo --draft --verify-tag --notes-file "$out/text.md" --title "Suave $Tag"; Check 'Making the draft'
    # One like v0.2.0-beta is only for those who look for it.
    $kind = if ($Tag.Contains('-')) { '--prerelease' } else { '--latest' }
    gh release edit $Tag --repo $repo --draft=false $kind; Check 'Publishing it'
} finally {
    if (Test-Path $out) { Remove-Item $out -Recurse -Force }
}
