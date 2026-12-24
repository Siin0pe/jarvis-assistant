# Installs the built NSIS installer, then updates and uninstalls it while
# plugins started from the installation folder are left suspended, as a
# plugin Jarvis was starting when it was killed stays (`jarvis-process`), and
# while the folder holds the program of a plugin an earlier version shipped
# and this one does not. Fails when such a process survives, when a program
# or a file it held stays, or when the data folder and the models folder the
# user chose are not kept, or not deleted, as the uninstaller's choice says.
#
# It installs into Jarvis's default folder, `Jarvis` in the local application
# data folder, which is also Jarvis's data folder: it refuses to run where
# that folder exists, so it never deletes the data of a real installation.
#
#   pwsh .github/scripts/installer-lifecycle.ps1 <path to *-setup.exe>

param([Parameter(Mandatory = $true)][string]$Setup)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$dir = Join-Path $env:LOCALAPPDATA 'Jarvis'
if (Test-Path $dir) {
    throw "$dir exists: this check runs on a machine without Jarvis only"
}

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class Suspended {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct StartupInfo {
        public int cb; public string reserved, desktop, title;
        public int x, y, width, height, countX, countY, fill, flags;
        public short show, reserved2; public IntPtr reserved3, input, output, error;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInformation { public IntPtr process, thread; public int pid, tid; }

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessW(string application, string commandLine, IntPtr processAttributes,
        IntPtr threadAttributes, bool inheritHandles, uint flags, IntPtr environment, string directory,
        ref StartupInfo startup, out ProcessInformation information);

    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);

    // CREATE_SUSPENDED | CREATE_NO_WINDOW: the process exists, holds its
    // program open and runs none of it, as process-wrap leaves it before it
    // enters its job.
    public static int Start(string program) {
        var startup = new StartupInfo();
        startup.cb = Marshal.SizeOf(startup);
        ProcessInformation information;
        if (!CreateProcessW(program, "\"" + program + "\"", IntPtr.Zero, IntPtr.Zero, false,
                0x00000004 | 0x08000000, IntPtr.Zero, null, ref startup, out information)) {
            throw new Win32Exception(Marshal.GetLastWin32Error());
        }
        CloseHandle(information.thread);
        CloseHandle(information.process);
        return information.pid;
    }
}
'@

function Invoke-Program([string]$Program, [string[]]$Arguments) {
    $process = Start-Process -FilePath $Program -ArgumentList $Arguments -Wait -PassThru
    if ($process.ExitCode -ne 0) {
        throw "$Program $Arguments ended with $($process.ExitCode)"
    }
}

# The plugins' programs, which Tauri writes beside Jarvis's.
function Get-PluginPrograms {
    $programs = @(Get-ChildItem -Path $dir -Filter 'jarvis-*.exe' |
        Where-Object { $_.Name -ne 'jarvis-shell.exe' } |
        ForEach-Object { $_.FullName })
    if ($programs.Count -eq 0) {
        throw "no plugin program in $dir"
    }
    return $programs
}

# The program of a plugin an earlier version shipped and this one does not:
# a copy of a shipped one, under a name no version ships.
function Add-RetiredPlugin {
    $retired = Join-Path $dir 'jarvis-retired.exe'
    Copy-Item -Path (Get-PluginPrograms)[0] -Destination $retired
    return $retired
}

function Start-SuspendedPlugins {
    return @(Get-PluginPrograms | ForEach-Object { [Suspended]::Start($_) })
}

function Assert-Ended([int[]]$Ids, [string]$Step) {
    $left = @($Ids | Where-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue })
    if ($left.Count -gt 0) {
        throw "$Step left the processes $($left -join ', ') running"
    }
}

function Assert-Exists([string]$Path) {
    if (-not (Test-Path $Path)) { throw "$Path is missing" }
}

function Assert-Missing([string]$Path) {
    if (Test-Path $Path) { throw "$Path is still there" }
}

