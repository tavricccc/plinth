; Native current-user installation. Updater invocations use /S and /D=<installation directory>.
Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "Sections.nsh"
!include "FileFunc.nsh"

Name "Dayleaf"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\dayleaf"
InstallDirRegKey HKCU "Software\Dayleaf\dayleaf" "InstallDir"
Icon "${SOURCE}\dayleaf.ico"
UninstallIcon "${SOURCE}\dayleaf.ico"
VIProductVersion "${VIVERSION}"
VIAddVersionKey /LANG=1033 "ProductName" "Dayleaf"
VIAddVersionKey /LANG=1033 "FileDescription" "Dayleaf installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Dayleaf Contributors"
!ifdef SIGN_SCRIPT
  !uninstfinalize 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "${SIGN_SCRIPT}" -FilePath "%1"' = 0
!endif
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${SOURCE}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\dayleaf.exe"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

; The optional section that associates .md and .markdown with Dayleaf, and the optional section
; that lists Dayleaf under the remaining supported file types.
LangString MarkdownSection ${LANG_ENGLISH} "Associate Markdown files (.md, .markdown)"
LangString MarkdownSection ${LANG_SIMPCHINESE} "关联 Markdown 文件 (.md, .markdown)"
LangString MarkdownText ${LANG_ENGLISH} "Sets Dayleaf as the default program for .md and .markdown files and shows the Markdown document icon."
LangString MarkdownText ${LANG_SIMPCHINESE} "将 Dayleaf 设为 .md 和 .markdown 文件的默认打开程序并显示 Markdown 文档图标。"
LangString FileTypesSection ${LANG_ENGLISH} "Associate other file types"
LangString FileTypesSection ${LANG_SIMPCHINESE} "关联其他文件类型"
LangString FileTypesText ${LANG_ENGLISH} "Lists Dayleaf among the programs for other source and text files. A type opened with Dayleaf by default then shows its own document icon. Windows may ask once which program to use for these files."
LangString FileTypesText ${LANG_SIMPCHINESE} "把 Dayleaf 列为其他源代码和文本文件的可选程序。设为默认程序的类型会显示各自的文档图标。Windows 可能会询问一次用哪个程序打开这些文件。"

; Explorer context menu labels, in the installer's language.
LangString OpenFileVerb ${LANG_ENGLISH} "Open with Dayleaf"
LangString OpenFileVerb ${LANG_SIMPCHINESE} "通过 Dayleaf 打开"
LangString OpenFolderVerb ${LANG_ENGLISH} "Open in Dayleaf"
LangString OpenFolderVerb ${LANG_SIMPCHINESE} "在 Dayleaf 中打开"

