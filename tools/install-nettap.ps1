<#
.SYNOPSIS
    Installs (or removes) the fleet aquarium's nettap helper as a SYSTEM scheduled task.

.DESCRIPTION
    nettap reads Windows' kernel network events (ETW), which needs admin rights, and writes bytes/s
    per process to %ProgramData%\FleetAquarium\nettap.json every 2 s. The aquarium reads that file
    as a normal user, so it never has to run elevated.

    The exe is copied to "C:\Program Files\FleetAquarium", which only administrators can write to.
    A SYSTEM task must never run a binary from a user-writable folder (anyone able to replace it
    would get SYSTEM).

    Run from an elevated PowerShell:
        powershell -ExecutionPolicy Bypass -File tools\install-nettap.ps1 -Exe <path to nettap.exe>
        powershell -ExecutionPolicy Bypass -File tools\install-nettap.ps1 -Uninstall
#>
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\release\nettap.exe'),
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
$task = 'FleetAquariumNetTap'
$dir = Join-Path $env:ProgramFiles 'FleetAquarium'
$dest = Join-Path $dir 'nettap.exe'

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { throw 'Run this from an elevated PowerShell (Run as administrator).' }

if (Get-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $task -ErrorAction SilentlyContinue
    Unregister-ScheduledTask -TaskName $task -Confirm:$false
}
Get-Process nettap -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $dest } | Stop-Process -Force
& logman stop FleetAquariumNetTap -ets 2>$null | Out-Null

if ($Uninstall) {
    Remove-Item $dest -ErrorAction SilentlyContinue
    Remove-Item (Join-Path $env:ProgramData 'FleetAquarium\nettap.json') -ErrorAction SilentlyContinue
    "Removed $task."
    return
}

if (-not (Test-Path $Exe)) { throw "nettap.exe not found at $Exe" }
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item $Exe $dest -Force
New-Item -ItemType Directory -Force (Join-Path $env:ProgramData 'FleetAquarium') | Out-Null

$action = New-ScheduledTaskAction -Execute $dest
$trigger = New-ScheduledTaskTrigger -AtStartup
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 999 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable
Register-ScheduledTask -TaskName $task -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'Fleet aquarium: per-process network bytes/s from kernel ETW events, written to %ProgramData%\FleetAquarium\nettap.json' | Out-Null
Start-ScheduledTask -TaskName $task
Start-Sleep 5
$f = Join-Path $env:ProgramData 'FleetAquarium\nettap.json'
if (Test-Path $f) { "Installed $task; $f updated $((Get-Item $f).LastWriteTime)." } else { "Installed $task, but $f has not appeared yet: check Task Scheduler." }
