; Hooks of the NSIS installer (Tauri's `bundle.windows.nsis.installerHooks`).
;
; The macros below expand inside Tauri's `Section Install` and
; `Section Uninstall`, where `CheckIfAppIsRunning` (Tauri's `process.nsh`),
; LogicLib, `$UpdateMode` and `$DeleteAppDataCheckboxState` are defined.

; Bytes given to `K32EnumProcesses`: 16384 process ids of 4 bytes, more than a
; desktop session runs.
!define JARVIS_PROCESS_IDS_BYTES 65536

; `PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE`
; (https://learn.microsoft.com/windows/win32/procthread/process-security-and-access-rights).
!define JARVIS_PROCESS_ACCESS 0x00101001

; Milliseconds the hook waits for a stopped process to end, so that the files
; it held are free when the installer writes or deletes them.
!define JARVIS_PROCESS_END_MS 5000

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
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro JARVIS_STOP_INSTALLATION_PROCESSES
  !insertmacro JARVIS_DELETE_PROGRAMS
!macroend

; Tauri's "Delete app data" box (`$(deleteAppData)`), unchecked unless the
; uninstaller runs with `/DELETEAPPDATA`, also deletes Jarvis's data folder:
; models, history, settings and logs. It is `Jarvis` in the local application
; data folder (`APP_FOLDER` of `jarvis-storage/src/paths.rs`), which is also
; the installation folder of a per-user installation. Tauri's own step
; deletes the WebView's folder, named after the bundle identifier. An update
; keeps everything.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    SetShellVarContext current
    ${If} $LOCALAPPDATA != ""
      RMDir /r "$LOCALAPPDATA\Jarvis"
    ${EndIf}
  ${EndIf}
!macroend