; Types dayleaf can open, listed under Applications\dayleaf.exe\SupportedTypes: dayleaf appears in
; "Open with" > "Choose another app" for them. Nothing is written under the types themselves unless
; the optional file types section is selected, so Windows keeps their default program and icon and
; does not ask which program to use; scripts still run on double-click. Keep this list the same as
; FileTypes in installer.wxs.
; Registry keys ignore case; upper case gives the "JSON File" name the shell shows for a type.
; The second argument names the type's document icon in the icons folder (release/windows/icons).
!macro ForEachFileType Action
  !insertmacro ${Action} ASTRO markup
  !insertmacro ${Action} BASH script
  !insertmacro ${Action} C c
  !insertmacro ${Action} CC c
  !insertmacro ${Action} CFG config
  !insertmacro ${Action} CJS javascript
  !insertmacro ${Action} CLJ code
  !insertmacro ${Action} CONF config
  !insertmacro ${Action} CPP c
  !insertmacro ${Action} CS code
  !insertmacro ${Action} CSS style
  !insertmacro ${Action} CSV table
  !insertmacro ${Action} CXX c
  !insertmacro ${Action} DART code
  !insertmacro ${Action} ENV config
  !insertmacro ${Action} ERL code
  !insertmacro ${Action} EX code
  !insertmacro ${Action} EXS code
  !insertmacro ${Action} FISH script
  !insertmacro ${Action} FS code
  !insertmacro ${Action} GO go
  !insertmacro ${Action} GQL code
  !insertmacro ${Action} GRADLE code
  !insertmacro ${Action} GRAPHQL code
  !insertmacro ${Action} H c
  !insertmacro ${Action} HH c
  !insertmacro ${Action} HPP c
  !insertmacro ${Action} HS code
  !insertmacro ${Action} HTM markup
  !insertmacro ${Action} HTML markup
  !insertmacro ${Action} INI config
  !insertmacro ${Action} JAVA code
  !insertmacro ${Action} JS javascript
  !insertmacro ${Action} JSON json
  !insertmacro ${Action} JSON5 json
  !insertmacro ${Action} JSONC json
  !insertmacro ${Action} JSX javascript
  !insertmacro ${Action} KT code
  !insertmacro ${Action} KTS code
  !insertmacro ${Action} LESS style
  !insertmacro ${Action} LOG text
  !insertmacro ${Action} LUA code
  !insertmacro ${Action} M code
  !insertmacro ${Action} MARKDOWN markdown
  !insertmacro ${Action} MD markdown
  !insertmacro ${Action} MJS javascript
  !insertmacro ${Action} MM code
  !insertmacro ${Action} PHP code
  !insertmacro ${Action} PL code
  !insertmacro ${Action} PROTO code
  !insertmacro ${Action} PS1 script
  !insertmacro ${Action} PSM1 script
  !insertmacro ${Action} PY python
  !insertmacro ${Action} PYI python
  !insertmacro ${Action} R code
  !insertmacro ${Action} RB code
  !insertmacro ${Action} RS rust
  !insertmacro ${Action} SASS style
  !insertmacro ${Action} SCALA code
  !insertmacro ${Action} SCSS style
  !insertmacro ${Action} SH script
  !insertmacro ${Action} SQL code
  !insertmacro ${Action} SVELTE markup
  !insertmacro ${Action} SWIFT code
  !insertmacro ${Action} TF code
  !insertmacro ${Action} TOML config
  !insertmacro ${Action} TS typescript
  !insertmacro ${Action} TSV table
  !insertmacro ${Action} TSX typescript
  !insertmacro ${Action} TXT text
  !insertmacro ${Action} VUE markup
  !insertmacro ${Action} XML markup
  !insertmacro ${Action} YAML config
  !insertmacro ${Action} YML config
  !insertmacro ${Action} ZIG code
  !insertmacro ${Action} ZSH script
!macroend

; Types earlier versions registered: unregistered on install and uninstall, so upgrading also repairs
; them. Installing over an older version leaves its registry entries for types no longer listed.
!macro ForEachRetiredFileType Action
  !insertmacro ${Action} BAT file
  !insertmacro ${Action} CMD file
!macroend

; Markdown extensions associated by default (controlled by SEC_MARKDOWN).
!macro ForEachMarkdownType Action
  !insertmacro ${Action} MARKDOWN markdown
  !insertmacro ${Action} MD markdown
!macroend

; The dayleaf.<type> ProgID is not listed under any non-Markdown type by default. Earlier versions
; listed it in the type's OpenWithProgids, and a user who then chose dayleaf as the default program
; has a choice that names this ProgID; keeping it keeps that choice working.
; The verb under SystemFileAssociations adds "Open with Dayleaf" to the type's context menu without
; changing its default program. Windows 11 shows it under "Show more options".
; The ProgID carries the type's own document icon. Explorer shows it for a type whose chosen program
; is this ProgID; a choice made through "Open with" names dayleaf.exe instead and shows its icon.
!macro RegisterFileType Type Icon
  WriteRegStr HKCU "Software\Classes\Applications\dayleaf.exe\SupportedTypes" ".${Type}" ""
  WriteRegStr HKCU "Software\Classes\dayleaf.${Type}" "" "${Type} File"
  WriteRegStr HKCU "Software\Classes\dayleaf.${Type}\DefaultIcon" "" "$INSTDIR\icons\${Icon}.ico,0"
  WriteRegStr HKCU "Software\Classes\dayleaf.${Type}\shell\open\command" "" '"$INSTDIR\dayleaf.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.${Type}\shell\dayleaf" "" "$(OpenFileVerb)"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.${Type}\shell\dayleaf" "Icon" "$INSTDIR\dayleaf.exe,0"
  WriteRegStr HKCU "Software\Classes\SystemFileAssociations\.${Type}\shell\dayleaf\command" "" '"$INSTDIR\dayleaf.exe" "%1"'
