#!/usr/bin/env bash
# shellcheck shell=bash
# Builds a release of stich on a Linux machine into dist/, what the
# GitHub release workflow makes on its runners minus macOS:
#   - archives for Linux (x86_64, aarch64) and Windows (x86_64)
#   - .deb, .rpm and Arch packages for both Linux architectures
#   - a Windows installer (NSIS)
#   - the web version as a static page
#   - SHA256SUMS
# Other architectures are cross-built with cargo-zigbuild, against
# glibc 2.39 like the GitHub builds on Ubuntu 24.04. Run it in the
# flake's ci shell:
#
#   nix develop .#ci --command scripts/release.sh 1.2.3
set -euo pipefail

app=stich
package=stich-gui
description="Music notation the RISC OS way, written in LilyPond"
section=sound
maintainer="slaxor <slaxor@users.noreply.github.com>"
homepage="https://git.int.m11s.de/slaxor/stich"
docs=(README.md LICENSE LICENSE.spleen LICENSE.stich-music)
recommends=(lilypond)
glibc=2.39
linux_targets=(x86_64-unknown-linux-gnu:amd64 aarch64-unknown-linux-gnu:arm64)
windows_target=x86_64-pc-windows-gnu
out=dist

usage() {
  echo "usage: ${0##*/} <version>" >&2
  exit 2
}

build() {
  cargo zigbuild --release --locked --target "$1" --package "${package}"
}

binary() {
  local target="$1" exe="${app}"
  [[ "${target}" == *windows* ]] && exe="${app}.exe"
  echo "target/${target}/release/${exe}"
}

archive() {
  local version="$1" target="$2" name
  name="${app}-v${version}-${target}"
  rm -rf "${out:?}/${name}"
  mkdir -p "${out}/${name}"
  cp "$(binary "${target}")" "${docs[@]}" "${out}/${name}/"
  if [[ "${target}" == *windows* ]]; then
    (cd "${out}" && zip -qr "${name}.zip" "${name}")
  else
    tar czf "${out}/${name}.tar.gz" -C "${out}" "${name}"
  fi
  rm -r "${out:?}/${name}"
}

yaml_list() {
  local indent="$1" key="$2" item
  shift 2
  echo "${indent}${key}:"
  for item in "$@"; do
    echo "${indent}  - ${item}"
  done
}

nfpm_config() {
  local doc
  echo "name: ${app}"
  echo "arch: \${ARCH}"
  echo "platform: linux"
  echo "version: \${VERSION}"
  echo "section: ${section}"
  echo "priority: optional"
  echo "maintainer: ${maintainer}"
  echo "description: ${description}"
  echo "homepage: ${homepage}"
  echo "license: GPL-3.0-only"
  yaml_list "" depends libwayland-client0 libxkbcommon0 libx11-6 libxcursor1 libxi6 libxrandr2
  yaml_list "" recommends "${recommends[@]}"
  echo "archlinux:"
  echo "  packager: ${maintainer}"
  echo "overrides:"
  echo "  rpm:"
  yaml_list "    " depends libwayland-client libxkbcommon libX11 libXcursor libXi libXrandr
  echo "  archlinux:"
  yaml_list "    " depends wayland libxkbcommon libx11 libxcursor libxi libxrandr
  echo "contents:"
  echo "  - src: staged/${app}"
  echo "    dst: /usr/bin/${app}"
  echo "    file_info: { mode: 0755 }"
  echo "  - src: packaging/${app}.desktop"
  echo "    dst: /usr/share/applications/${app}.desktop"
  for doc in "${docs[@]}"; do
    echo "  - src: ${doc}"
    echo "    dst: /usr/share/doc/${app}/${doc}"
  done
}

linux_packages() {
  local version="$1" pair format
  nfpm_config > target/nfpm.yaml
  mkdir -p staged
  for pair in "${linux_targets[@]}"; do
    cp "$(binary "${pair%%:*}")" "staged/${app}"
    for format in deb rpm archlinux; do
      VERSION="${version}" ARCH="${pair##*:}" \
        nfpm package --config target/nfpm.yaml --packager "${format}" --target "${out}/"
    done
  done
  rm -r staged
}

windows_installer() {
  local version="$1" stage=target/nsis
  rm -rf "${stage}"
  mkdir -p "${stage}"
  cp "$(binary "${windows_target}")" "${docs[@]}" "${stage}/"
  cat > target/installer.nsi <<'EOF'
Unicode true
Name "${APP} ${VERSION}"
OutFile "${OUT}/${APP}-${VERSION}-windows-x64-setup.exe"
InstallDir "$PROGRAMFILES64\${APP}"
RequestExecutionLevel admin
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
  SetShellVarContext all
  SetOutPath "$INSTDIR"
  File "${STAGE}/*.*"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${APP}.exe"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayName" "${APP}"
  WriteRegStr HKLM "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
SectionEnd
Section "Uninstall"
  SetShellVarContext all
  Delete "$SMPROGRAMS\${APP}.lnk"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKLM "${UNINSTALL}"
SectionEnd
EOF
  makensis -V2 "-DAPP=${app}" "-DVERSION=${version}" "-DOUT=${PWD}/${out}" \
    "-DSTAGE=${PWD}/${stage}" target/installer.nsi
}

web_page() {
  local version="$1"
  scripts/web.sh "${package}" "${app}"
  tar czf "${out}/${app}-v${version}-web.tar.gz" -C target/web .
}

main() {
  [[ $# -eq 1 ]] || usage
  local version="${1#v}" pair
  rm -rf "${out}"
  mkdir -p "${out}"
  for pair in "${linux_targets[@]}"; do
    build "${pair%%:*}.${glibc}"
    archive "${version}" "${pair%%:*}"
  done
  build "${windows_target}"
  archive "${version}" "${windows_target}"
  linux_packages "${version}"
  windows_installer "${version}"
  web_page "${version}"
  (cd "${out}" && sha256sum -- * > SHA256SUMS)
  ls -l "${out}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
