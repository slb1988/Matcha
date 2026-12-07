# Review CHANGELOGS.md after a merge / pull / rebase.
#
# CHANGELOGS.md is merged with git's union driver (.gitattributes), so both
# sides' entries are kept without a conflict. Union can still leave the file
# wrong: the same date heading twice, an older section above a newer one, a
# heading glued to the previous entry, or (if the driver was bypassed) raw
# conflict markers. This script finds those; a person / AI then tidies them.
#
# Exit 0 when clean, 1 when there is something to tidy.
param([string]$Path = (Join-Path $PSScriptRoot '..\CHANGELOGS.md'))
$ErrorActionPreference = 'Stop'

$lines = Get-Content -LiteralPath $Path -Encoding UTF8
$problems = @()
$seen = @{}
$prev = $null
for ($i = 0; $i -lt $lines.Count; $i++) {
    $n = $i + 1
    $line = $lines[$i]
    if ($line -match '^(<{7}|={7}|>{7}|\|{7})( |$)') {
        $problems += "${n}: leftover conflict marker: $line"
    }
    if ($line -match '^## (\d{4}-\d{2}-\d{2})\s*$') {
        $date = $Matches[1]
        if ($i -gt 0 -and $lines[$i - 1].Trim() -ne '') {
            $problems += "${n}: no blank line before '## $date' (union merges tend to drop it)"
        }
        if ($seen.ContainsKey($date)) {
            $problems += "${n}: duplicate section '## $date' (first at line $($seen[$date]))"
        } else {
            $seen[$date] = $n
        }
        if ($prev -and ($date -gt $prev.Date)) {
            $problems += "${n}: '## $date' is newer than '## $($prev.Date)' above it (line $($prev.Line))"
        }
        $prev = @{ Date = $date; Line = $n }
    }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host $_ }
    Write-Host "CHANGELOGS.md: $($problems.Count) problem(s)"
    exit 1
}
Write-Host "CHANGELOGS.md OK ($($seen.Count) date sections)"
exit 0
