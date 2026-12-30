; Tạo bộ cài: makensis dong_goi/bo_cai.nsi
; Có thư mục du_lieu_goc thì ra bộ cài đầy đủ cho máy mới (dùng nội bộ).
; Thêm -DKHONG_DU_LIEU thì ra bộ cập nhật, không kèm dữ liệu công ty (đăng công khai được).
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!ifndef EXE
  !define EXE "..\target\release\bao_gia_tu_dien.exe"
!endif
!define TEN "Báo giá tủ điện"
!ifndef PB
  !define PB "1.7.3"
!endif
!ifndef TEP
  !define TEP "Cai_dat_Bao_gia_tu_dien.exe"
!endif
!define KHOA "Software\Microsoft\Windows\CurrentVersion\Uninstall\BaoGiaTuDien"

Name "${TEN}"
OutFile "${TEP}"
; Cài cho riêng người dùng, không cần quyền quản trị.
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\BaoGiaTuDien"
SetCompressor /SOLID lzma
!define MUI_ICON "bieu_tuong.ico"
!define MUI_UNICON "bieu_tuong.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\bao_gia_tu_dien.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Mở phần mềm ngay"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Vietnamese"

Var CapNhat

Function .onInit
  StrCpy $CapNhat 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/CAPNHAT" $R1
  IfErrors +2
    StrCpy $CapNhat 1
FunctionEnd

Section
  ; Do phần mềm gọi để tự cập nhật: chờ nó báo xong cho người dùng.
  StrCmp $CapNhat 1 0 +2
    Sleep 4000
  ; Bản cũ đang chạy thì tắt trước khi ghi đè. Dữ liệu nằm ở thư mục khác nên không mất.
  nsExec::Exec 'taskkill /F /IM bao_gia_tu_dien.exe'
  Pop $0
  Sleep 800
  SetOutPath "$INSTDIR"
  ; Tệp cũ có thể còn bị giữ vài giây sau khi tắt.
  StrCpy $0 0
  thu_lai:
    ClearErrors
    Delete "$INSTDIR\bao_gia_tu_dien.exe"
    IfErrors 0 xoa_xong
    IntOp $0 $0 + 1
    Sleep 1000
    IntCmp $0 15 xoa_xong thu_lai
  xoa_xong:
  File "/oname=bao_gia_tu_dien.exe" "${EXE}"
!ifndef KHONG_DU_LIEU
  SetOutPath "$INSTDIR\du_lieu_goc"
  File "..\du_lieu_goc\*.*"
!endif
  SetOutPath "$INSTDIR"
  CreateShortcut "$DESKTOP\${TEN}.lnk" "$INSTDIR\bao_gia_tu_dien.exe"
  CreateShortcut "$SMPROGRAMS\${TEN}.lnk" "$INSTDIR\bao_gia_tu_dien.exe"
  WriteUninstaller "$INSTDIR\go_cai_dat.exe"
  WriteRegStr HKCU "${KHOA}" "DisplayName" "${TEN}"
  WriteRegStr HKCU "${KHOA}" "DisplayVersion" "${PB}"
  WriteRegStr HKCU "${KHOA}" "DisplayIcon" "$INSTDIR\bao_gia_tu_dien.exe"
  WriteRegStr HKCU "${KHOA}" "UninstallString" '"$INSTDIR\go_cai_dat.exe"'
  WriteRegDWORD HKCU "${KHOA}" "NoModify" 1
  WriteRegDWORD HKCU "${KHOA}" "NoRepair" 1
  ; Cập nhật xong thì mở lại phần mềm.
  StrCmp $CapNhat 1 0 +2
    Exec '"$INSTDIR\bao_gia_tu_dien.exe" --sau-cap-nhat'
SectionEnd

; Gỡ phần mềm nhưng giữ lại các báo giá đã lập trong %LOCALAPPDATA%\BaoGiaTuDien.
Section "Uninstall"
  nsExec::Exec 'taskkill /F /IM bao_gia_tu_dien.exe'
  Pop $0
  Sleep 800
  Delete "$INSTDIR\bao_gia_tu_dien.exe"
  Delete "$INSTDIR\go_cai_dat.exe"
  RMDir /r "$INSTDIR\du_lieu_goc"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\${TEN}.lnk"
  Delete "$SMPROGRAMS\${TEN}.lnk"
  DeleteRegKey HKCU "${KHOA}"
SectionEnd