# Waits for any transient handle on $Path (for example Windows Defender
# scanning a freshly written executable on the CI runner) to close before
# NSIS's `CheckIfAppIsRunning` queries Restart Manager, which aborts with
# exit code 2 on an elevated reader with no retry. Opens read-only with
# FileShare.None so closing the probe does not trigger a new on-write scan.
function Wait-FileUnlocked([string]$Path, [int]$TimeoutSeconds = 15) {
    $deadline = [DateTime]::UtcNow.AddSeconds($TimeoutSeconds)
    while ($true) {
        try {
            $stream = [System.IO.File]::Open(
                $Path,
                [System.IO.FileMode]::Open,
                [System.IO.FileAccess]::Read,
                [System.IO.FileShare]::None
            )
            $stream.Dispose()
            return
        } catch [System.IO.IOException] {
            if ([DateTime]::UtcNow -ge $deadline) {
                throw "$Path stayed locked for $TimeoutSeconds s: $($_.Exception.Message)"
            }
            Start-Sleep -Milliseconds 200
        }
    }
}

# The uninstaller runs in place with `_?=` and is waited for; it cannot
# delete its own program, the one file left.
function Invoke-Uninstaller([string[]]$Arguments) {
    Wait-FileUnlocked (Join-Path $dir 'jarvis-shell.exe')
    Invoke-Program (Join-Path $dir 'uninstall.exe') ($Arguments + "_?=$dir")
}

Write-Output 'Install'
Invoke-Program $Setup @('/S')
Assert-Exists (Join-Path $dir 'jarvis-shell.exe')

Write-Output 'Update over suspended plugins, one of them retired'
$retired = Add-RetiredPlugin
$ids = Start-SuspendedPlugins
Wait-FileUnlocked (Join-Path $dir 'jarvis-shell.exe')
Invoke-Program $Setup @('/S')
Assert-Ended $ids 'the update'
Assert-Missing $retired
Assert-Exists (Join-Path $dir 'jarvis-shell.exe')

Write-Output 'Uninstall, keeping the data'
$models = Join-Path $dir 'models'
New-Item -ItemType Directory -Path $models | Out-Null
Set-Content -Path (Join-Path $models 'model.gguf') -Value 'model'
Set-Content -Path (Join-Path $dir 'config.toml') -Value 'setting = 1'
$null = Add-RetiredPlugin
$programs = Get-PluginPrograms
$ids = Start-SuspendedPlugins
Invoke-Uninstaller @('/S')
Assert-Ended $ids 'the uninstaller'
foreach ($program in $programs + (Join-Path $dir 'jarvis-shell.exe')) {
    Assert-Missing $program
}
Assert-Exists (Join-Path $models 'model.gguf')
Assert-Exists (Join-Path $dir 'config.toml')

Write-Output 'Uninstall, deleting the data and the models folder the user chose'
Invoke-Program $Setup @('/S')
# As `DataDir::create` writes it (`jarvis-storage`): UTF-16LE, a BOM, a line end.
$chosen = Join-Path ([System.IO.Path]::GetTempPath()) "jarvis-chosen-$PID"
$chosenModels = Join-Path $chosen 'Jarvis\models'
New-Item -ItemType Directory -Path $chosenModels | Out-Null
Set-Content -Path (Join-Path $chosenModels 'model.gguf') -Value 'model'
Set-Content -Path (Join-Path $chosen 'mine.txt') -Value 'mine'
[System.IO.File]::WriteAllText((Join-Path $dir 'models-folder.txt'), "$chosenModels`r`n", [System.Text.Encoding]::Unicode)
$null = Add-RetiredPlugin
$ids = Start-SuspendedPlugins
Invoke-Uninstaller @('/S', '/DELETEAPPDATA')
Assert-Ended $ids 'the uninstaller'
$left = @(Get-ChildItem -Path $dir -Recurse -Force -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -ne (Join-Path $dir 'uninstall.exe') } |
    ForEach-Object { $_.FullName })
if ($left.Count -gt 0) {
    throw "the uninstaller left $($left -join ', ')"
}
Remove-Item -Path $dir -Recurse -Force
Assert-Missing (Join-Path $chosen 'Jarvis')
Assert-Exists (Join-Path $chosen 'mine.txt')
Remove-Item -Path $chosen -Recurse -Force

Write-Output 'The installer stops the plugins and deletes the retired ones, and the uninstaller keeps or deletes the data as asked'
