; Hooks of the NSIS installer (Tauri's `bundle.windows.nsis.installerHooks`).

; The plugins' folder (`plugins/` of the resources, ADR-0077) holds the
; plugins of the version installed and nothing else: an update copies over
; the earlier version's files and deletes none, so a plugin folder that
; version shipped would be read at the next start. The folder is emptied
; before this version's plugins are copied into it.
!macro NSIS_HOOK_PREINSTALL
  StrCmp $INSTDIR "" +3
  IfFileExists "$INSTDIR\plugins\*.*" 0 +2
  RMDir /r "$INSTDIR\plugins"
!macroend
