<#
.SYNOPSIS
    Pre-publish repository hygiene and privacy audit for ACS.
.DESCRIPTION
    Checks for forbidden/personal files, hardcoded user paths, private keys, AI artifacts,
    emojis in documentation, and unneeded platform bloat directories.
#>
$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Failures = @()

# 1. Check for forbidden bloat or AI files/directories
$ForbiddenDirs = @("macos", "ipad")
foreach ($d in $ForbiddenDirs) {
    if (Test-Path (Join-Path $RepoRoot $d)) {
        $Failures += "Forbidden bloat directory present: $d"
    }
}

$ForbiddenFiles = Get-ChildItem -Path $RepoRoot -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object {
    $_.FullName -notmatch '\\(target|build|\.gradle|\.git)\\' -and (
        $_.Name -match '^(AGENTS|CLAUDE|GEMINI|AI_NOTES|PROMPT|IMPLEMENTATION_PLAN|WALKTHROUGH)\.md$' -or
        $_.Name -match '\.(jks|keystore|p12|pem|key)$' -or
        $_.Name -in @("host.json", "settings.json", "local.properties")
    )
}
foreach ($f in $ForbiddenFiles) {
    $Failures += "Forbidden or sensitive file found: $($f.FullName.Substring($RepoRoot.Length + 1))"
}

# 2. Check for emojis in README.md and CHANGELOG.md
foreach ($doc in @("README.md", "CHANGELOG.md")) {
    $docPath = Join-Path $RepoRoot $doc
    if (Test-Path $docPath) {
        $text = Get-Content -Path $docPath -Raw -Encoding UTF8
        if ($text -match '[\uD83C-\uDBFF][\uDC00-\uDFFF]' -or $text -match '[\u2600-\u27BF]') {
            $Failures += "Emoji or dingbat symbol detected in $doc"
        }
    }
}

# 3. Scan tracked/source text files for personal Windows user paths or accidental secrets
$SourceFiles = Get-ChildItem -Path $RepoRoot -Recurse -File -ErrorAction SilentlyContinue | Where-Object {
    $_.FullName -notmatch '\\(target|build|\.gradle|\.git)\\' -and
    $_.Extension -in @(".rs", ".kt", ".java", ".xml", ".kts", ".toml", ".md", ".ps1", ".json", ".properties") -and
    $_.Name -ne "check-repo-hygiene.ps1" -and
    $_.Name -ne "Cargo.lock"
}
foreach ($f in $SourceFiles) {
    $content = Get-Content -Path $f.FullName -Raw -ErrorAction SilentlyContinue
    if (-not $content) { continue }
    if ($content -match '(?i)C:\\Users\\(?!Public|<user>|YourUser)[A-Za-z0-9 ._+-]+') {
        $Failures += "Personal Windows user path found in $($f.FullName.Substring($RepoRoot.Length + 1))"
    }
    if ($content -match '-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----') {
        $Failures += "Private key material found in $($f.FullName.Substring($RepoRoot.Length + 1))"
    }
}

if ($Failures.Count -gt 0) {
    Write-Output "HYGIENE CHECK FAILED:"
    foreach ($fail in $Failures) {
        Write-Output "  [FAIL] $fail"
    }
    exit 1
}

Write-Output "HYGIENE CHECK PASSED: No bloat, personal paths, secrets, AI files, or doc emojis found."
exit 0