!macroend

; Removes the entry earlier versions added to the type's OpenWithProgids. A new handler listed there
; makes Windows ask which program to use the next time such a file is opened.
!macro UnlistFileType Type Icon
  DeleteRegValue HKCU "Software\Classes\.${Type}\OpenWithProgids" "dayleaf.${Type}"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${Type}\OpenWithProgids"
  DeleteRegKey /ifempty HKCU "Software\Classes\.${Type}"
!macroend

; Lists the ProgID under the type, on the user's request (the optional "file types" section). The
; type's default program is not changed; choosing dayleaf for it then shows the type's document icon.
!macro ListFileType Type Icon
  WriteRegStr HKCU "Software\Classes\.${Type}\OpenWithProgids" "dayleaf.${Type}" ""
!macroend

; Lists only non-Markdown types under SEC_FILE_TYPES so SEC_MARKDOWN controls .md and .markdown.
!macro ListOtherFileType Type Icon
  !if "${Type}" != "MD"
    !if "${Type}" != "MARKDOWN"
      !insertmacro ListFileType ${Type} ${Icon}
    !endif
  !endif
!macroend

; Sets Dayleaf's ProgID as the default handler and lists it under OpenWithProgids for Markdown files.
!macro AssociateMarkdownType Type Icon
  WriteRegStr HKCU "Software\Classes\.${Type}" "" "dayleaf.${Type}"
  WriteRegStr HKCU "Software\Classes\.${Type}\OpenWithProgids" "dayleaf.${Type}" ""
!macroend

; Removes Dayleaf's default handler (only if it still points to dayleaf.<Type>) and cleans up
; OpenWithProgids and Explorer's FileExts candidate cache.
!macro UnassociateMarkdownType Type Icon
  !define /redef UNASSOC ${__COUNTER__}
  ClearErrors
  ReadRegStr $0 HKCU "Software\Classes\.${Type}" ""
  IfErrors unassoc_default_done_${UNASSOC}
  StrCmp $0 "dayleaf.${Type}" 0 unassoc_default_done_${UNASSOC}
  DeleteRegValue HKCU "Software\Classes\.${Type}" ""
  unassoc_default_done_${UNASSOC}:
  ClearErrors
  !insertmacro UnlistFileType ${Type} ${Icon}
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.${Type}\OpenWithProgids" "dayleaf.${Type}"
  ClearErrors
!macroend

; Registers App Paths so `dayleaf` can be launched from Win+R.
!macro RegisterAppPath
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\dayleaf.exe" "" "$INSTDIR\dayleaf.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\dayleaf.exe" "Path" "$INSTDIR"
!macroend

!macro UnregisterFileType Type Icon
  !insertmacro UnlistFileType ${Type} ${Icon}
  DeleteRegKey HKCU "Software\Classes\dayleaf.${Type}"
  DeleteRegKey HKCU "Software\Classes\SystemFileAssociations\.${Type}\shell\dayleaf"
  DeleteRegKey /ifempty HKCU "Software\Classes\SystemFileAssociations\.${Type}\shell"
  DeleteRegKey /ifempty HKCU "Software\Classes\SystemFileAssociations\.${Type}"
!macroend

; "Open in Dayleaf" on a folder and on the empty space inside one (also the desktop); %V is that folder.
!macro RegisterFolderVerb Key
  WriteRegStr HKCU "Software\Classes\${Key}\shell\dayleaf" "" "$(OpenFolderVerb)"
  WriteRegStr HKCU "Software\Classes\${Key}\shell\dayleaf" "Icon" "$INSTDIR\dayleaf.exe,0"
  WriteRegStr HKCU "Software\Classes\${Key}\shell\dayleaf\command" "" '"$INSTDIR\dayleaf.exe" "%V"'
