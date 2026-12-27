# Pilnuje, ile limitu planu Claude zużywają zadania z PhotoSelector.
# Procent podaje sam Claude Code w pasku stanu. Skrypt niczego nie wysyła i nie zna danych logowania.
param([string]$co = 'pasek')
$ErrorActionPreference = 'Stop'
$utf = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = $utf
$stan = Join-Path $PSScriptRoot 'stan'
[void][IO.Directory]::CreateDirectory($stan)

function Wczytaj($nazwa) {
  $plik = Join-Path $stan $nazwa
  if (-not (Test-Path -LiteralPath $plik)) { return $null }
  try { return [IO.File]::ReadAllText($plik) | ConvertFrom-Json } catch { return $null }
}
function Zapisz($nazwa, $dane) {
  $plik = Join-Path $stan $nazwa
  $nowy = "$plik.$PID"
  [IO.File]::WriteAllText($nowy, ($dane | ConvertTo-Json -Depth 5), $utf)
  Move-Item -LiteralPath $nowy -Destination $plik -Force
}
function Teraz { [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() }

$wejscie = (New-Object IO.StreamReader ([Console]::OpenStandardInput()), $utf).ReadToEnd()
try { $dane = $wejscie | ConvertFrom-Json } catch { $dane = $null }
$okna = @(
  @{ klucz = 'five_hour'; limit = 'limit_5_godzin'; nazwa = 'limitu 5 godzin' },
  @{ klucz = 'seven_day'; limit = 'limit_tygodnia'; nazwa = 'limitu tygodnia' }
)

# pasek stanu: zapamiętuje zużycie, które podał Claude Code
if ($co -eq 'pasek') {
  $r = $dane.rate_limits
  if ($r) {
    $z = @{ czas = (Teraz) }
    foreach ($o in $okna) {
      $w = $r.($o.klucz)
      if ($w -and $null -ne $w.used_percentage) { $z[$o.klucz] = @{ procent = [double]$w.used_percentage; koniec = [long]$w.resets_at } }
    }
    Zapisz 'limit.json' $z
    $t = @()
    if ($z.five_hour) { $t += "5 godzin: $([Math]::Round($z.five_hour.procent))%" }
    if ($z.seven_day) { $t += "tydzień: $([Math]::Round($z.seven_day.procent))%" }
    Write-Output ('PhotoSelector, zużycie planu ' + ($t -join ', '))
  } else { Write-Output 'PhotoSelector' }
  exit 0
}

# Zużycie zadań rośnie tylko między porcjami, więc zwykła rozmowa i inna praca się do niego nie wliczają.
function Dolicz($limit, $licz) {
  $suma = Wczytaj 'zuzycie.json'
  $nowe = @{}
  foreach ($o in $okna) {
    $w = $limit.($o.klucz)
    if (-not $w) { continue }
    $s = if ($suma) { $suma.($o.klucz) } else { $null }
    # nowe okno limitu zaczyna się od zera; Claude podaje jego koniec z dokładnością do kilku minut
    $to = $s -and ([Math]::Abs([long]$s.koniec - [long]$w.koniec) -lt 900)
    $zadania = if ($to) { [double]$s.zadania } else { 0.0 }
    if ($to -and $licz) { $zadania += [Math]::Max(0.0, [double]$w.procent - [double]$s.ostatnio) }
    $nowe[$o.klucz] = @{ koniec = [long]$w.koniec; ostatnio = [double]$w.procent; zadania = $zadania }
  }
  Zapisz 'zuzycie.json' $nowe
  return $nowe
}

$limit = Wczytaj 'limit.json'
$znany = $limit -and $limit.five_hour -and ((Teraz) - [long]$limit.czas) -lt 1800
if ($co -eq 'start') {
  Zapisz 'praca.json' @{ porcje = 0 }
  if ($znany) { [void](Dolicz $limit $false) }
  exit 0
}
if ($co -eq 'koniec') {
  $p = Wczytaj 'praca.json'
  if ($znany -and $p -and $p.porcje -gt 0) { [void](Dolicz $limit $true) }
  exit 0
}

# przed porcją: wolno albo nie
if ($dane.tool_input.subagent_type -notin @('ocena-porcji', 'przerobka-porcji', 'wybor-porcji')) { exit 0 }
function Odmow($powod) {
  $o = @{ hookSpecificOutput = @{ hookEventName = 'PreToolUse'; permissionDecision = 'deny'; permissionDecisionReason = $powod } }
  Write-Output ($o | ConvertTo-Json -Depth 5 -Compress)
  exit 0
}
try {
  $u = [IO.File]::ReadAllText((Join-Path (Split-Path $PSScriptRoot) 'ustawienia.json')) | ConvertFrom-Json
  $p = Wczytaj 'praca.json'
  $porcje = if ($p) { [int]$p.porcje } else { 0 }
  if ($znany) {
    $z = Dolicz $limit ($porcje -gt 0)
    foreach ($o in $okna) {
      if (-not $z[$o.klucz]) { continue }
      $wolno = [double]$u.($o.limit)
      if ($z[$o.klucz].zadania -ge $wolno) { Odmow "Próg z PhotoSelector: zadania zużyły już $([Math]::Round($z[$o.klucz].zadania))% $($o.nazwa), a wolno $wolno%. Zakończ i powiedz o tym użytkownikowi." }
      # tuż przed końcem limitu nie zaczynamy, żeby praca nie przeszła na płatne użycie
      if ($z[$o.klucz].ostatnio -ge 95) { Odmow "Zużyto już $([Math]::Round($z[$o.klucz].ostatnio))% $($o.nazwa) całego planu. Zakończ, żeby nie wejść w dopłaty, i powiedz o tym użytkownikowi." }
    }
  } elseif ($porcje -ge 3) {
    Odmow 'Claude Code nie podał zużycia planu, więc po trzech porcjach robimy przerwę. Zakończ, poproś użytkownika o sprawdzenie zużycia poleceniem /usage i powiedz, że to samo polecenie dokończy resztę.'
  }
  Zapisz 'praca.json' @{ porcje = $porcje + 1 }
  exit 0
} catch {
  Odmow "Nie udało się sprawdzić limitu, więc porcja nie ruszyła: $($_.Exception.Message)"
}
