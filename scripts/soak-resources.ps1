#Requires -Version 7.0
<#
.SYNOPSIS
  Sample a NanoPrayer process and its Windows WebView2 descendants.
.DESCRIPTION
  Attach to one running build by PID. Write per-process and process-tree
  rows without launching or stopping the application.
.EXAMPLE
  pwsh -NoProfile -File ./scripts/soak-resources.ps1 -RootProcessId 1234 -DurationMin 240
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)]
  [ValidateRange(1, 2147483647)]
  [int]$RootProcessId,

  [ValidateRange(0.01, 10080.0)]
  [double]$DurationMin = 15,

  [ValidateRange(1, 3600)]
  [int]$IntervalSec = 30,

  [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$root = Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $RootProcessId" -Property ProcessId, CreationDate, Name
if (-not $root) {
  throw "Process $RootProcessId is not running."
}
if (-not $OutDir) {
  $OutDir = Join-Path (Split-Path -Parent $PSScriptRoot) "profiling-output"
}
$null = New-Item -ItemType Directory -Force -Path $OutDir
$stamp = Get-Date -Format "yyyyMMdd-HHmmss-fff"
$csvPath = Join-Path $OutDir "soak-$RootProcessId-$stamp.csv"

function Get-ProcessTree {
  param(
    [object[]]$Snapshot,
    [uint32]$RootId
  )

  $childrenByParent = @{}
  foreach ($entry in $Snapshot) {
    $parentId = [uint32]$entry.ParentProcessId
    if (-not $childrenByParent.ContainsKey($parentId)) {
      $childrenByParent[$parentId] = [System.Collections.Generic.List[object]]::new()
    }
    $childrenByParent[$parentId].Add($entry)
  }

  $pending = [System.Collections.Generic.Queue[object]]::new()
  $visited = [System.Collections.Generic.HashSet[uint32]]::new()
  $first = $Snapshot | Where-Object ProcessId -EQ $RootId
  $pending.Enqueue($first)
  $null = $visited.Add($RootId)
  $first

  while ($pending.Count -gt 0) {
    $parent = $pending.Dequeue()
    $parentId = [uint32]$parent.ProcessId
    foreach ($entry in $childrenByParent[$parentId]) {
      $entryId = [uint32]$entry.ProcessId
      if ($entry.CreationDate -ge $parent.CreationDate -and $visited.Add($entryId)) {
        $entry
        $pending.Enqueue($entry)
      }
    }
  }
}

$logicalProcessors = [System.Environment]::ProcessorCount
$currentCpu = @{}
$lastElapsed = $null
$clock = [Diagnostics.Stopwatch]::StartNew()
$duration = [TimeSpan]::FromMinutes($DurationMin)
Write-Host "Sampling $($root.Name) ($RootProcessId) and its descendants for $DurationMin minute(s)."

do {
  $snapshot = @(Get-CimInstance -ClassName Win32_Process -Property ProcessId, ParentProcessId, CreationDate, Name)
  $rootSample = $snapshot | Where-Object ProcessId -EQ $RootProcessId
  if (-not $rootSample -or $rootSample.CreationDate -ne $root.CreationDate) {
    Write-Warning "The selected process exited. Sampling ended."
    break
  }

  $lastCpu = $currentCpu
  $currentCpu = @{}
  $elapsed = $clock.Elapsed.TotalSeconds
  $timestamp = [DateTimeOffset]::UtcNow.ToString("o")
  $interval = if ($null -ne $lastElapsed) { $elapsed - $lastElapsed }
  $lastElapsed = $elapsed
  $rows = @(
    foreach ($entry in (Get-ProcessTree -Snapshot $snapshot -RootId $RootProcessId)) {
      try {
        $process = Get-Process -Id $entry.ProcessId -ErrorAction Stop
        $identity = "$($entry.ProcessId):$($entry.CreationDate.Ticks)"
        $cpuSeconds = $process.TotalProcessorTime.TotalSeconds
        $currentCpu[$identity] = $cpuSeconds
        $cpuPercent = if ($interval -gt 0 -and $lastCpu.ContainsKey($identity)) {
          [math]::Round(100 * ($cpuSeconds - $lastCpu[$identity]) / ($interval * $logicalProcessors), 4)
        }
        [pscustomobject]@{
          timestamp_utc = $timestamp
          scope = "process"
          root_pid = $RootProcessId
          process_name = $entry.Name
          process_id = $entry.ProcessId
          parent_process_id = $entry.ParentProcessId
          cpu_percent_of_host = $cpuPercent
          private_mib = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
          working_set_mib = [math]::Round($process.WorkingSet64 / 1MB, 2)
          handles = $process.HandleCount
          process_count = 1
          cpu_sampled_process_count = [int]($null -ne $cpuPercent)
        }
      } catch [Microsoft.PowerShell.Commands.ProcessCommandException] {
        # A child can exit between the process-tree snapshot and the counter read.
        Write-Verbose "Process $($entry.ProcessId) exited before sampling."
      } catch [System.InvalidOperationException] {
        Write-Verbose "Counters unavailable for process $($entry.ProcessId)."
      } catch [System.ComponentModel.Win32Exception] {
        Write-Verbose "Counters unavailable for process $($entry.ProcessId)."
      }
    }
  )

  $cpuRows = @($rows | Where-Object { $_.cpu_sampled_process_count -eq 1 })
  $total = [pscustomobject]@{
    timestamp_utc = $timestamp
    scope = "tree"
    root_pid = $RootProcessId
    process_name = $root.Name
    process_id = $null
    parent_process_id = $null
    cpu_percent_of_host = if ($cpuRows.Count) { [math]::Round(($cpuRows | Measure-Object -Property cpu_percent_of_host -Sum).Sum, 4) }
    private_mib = [math]::Round(($rows | Measure-Object -Property private_mib -Sum).Sum, 2)
    working_set_mib = [math]::Round(($rows | Measure-Object -Property working_set_mib -Sum).Sum, 2)
    handles = ($rows | Measure-Object -Property handles -Sum).Sum
    process_count = $rows.Count
    cpu_sampled_process_count = $cpuRows.Count
  }
  @($total) + $rows | Export-Csv -LiteralPath $csvPath -NoTypeInformation -Append

  $remainingMs = ($duration - $clock.Elapsed).TotalMilliseconds
  if ($remainingMs -gt 0) {
    Start-Sleep -Milliseconds ([int][math]::Min($IntervalSec * 1000, $remainingMs))
  }
} while ($clock.Elapsed -lt $duration)

if (-not (Test-Path -LiteralPath $csvPath)) {
  throw "No samples were captured."
}
Write-Host "CSV: $csvPath"
