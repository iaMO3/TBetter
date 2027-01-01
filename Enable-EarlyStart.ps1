# Start the installed copy as the current signed-in user, without a second Run entry.
[CmdletBinding()]
param([switch]$Restore)
$ErrorActionPreference = 'Stop'
$who = [Security.Principal.WindowsIdentity]::GetCurrent()
$sid = $who.User.Value
$name = "TBetter - $sid"
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Smooth\smooth.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { $exe = Join-Path $env:LOCALAPPDATA 'Programs\TBetter\TBetter.exe' }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$key = 'HKCU:\Software\TBetter\SignIn'
# Respect the existing registration until the owner changes startup mode.
$legacyKey = 'HKCU:\Software\Smooth\SignIn'
if (!(Get-ItemProperty -LiteralPath $key -Name Task -ErrorAction SilentlyContinue) -and
    (Get-ItemProperty -LiteralPath $legacyKey -Name Task -ErrorAction SilentlyContinue)) { $key = $legacyKey }
$runName = 'TBetter'
if (!(Get-ItemProperty -LiteralPath $run -Name $runName -ErrorAction SilentlyContinue) -and
    (Get-ItemProperty -LiteralPath $run -Name 'Smooth' -ErrorAction SilentlyContinue)) { $runName = 'Smooth' }
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) {throw 'Install TBetter first.'}
$svc = New-Object -ComObject Schedule.Service
$svc.Connect()
$root = $svc.GetFolder('\')
$prior = (Get-ItemProperty -LiteralPath $key -Name Task -ErrorAction SilentlyContinue).Task
if ($prior -eq "Smooth Enhanced - $sid") { $name = $prior }
if ($Restore) {
    if ($prior -ne $name) { throw 'No early start registered for this user.' }
    New-ItemProperty -LiteralPath $run -Name $runName -Value ('"' + $exe + '"') -PropertyType String -Force | Out-Null
    Remove-ItemProperty -LiteralPath $key -Name Task
    $root.DeleteTask($name,0)
    return
}
if ($prior) { throw 'Early start already configured. Use -Restore first.' }
$previous = (Get-ItemProperty -LiteralPath $run -Name $runName -ErrorAction SilentlyContinue).$runName
if ($previous -and $previous.Trim('"') -ne $exe) {throw 'Another startup path is configured.'}
$task = $svc.NewTask(0)
$task.RegistrationInfo.Description = 'Start TBetter at sign-in. Turn off Start with Windows in TBetter to remove this task.'
$task.RegistrationInfo.Author = $who.Name
$task.Principal.UserId = $sid
$task.Principal.LogonType = 3
$task.Principal.RunLevel = 0
$task.Settings.DisallowStartIfOnBatteries = $false
$task.Settings.StopIfGoingOnBatteries = $false
$task.Settings.ExecutionTimeLimit = 'PT0S'
$task.Settings.Priority = 5
$task.Settings.MultipleInstances = 2
$trigger = $task.Triggers.Create(9)
$trigger.UserId = $sid
$trigger.Delay = 'PT0S'
$action = $task.Actions.Create(0)
$action.Path = $exe
$action.Arguments = '--sign-in'
$action.WorkingDirectory = Split-Path -Parent $exe
# TASK_CREATE, TASK_LOGON_INTERACTIVE_TOKEN. Never overwrite an existing task.
$registered = $root.RegisterTaskDefinition($name,$task,2,$sid,$null,3,$null)
try {
    if (!$registered.Enabled -or $registered.Definition.Actions.Item(1).Path -ne $exe) {throw 'Task validation failed.'}
    if (!(Test-Path -LiteralPath $key)) {New-Item -Path $key -Force | Out-Null}
    New-ItemProperty -LiteralPath $key -Name Task -Value $name -PropertyType String -Force | Out-Null
    if ($previous) {Remove-ItemProperty -LiteralPath $run -Name $runName}
} catch {
    Remove-ItemProperty -LiteralPath $key -Name Task -ErrorAction SilentlyContinue
    $root.DeleteTask($name,0)
    throw
}