!macroend

!macro UnregisterFolderVerb Key
  DeleteRegKey HKCU "Software\Classes\${Key}\shell\dayleaf"
!macroend

; The dayleaf: URL scheme: dayleaf://file/<absolute path>[:line[:column]] opens a file or folder in dayleaf,
; which receives the whole link as its argument.
!macro RegisterUrlScheme
  WriteRegStr HKCU "Software\Classes\dayleaf" "" "URL:Dayleaf"
  WriteRegStr HKCU "Software\Classes\dayleaf" "URL Protocol" ""
  WriteRegStr HKCU "Software\Classes\dayleaf\DefaultIcon" "" "$INSTDIR\dayleaf.exe,0"
  WriteRegStr HKCU "Software\Classes\dayleaf\shell\open\command" "" '"$INSTDIR\dayleaf.exe" "%1"'
!macroend

; SHCNE_ASSOCCHANGED: the shell refreshes its icons and "Open with" lists.
!macro NotifyAssociationsChanged
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

; Adds the command-line launchers to the user's Path or removes them. A failure leaves dayleaf usable.
!macro UpdateUserPath ACTION
  InitPluginsDir
  File "/oname=$PLUGINSDIR\path.ps1" "${SOURCE}\path.ps1"
  nsExec::Exec 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\path.ps1" -Action ${ACTION} -Directory "$INSTDIR\bin"'
  Pop $0
!macroend

!macro DeleteRetrying NAME
  !define /redef RETRY ${__COUNTER__}
  StrCpy $1 0
  retry_delete_${RETRY}:
    Delete "$INSTDIR\${NAME}"
    IfFileExists "$INSTDIR\${NAME}" 0 retry_deleted_${RETRY}
    IntOp $1 $1 + 1
    IntCmp $1 20 retry_deleted_${RETRY}
    Sleep 250
    Goto retry_delete_${RETRY}
  retry_deleted_${RETRY}:
!macroend

