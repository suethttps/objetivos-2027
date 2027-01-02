; Instalador do Windows, para a pessoa que está usando, sem pedir administrador.
; Gerado no Linux pelo scripts/pacotes.sh, com VERSAO, ORIGEM e SAIDA.
Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!include MUI2.nsh
!include x64.nsh

!define NOME "Objetivos 2027"
!define EXE "Objetivos2027.exe"
!define REGISTRO "Software\Microsoft\Windows\CurrentVersion\Uninstall\Objetivos2027"

Name "${NOME}"
OutFile "${SAIDA}"
; os dados da pessoa ficam em outra pasta, $LOCALAPPDATA\Objetivos2027
InstallDir "$LOCALAPPDATA\Programs\Objetivos2027"
BrandingText "${NOME} ${VERSAO}"
VIProductVersion "${VERSAO}.0"
VIAddVersionKey ProductName "${NOME}"
VIAddVersionKey FileDescription "Instalador do ${NOME}"
VIAddVersionKey FileVersion "${VERSAO}"
VIAddVersionKey LegalCopyright ""

!define MUI_ICON "App/icone.ico"
!define MUI_UNICON "App/icone.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o ${NOME}"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

; Pede para o app fechar, o que salva o que está escrito, e espera até 10 segundos.
!macro FecharApp
  StrCpy $1 0
  ${Do}
    nsExec::ExecToStack 'cmd /c tasklist /FI "IMAGENAME eq ${EXE}" /NH | find /I "${EXE}"'
    Pop $0
    ${If} $0 != 0
      ${ExitDo}
    ${EndIf}
    nsExec::Exec 'taskkill /IM "${EXE}"'
    Pop $0
    Sleep 500
    IntOp $1 $1 + 1
  ${LoopUntil} $1 > 20
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "O ${NOME} precisa do Windows 10 ou 11 de 64 bits."
    Abort
  ${EndIf}
FunctionEnd

Section
  !insertmacro FecharApp
  ; tira os arquivos da versão anterior; a pasta é só do programa
  ${If} ${FileExists} "$INSTDIR\${EXE}"
    RMDir /r "$INSTDIR"
  ${EndIf}
  SetOutPath "$INSTDIR"
  File /r "${ORIGEM}/*"
  WriteUninstaller "$INSTDIR\Desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${NOME}.lnk" "$INSTDIR\${EXE}"

  WriteRegStr HKCU "${REGISTRO}" DisplayName "${NOME}"
  WriteRegStr HKCU "${REGISTRO}" DisplayVersion "${VERSAO}"
  WriteRegStr HKCU "${REGISTRO}" DisplayIcon "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${REGISTRO}" InstallLocation "$INSTDIR"
  WriteRegStr HKCU "${REGISTRO}" UninstallString '"$INSTDIR\Desinstalar.exe"'
  WriteRegStr HKCU "${REGISTRO}" QuietUninstallString '"$INSTDIR\Desinstalar.exe" /S'
  WriteRegDWORD HKCU "${REGISTRO}" NoModify 1
  WriteRegDWORD HKCU "${REGISTRO}" NoRepair 1
SectionEnd

Section Uninstall
  !insertmacro FecharApp
  ; cancela os avisos já agendados; os objetivos continuam guardados
  ExecWait '"$INSTDIR\${EXE}" --desinstalar'
  Delete "$SMPROGRAMS\${NOME}.lnk"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "${REGISTRO}"
SectionEnd
