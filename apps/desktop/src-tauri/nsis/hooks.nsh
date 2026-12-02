; 卸载前恢复系统光标；删除数据按卸载器的「删除应用数据」选项执行。
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\CraftSharp.exe" --restore-cursors'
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