Section "Dayleaf" SEC_MAIN
  SectionIn RO
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${SOURCE}\dayleaf.exe"
  File "${SOURCE}\dayleaf.ico"
  File "${SOURCE}\LICENSE"
  File "${SOURCE}\NOTICE"
  File "${SOURCE}\nsis\dayleaf-installation"
  SetOutPath "$INSTDIR\bin"
  File "${SOURCE}\bin\dayleaf"
  File "${SOURCE}\bin\dayleaf.cmd"
  SetOutPath "$INSTDIR\icons"
  File "${SOURCE}\icons\*.ico"
  SetOutPath "$INSTDIR\fonts"
  File "${SOURCE}\fonts\ResourceHanRoundedTW-Regular.ttf"
  File "${SOURCE}\fonts\ResourceHanRoundedTW-Bold.ttf"
  File "${SOURCE}\fonts\OFL-ResourceHanRounded.txt"
  File "${SOURCE}\fonts\SweiInter-Regular.ttf"
  File "${SOURCE}\fonts\SweiInter-Bold.ttf"
  File "${SOURCE}\fonts\OFL.txt"
  File "${SOURCE}\fonts\DejaVuSansMono-Bold.ttf"
  File "${SOURCE}\fonts\DejaVuSansMono-BoldOblique.ttf"
  File "${SOURCE}\fonts\DejaVuSansMono-Oblique.ttf"
  File "${SOURCE}\fonts\DejaVuSansMono.ttf"
  File "${SOURCE}\fonts\LICENSE-DejaVu.txt"
  File "${SOURCE}\fonts\LICENSE-NewComputerModern.txt"
  File "${SOURCE}\fonts\LibertinusSerif-Bold.otf"
  File "${SOURCE}\fonts\LibertinusSerif-BoldItalic.otf"
  File "${SOURCE}\fonts\LibertinusSerif-Italic.otf"
  File "${SOURCE}\fonts\LibertinusSerif-Regular.otf"
  File "${SOURCE}\fonts\LibertinusSerif-Semibold.otf"
  File "${SOURCE}\fonts\LibertinusSerif-SemiboldItalic.otf"
  File "${SOURCE}\fonts\NewCMMath-Bold.otf"
  File "${SOURCE}\fonts\NewCMMath-Book.otf"
  File "${SOURCE}\fonts\OFL-LibertinusSerif.txt"
  SetOutPath "$INSTDIR"
  !insertmacro UpdateUserPath "Add"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\Dayleaf\dayleaf" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "DisplayName" "Dayleaf"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "Publisher" "Dayleaf"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "DisplayIcon" "$INSTDIR\dayleaf.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "QuietUninstallString" '$\"$INSTDIR\uninstall.exe$\" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf" "NoRepair" 1
  ; The Start menu shows a shortcut's file name, and creating Dayleaf.lnk over an existing dayleaf.lnk
  ; keeps the existing file name, so any shortcut of that name is removed first.
  Delete "$SMPROGRAMS\dayleaf.lnk"
  CreateShortcut "$SMPROGRAMS\Dayleaf.lnk" "$INSTDIR\dayleaf.exe" "" "$INSTDIR\dayleaf.ico"
  WriteRegStr HKCU "Software\Classes\Applications\dayleaf.exe" "FriendlyAppName" "Dayleaf"
  WriteRegStr HKCU "Software\Classes\Applications\dayleaf.exe\DefaultIcon" "" "$INSTDIR\dayleaf.exe,0"
  WriteRegStr HKCU "Software\Classes\Applications\dayleaf.exe\shell\open\command" "" '"$INSTDIR\dayleaf.exe" "%1"'
  !insertmacro ForEachRetiredFileType UnregisterFileType
  !insertmacro ForEachMarkdownType UnassociateMarkdownType
  !insertmacro ForEachFileType UnlistFileType
  !insertmacro ForEachFileType RegisterFileType
  !insertmacro RegisterFolderVerb "Directory"
  !insertmacro RegisterFolderVerb "Directory\Background"
  !insertmacro RegisterUrlScheme
  !insertmacro RegisterAppPath
  ; The optional sections below record the choices again when selected.
  WriteRegDWORD HKCU "Software\Dayleaf\dayleaf" "Markdown" 0
  DeleteRegValue HKCU "Software\Dayleaf\dayleaf" "FileTypes"
  !insertmacro NotifyAssociationsChanged
SectionEnd

; Off by default, so a new installation keeps the user's program for .md and .markdown. Selected, it
; associates them with Dayleaf and shows the Markdown document icon.
Section /o "$(MarkdownSection)" SEC_MARKDOWN
  !insertmacro ForEachMarkdownType AssociateMarkdownType
  WriteRegDWORD HKCU "Software\Dayleaf\dayleaf" "Markdown" 1
  !insertmacro NotifyAssociationsChanged
SectionEnd

; Off by default: a handler listed under a type makes Windows ask which program to use.
Section /o "$(FileTypesSection)" SEC_FILE_TYPES
  !insertmacro ForEachFileType ListOtherFileType
  WriteRegDWORD HKCU "Software\Dayleaf\dayleaf" "FileTypes" 1
  !insertmacro NotifyAssociationsChanged
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_MARKDOWN} "$(MarkdownText)"
  !insertmacro MUI_DESCRIPTION_TEXT ${SEC_FILE_TYPES} "$(FileTypesText)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; Earlier choices are kept: updates run silently and show no page. /MARKDOWN=0|1 and /FILETYPES=0|1
