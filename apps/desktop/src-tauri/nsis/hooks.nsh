; 卸载前只回滚本应用设置的光标方案；用户自己的光标保持不动。
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\CraftSharp.exe" --cleanup-cursors'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\CraftSharp.exe.old*"
  Delete "$INSTDIR\CraftSharp.exe.icon-new"
  ${If} $UpdateMode <> 1
    RMDir /r "$INSTDIR\assets"
    ${If} $DeleteAppDataCheckboxState = 1
      RMDir /r "$INSTDIR\data"
      SetShellVarContext current
      RMDir /r "$APPDATA\CraftSharp"
      RMDir /r "$APPDATA\com.craftsharp.desktop"
    ${EndIf}
  ${EndIf}
  RMDir "$INSTDIR"
!macroend
