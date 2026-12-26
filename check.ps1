<#
Sprawdza cały projekt: format, błędy, typy, znane podatności bibliotek i testy.

    .\check.ps1            wszystko
    .\check.ps1 -Fix       najpierw poprawia to, co da się poprawić samo
    .\check.ps1 -Quick     bez testów
    .\check.ps1 -Window    dodatkowo testy interfejsu, wymagają Chrome

Narzędzia pobiera raz do target\tools, w podanych niżej wersjach i z kontrolą sumy.
#>
param([switch]$Fix, [switch]$Quick, [switch]$Window)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location $PSScriptRoot
$tools = Join-Path $PSScriptRoot 'target\tools'
New-Item -ItemType Directory -Force $tools | Out-Null
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH += ";$env:USERPROFILE\.cargo\bin" }

function Get-Tool($name, $url, $sha, $check) {
    $dir = Join-Path $tools $name
    $done = Join-Path $dir "$($sha.Substring(0, 16)).ok"
    if (-not (Test-Path $done)) {
        Write-Host "Pobieram $name"
        if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
        New-Item -ItemType Directory -Force $dir | Out-Null
        $file = Join-Path $dir (Split-Path $url -Leaf)
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        Invoke-WebRequest -UseBasicParsing $url -OutFile $file
        if ((Get-FileHash $file -Algorithm SHA256).Hash -ne $sha) { Remove-Item $file; throw "${name}: zła suma kontrolna" }
        if ($file -notlike '*.exe') {
            & "$env:SystemRoot\System32\tar.exe" -xf $file -C $dir --strip-components=1
            if ($LASTEXITCODE) { throw "${name}: nie udało się rozpakować" }
            Remove-Item $file
        }
        New-Item -ItemType File $done | Out-Null
    }
    Join-Path $dir $check
}

$results = [ordered]@{}
function Invoke-Step($name, [scriptblock]$run) {
    Write-Host "`n== $name" -ForegroundColor Cyan
    $time = [Diagnostics.Stopwatch]::StartNew()
    if ($env:GITHUB_ACTIONS) {
        # na GitHubie koniec komunikatu trafia też do adnotacji, bo pełny dziennik widać dopiero po zalogowaniu
        $ErrorActionPreference = 'Continue'
        & $run 2>&1 | ForEach-Object { "$_" } | Tee-Object -Variable lines | Out-Host
        if ($LASTEXITCODE) {
            $text = "$name`n" + (($lines | Select-Object -Last 40) -join "`n")
            Write-Host ('::error::' + $text.Replace('%', '%25').Replace("`r", '').Replace("`n", '%0A'))
        }
    } else { & $run | Out-Host }
    $results[$name] = @(($LASTEXITCODE -eq 0), $time.Elapsed.TotalSeconds)
}

$tsc = Get-Tool 'typescript' 'https://registry.npmjs.org/@typescript/typescript-win32-x64/-/typescript-win32-x64-7.1.2.tgz' '8b337c0f12bdd65c6377bee8a9457e0f9ad5684d738601af0557de550f4b6b66' 'lib\tsc.exe'
$biome = Get-Tool 'biome' 'https://registry.npmjs.org/@biomejs/cli-win32-x64/-/cli-win32-x64-2.6.12.tgz' '9ff3a33fc7b01fa7fe084708199983c869cc3b7fab5e7256eae189768955f194' 'biome.exe'
$deny = Get-Tool 'cargo-deny' 'https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-pc-windows-msvc.tar.gz' '244ce1116e926a0c16dec32fffcaac92f6580c14768c8609c3be6861291d724c' 'cargo-deny.exe'

if ($Fix) {
    Invoke-Step 'Poprawki Biome' { & $biome lint --write }
    Invoke-Step 'Formatowanie Rusta' { cargo fmt --all }
}
Invoke-Step 'Format Rusta (rustfmt)' { cargo fmt --all --check }
Invoke-Step 'Typy interfejsu (TypeScript)' { & $tsc -p ui\jsconfig.json }
Invoke-Step 'Błędy interfejsu (Biome)' { & $biome lint --error-on-warnings }
Invoke-Step 'Biblioteki: podatności i licencje (cargo-deny)' { & $deny --all-features check }
Invoke-Step 'Błędy Rusta (Clippy)' { cargo clippy --workspace --all-targets --release --locked -- -D warnings }
if (-not $Quick) { Invoke-Step 'Testy Rusta' { cargo test --workspace --release --locked } }
if ($Window) {
    $node = Get-Tool 'node' 'https://nodejs.org/dist/v26.15.1/win-x64/node.exe' 'b1ace379282a421fdd144e7b4b6870bec23daba268f8919e3405b307d7c5500e' 'node.exe'
    Get-Tool 'node_modules\playwright' 'https://registry.npmjs.org/playwright/-/playwright-1.66.1.tgz' '572dae9215ae554dcb8356ca57ca636766ca7968bf0acee666156c06dc2af1c2' '' | Out-Null
    Get-Tool 'node_modules\playwright-core' 'https://registry.npmjs.org/playwright-core/-/playwright-core-1.66.1.tgz' '278b23535e0c0047aba3e773dc6733320afcc029d045664ee56b6e0d272ec743' '' | Out-Null
    $env:NODE_PATH = Join-Path $tools 'node_modules'
    # po kolei, bo zajęty procesor daje fałszywe błędy przekroczenia czasu
    foreach ($t in 'ui', 'many', 'library') { Invoke-Step "Testy interfejsu: $t" { & $node "tests\$t.cjs" } }
}

Write-Host "`nPodsumowanie" -ForegroundColor Cyan
foreach ($r in $results.GetEnumerator()) {
    Write-Host ('{0}  {1} ({2:N0} s)' -f $(if ($r.Value[0]) { 'OK  ' } else { 'BŁĄD' }), $r.Key, $r.Value[1]) -ForegroundColor $(if ($r.Value[0]) { 'Green' } else { 'Red' })
}
if ($results.Values | Where-Object { -not $_[0] }) { exit 1 }
exit 0
