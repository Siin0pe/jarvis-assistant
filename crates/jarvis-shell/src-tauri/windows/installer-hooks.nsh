; Hooks of the NSIS installer (Tauri's `bundle.windows.nsis.installerHooks`).
;
; The macros below expand inside Tauri's `Section Install` and
; `Section Uninstall`, where `CheckIfAppIsRunning` (Tauri's `process.nsh`),
; LogicLib, `$UpdateMode` and `$DeleteAppDataCheckboxState` are defined.

; `TrimNewLines`, NSIS's own.
!include TextFunc.nsh

; Bytes given to `K32EnumProcesses`: 16384 process ids of 4 bytes, more than a
; desktop session runs.
!define JARVIS_PROCESS_IDS_BYTES 65536

; `PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE`
; (https://learn.microsoft.com/windows/win32/procthread/process-security-and-access-rights).
!define JARVIS_PROCESS_ACCESS 0x00101001

; Milliseconds the hook waits for a stopped process to end, so that the files
; it held are free when the installer writes or deletes them.
!define JARVIS_PROCESS_END_MS 5000

; The wait for a program that holds Jarvis's open: how often it asks, in
; milliseconds, and how many times: 15 s of waits, about 20 s with the
; questions themselves (`docs/rules/numbers.md`).
!define JARVIS_PROGRAM_FREE_POLL_MS 200
!define JARVIS_PROGRAM_FREE_TRIES 75

; Waits while Jarvis's program is held open by a process the Restart Manager
; cannot close, as an antivirus reading a program just written.
;
; Tauri's `CheckIfAppIsRunning` asks the Restart Manager once, and gives up at
; the first such process: the installation or the uninstallation ends with
; code 2. A process it can close, as Jarvis itself, has no reboot reason
; (`RM_REBOOT_REASON`) and is left to that check, with no wait. Past the last
; try the check runs all the same, and says what is wrong.
!macro JARVIS_WAIT_PROGRAM_FREE
  Push $0
  Push $1
  Push $2
  Push $3
  Push $R0
  Push $R1

  StrCpy $R1 0
  ${DoWhile} $R1 < ${JARVIS_PROGRAM_FREE_TRIES}
    ; Why the file cannot be freed; 0 when it can, or when nothing holds it.
    StrCpy $3 0
    !insertmacro RestartManager_StartSession $R0
    ${If} $R0 != ""
      !insertmacro RestartManager_RegisterFile $R0 "$INSTDIR\${MAINBINARYNAME}.exe"
      ${If} $0 = 0
        System::Call 'RSTRTMGR::RmGetList(i $R0, *i .r1, *i .r2, p 0, *i .r3) i .r0'
      ${EndIf}
      !insertmacro RestartManager_EndSession $R0
    ${EndIf}
    ${If} $3 = 0
      ${ExitDo}
    ${EndIf}
    Sleep ${JARVIS_PROGRAM_FREE_POLL_MS}
    IntOp $R1 $R1 + 1
  ${Loop}

  Pop $R1
  Pop $R0
  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

; Stops every process started from the installation folder, before the
; installer replaces its files or the uninstaller deletes them.
;
; Jarvis first, through Tauri's own check: it asks the user, or stops Jarvis
; in silent and passive mode, and Jarvis stopped starts no plugin again. Then
; every process whose program lies in `$INSTDIR`: a plugin, the model server,
; and a plugin that Jarvis was starting when it was killed. That one stays
; suspended outside the job that would have ended it with Jarvis
; (`jarvis-process`), holds its program open, and has no path in WMI or
; `Get-Process`: `QueryFullProcessImageNameW` reads it from the kernel.
;
; `$INSTDIR` and each program's path are compared in their long form,
; case-insensitively (`==` of LogicLib). The installer's own process is
; skipped: an uninstaller run with `_?=` runs from `$INSTDIR`.
!macro JARVIS_STOP_INSTALLATION_PROCESSES
  !insertmacro JARVIS_WAIT_PROGRAM_FREE
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  Push $R0
  Push $R1
  Push $R2
  Push $R3
  Push $R4
  Push $R5
  Push $R6
  Push $R7
  Push $R8
  Push $R9

  ; A folder that does not exist runs nothing.
  System::Call 'kernel32::GetLongPathNameW(w "$INSTDIR", w .R0, i ${NSIS_MAX_STRLEN}) i .R1'
  ${If} $R1 <> 0
  ${AndIf} $R1 < ${NSIS_MAX_STRLEN}
    StrCpy $R9 $R0 "" -1
    ${If} $R9 != "\"
      StrCpy $R0 "$R0\"
    ${EndIf}
    StrLen $R1 $R0

    System::Call 'kernel32::GetCurrentProcessId() i .R5'
    System::Alloc ${JARVIS_PROCESS_IDS_BYTES}
    Pop $R2
    System::Call 'kernel32::K32EnumProcesses(p R2, i ${JARVIS_PROCESS_IDS_BYTES}, *i .R3) i .R9'
    ${If} $R9 <> 0
      IntOp $R3 $R3 / 4
      StrCpy $R4 0
      ${DoWhile} $R4 < $R3
        IntOp $R6 $R4 * 4
        IntPtrOp $R6 $R2 + $R6
        System::Call '*$R6(i .R6)'
        ${If} $R6 <> 0
        ${AndIf} $R6 <> $R5
          System::Call 'kernel32::OpenProcess(i ${JARVIS_PROCESS_ACCESS}, i 0, i R6) p .R7'
          ${If} $R7 != 0
            System::Call 'kernel32::QueryFullProcessImageNameW(p R7, i 0, w .R8, *i ${NSIS_MAX_STRLEN}) i .R9'
            ${If} $R9 <> 0
              StrCpy $R9 $R8 $R1
              ${If} $R9 == $R0
                System::Call 'kernel32::TerminateProcess(p R7, i 1)'
                System::Call 'kernel32::WaitForSingleObject(p R7, i ${JARVIS_PROCESS_END_MS})'
              ${EndIf}
            ${EndIf}
            System::Call 'kernel32::CloseHandle(p R7)'
          ${EndIf}
        ${EndIf}
        IntOp $R4 $R4 + 1
      ${Loop}
    ${EndIf}
    System::Free $R2
  ${EndIf}

  Pop $R9
  Pop $R8
  Pop $R7
  Pop $R6
  Pop $R5
  Pop $R4
  Pop $R3
  Pop $R2
  Pop $R1
  Pop $R0
!macroend

; Jarvis's program and each plugin's MCP server, which Tauri writes beside
; it (ADR-0077), lie in `$INSTDIR` under names that start with `jarvis-`. An
; update copies over the earlier version's files and deletes none, and the
; uninstaller deletes the files of its own version only, so the program of a
; plugin that an earlier version shipped and this one does not would stay. Both delete every such program once the processes are
; stopped; the installer then copies this version's. Only the folder's top
; level is touched, never the data beside it.
!macro JARVIS_DELETE_PROGRAMS
  ${If} $INSTDIR != ""
    Delete "$INSTDIR\jarvis-*.exe"
  ${EndIf}
!macroend

; Both hooks end with the wait: Tauri runs its own check again right after
; them.
;
; The plugins' folder (`plugins/` of the resources, ADR-0077) holds the
; plugins of the version installed and nothing else, for the same reason: a
; plugin folder an earlier version shipped would be read at the next start.
; The folder is emptied before this version's plugins are copied into it.
!macro NSIS_HOOK_PREINSTALL
  !insertmacro JARVIS_STOP_INSTALLATION_PROCESSES
  !insertmacro JARVIS_DELETE_PROGRAMS
  StrCmp $INSTDIR "" +3
  IfFileExists "$INSTDIR\plugins\*.*" 0 +2
  RMDir /r "$INSTDIR\plugins"
  !insertmacro JARVIS_WAIT_PROGRAM_FREE
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro JARVIS_STOP_INSTALLATION_PROCESSES
  !insertmacro JARVIS_DELETE_PROGRAMS
  !insertmacro JARVIS_WAIT_PROGRAM_FREE
!macroend

; Removes the models folder the user moved out of the data folder: the
; pointer in the data folder, read before the data folder goes, names
; `<chosen>\Jarvis\models` in UTF-16LE (`MODELS_FOLDER_FILE` of
; `jarvis-storage/src/paths.rs`, ADR-0128). Only that folder, then its
; `Jarvis` parent when empty: other files of the chosen folder stay.
!macro JARVIS_DELETE_CHOSEN_MODELS
  Push $0
  Push $1
  Push $2
  Push $3

  StrCpy $0 ""
  ClearErrors
  FileOpen $3 "$LOCALAPPDATA\Jarvis\models-folder.txt" r
  ${IfNot} ${Errors}
    FileReadUTF16LE $3 $0
    FileClose $3
    ; The line is read with its end, which no comparison below expects.
    ${TrimNewLines} "$0" $0
  ${EndIf}
  ${If} $0 != ""
    ; An absolute path only: a drive (`C:\`) or a UNC share (`\\`).
    StrCpy $2 $0 2
    ${If} $2 != "\\"
      StrCpy $2 $0 1 1
      ${If} $2 == ":"
        StrCpy $2 $0 1 2
        ${If} $2 != "\"
          StrCpy $0 ""
        ${EndIf}
      ${Else}
        StrCpy $0 ""
      ${EndIf}
    ${EndIf}
  ${EndIf}
  ${If} $0 != ""
    ; `\Jarvis\models` is 14 characters; `\models` is 7.
    StrCpy $1 $0 "" -14
    ${If} $1 == "\Jarvis\models"
      StrLen $2 $0
      ${If} $2 > 14
        StrCpy $1 $0 -7
        RMDir /r "$0"
        RMDir "$1"
      ${EndIf}
    ${EndIf}
  ${EndIf}

  Pop $3
  Pop $2
  Pop $1
  Pop $0
!macroend

; Tauri's "Delete app data" box (`$(deleteAppData)`), unchecked unless the
; uninstaller runs with `/DELETEAPPDATA`, also deletes Jarvis's data folder:
; models, history, settings and logs. It is `Jarvis` in the local application
; data folder (`APP_FOLDER` of `jarvis-storage/src/paths.rs`), which is also
; the installation folder of a per-user installation. Tauri's own step
; deletes the WebView's folder, named after the bundle identifier. An update
; keeps everything. A models folder the user chose is read from the pointer
; before the data folder is removed, and only `<chosen>\Jarvis\models` then
; its empty `Jarvis` parent are deleted (ADR-0128).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    !insertmacro JARVIS_DELETE_CHOSEN_MODELS
    ${If} $LOCALAPPDATA != ""
      RMDir /r "$LOCALAPPDATA\Jarvis"
    ${EndIf}
  ${EndIf}
!macroend