; on the command line, before /D, set them for a silent installation.
Function .onInit
  ${GetParameters} $1
  ClearErrors
  ReadRegDWORD $0 HKCU "Software\Dayleaf\dayleaf" "Markdown"
  IfErrors 0 markdown_from_reg
  StrCpy $0 "0"
  markdown_from_reg:
  ClearErrors
  ${GetOptions} $1 "/MARKDOWN=" $2
  IfErrors markdown_decided
  StrCpy $0 $2
  markdown_decided:
  StrCmp $0 "1" 0 markdown_done
  !insertmacro SelectSection ${SEC_MARKDOWN}
  markdown_done:
  ClearErrors
  StrCpy $0 ""
  ReadRegDWORD $0 HKCU "Software\Dayleaf\dayleaf" "FileTypes"
  ClearErrors
  ${GetOptions} $1 "/FILETYPES=" $2
  IfErrors file_types_decided
  StrCpy $0 $2
  file_types_decided:
  StrCmp $0 "1" 0 file_types_done
  !insertmacro SelectSection ${SEC_FILE_TYPES}
  file_types_done:
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Dayleaf.lnk"
  Delete "$INSTDIR\dayleaf.exe"
  Delete "$INSTDIR\dayleaf-pty.exe"
  !insertmacro DeleteRetrying "OpenConsole.exe"
  !insertmacro DeleteRetrying "conpty.dll"
  Delete "$INSTDIR\dayleaf.ico"
  Delete "$INSTDIR\dayleaf-installation"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\uninstall.exe"
  !insertmacro UpdateUserPath "Remove"
  Delete "$INSTDIR\bin\dayleaf"
  Delete "$INSTDIR\bin\dayleaf.cmd"
  RMDir "$INSTDIR\bin"
  Delete "$INSTDIR\icons\*.ico"
  RMDir "$INSTDIR\icons"
  Delete "$INSTDIR\fonts\ResourceHanRoundedTW-Regular.ttf"
  Delete "$INSTDIR\fonts\ResourceHanRoundedTW-Bold.ttf"
  Delete "$INSTDIR\fonts\OFL-ResourceHanRounded.txt"
  Delete "$INSTDIR\fonts\SweiInter-Regular.ttf"
  Delete "$INSTDIR\fonts\SweiInter-Bold.ttf"
  Delete "$INSTDIR\fonts\OFL.txt"
  Delete "$INSTDIR\fonts\DejaVuSansMono-Bold.ttf"
  Delete "$INSTDIR\fonts\DejaVuSansMono-BoldOblique.ttf"
  Delete "$INSTDIR\fonts\DejaVuSansMono-Oblique.ttf"
  Delete "$INSTDIR\fonts\DejaVuSansMono.ttf"
  Delete "$INSTDIR\fonts\LICENSE-DejaVu.txt"
  Delete "$INSTDIR\fonts\LICENSE-NewComputerModern.txt"
  Delete "$INSTDIR\fonts\LibertinusSerif-Bold.otf"
  Delete "$INSTDIR\fonts\LibertinusSerif-BoldItalic.otf"
  Delete "$INSTDIR\fonts\LibertinusSerif-Italic.otf"
  Delete "$INSTDIR\fonts\LibertinusSerif-Regular.otf"
  Delete "$INSTDIR\fonts\LibertinusSerif-Semibold.otf"
  Delete "$INSTDIR\fonts\LibertinusSerif-SemiboldItalic.otf"
  Delete "$INSTDIR\fonts\NewCMMath-Bold.otf"
  Delete "$INSTDIR\fonts\NewCMMath-Book.otf"
  Delete "$INSTDIR\fonts\OFL-LibertinusSerif.txt"
  RMDir "$INSTDIR\fonts"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Dayleaf\dayleaf"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\dayleaf"
  !insertmacro ForEachMarkdownType UnassociateMarkdownType
  !insertmacro ForEachFileType UnregisterFileType
  !insertmacro ForEachRetiredFileType UnregisterFileType
  !insertmacro UnregisterFolderVerb "Directory"
  !insertmacro UnregisterFolderVerb "Directory\Background"
  DeleteRegKey HKCU "Software\Classes\Applications\dayleaf.exe"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\App Paths\dayleaf.exe"
  DeleteRegKey HKCU "Software\Classes\dayleaf"
  !insertmacro NotifyAssociationsChanged
SectionEnd
