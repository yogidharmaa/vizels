param([int]$Seconds = 60)
$cores = [Environment]::ProcessorCount
function Get-VizelsProcs {
  $main = Get-CimInstance Win32_Process -Filter "Name='vizels.exe'"
  $web  = Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
          Where-Object { $_.CommandLine -like '*com.yogidharma.vizels*' }
  @($main) + @($web) | Where-Object { $_ } | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
}
$prev = @{}; $rows = @()
for ($i = 0; $i -le $Seconds; $i++) {
  $ps = Get-VizelsProcs
  $cpu = 0
  foreach ($p in $ps) {
    $t = $p.TotalProcessorTime.TotalMilliseconds
    if ($prev.ContainsKey($p.Id)) { $cpu += $t - $prev[$p.Id] }
    $prev[$p.Id] = $t
  }
  $mem = ($ps | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
  $pct = [math]::Round($cpu / 10 / $cores, 2)
  if ($i -gt 0) {
    $rows += [pscustomobject]@{ Detik = $i; Proses = $ps.Count; 'CPU %' = $pct; 'RAM MB' = [math]::Round($mem, 1) }
    "{0,3}s  proses={1}  CPU={2,5}%  RAM={3,6} MB" -f $i, $ps.Count, $pct, [math]::Round($mem, 1)
  }
  Start-Sleep -Seconds 1
}
$rows | Export-Csv perf.csv -NoTypeInformation
"Rata-rata CPU: {0}%   RAM maks: {1} MB" -f [math]::Round(($rows | Measure-Object 'CPU %' -Average).Average, 2), ($rows | Measure-Object 'RAM MB' -Maximum).Maximum