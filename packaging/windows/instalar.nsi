; Instalador de OpenDialogue para Windows x64 (Modern UI 2).
;
; Se compila sobre el staging que deja empaquetar.ps1(-ConservarStaging):
;
;   makensis /DSTAGING=<staging> /DOUTFILE=<setup.exe> /DVERSION=<x.y.z> packaging\windows\instalar.nsi
;
; Instalación por usuario (sin pedir administrador), igual que el NSIS del
; oráculo (`installMode: currentUser`). La licencia LGPL de libmpv se muestra
; como aviso en el asistente y además queda como archivo en la carpeta.

!ifndef STAGING
  !error "Falta /DSTAGING=<carpeta con rod-app.exe y las DLLs>"
!endif
!ifndef VERSION
  !define VERSION "2.0.7"
!endif
!ifndef OUTFILE
  !define OUTFILE "OpenDialogue-${VERSION}-win-x64-setup.exe"
!endif

!define APP_NAME "OpenDialogue"
!define APP_EXE "rod-app.exe"
!define PUBLISHER "Mignite"
!define HOMEPAGE "https://github.com/Mignite/OpenDialogue"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenDialogue"

Unicode true
Name "${APP_NAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "Software\${APP_NAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${APP_NAME} ${VERSION}"

; Propiedades del .exe (botón derecho > Propiedades > Detalles).
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "Instalador de ${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "MIT"
VIAddVersionKey "OriginalFilename" "OpenDialogue-${VERSION}-win-x64-setup.exe"

!include MUI2.nsh

; Rutas relativas al propio .nsi (makensis las resuelve contra su carpeta).
!define MUI_ICON "..\..\crates\app\assets\opendialogue.ico"
!define MUI_UNICON "..\..\crates\app\assets\opendialogue.ico"
!define MUI_ABORTWARNING
; Barra de progreso continua en vez de la de bloques de la UI clásica.
!define MUI_INSTFILESPAGE_PROGRESSBAR smooth

!define MUI_WELCOMEPAGE_TITLE "Instalar ${APP_NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Este asistente instalará ${APP_NAME} en tu carpeta de usuario.$\r$\n$\r$\nNo hace falta ser administrador ni tener mpv instalado: el reproductor y todas las DLLs van dentro de la carpeta de la aplicación.$\r$\n$\r$\nPulsa Siguiente para continuar."

; Aviso de licencia, no un contrato: un solo botón, sin "Acepto/Rechazo".
!define MUI_LICENSEPAGE_TEXT_TOP "${APP_NAME} usa libmpv bajo LGPL 2.1. Puedes redistribuirlo si mantienes esta licencia y el aviso de terceros."
!define MUI_LICENSEPAGE_BUTTON

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGING}\LICENSE-libmpv-LGPL-2.1.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir ${APP_NAME}"
!define MUI_FINISHPAGE_LINK "Sitio del proyecto"
!define MUI_FINISHPAGE_LINK_LOCATION "${HOMEPAGE}"

!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

Section "OpenDialogue"
  SetShellVarContext current

  SetOutPath "$INSTDIR"
  File "${STAGING}\${APP_EXE}"
  File "${STAGING}\*.dll"
  File "${STAGING}\*.txt"
  File "${STAGING}\*.md"
  SetOutPath "$INSTDIR\testdata"
  File "${STAGING}\testdata\clip-15s-2audio.mp4"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"

  ; Aparece en Configuración > Aplicaciones con su desinstalador.
  WriteRegStr HKCU "Software\${APP_NAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${HOMEPAGE}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\*.dll"
  Delete "$INSTDIR\*.txt"
  Delete "$INSTDIR\*.md"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$INSTDIR\testdata\clip-15s-2audio.mp4"
  RMDir "$INSTDIR\testdata"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\${APP_NAME}"
SectionEnd
