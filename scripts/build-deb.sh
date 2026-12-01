#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
cd "${PROJECT_DIR}"

PKG_NAME="smartcard-manager"
PKG_VERSION="0.2.1"
ARCH="amd64"
DEB_NAME="${PKG_NAME}_${PKG_VERSION}_${ARCH}.deb"
BUILD_ROOT="${PROJECT_DIR}/target/deb-staging/${PKG_NAME}_${PKG_VERSION}_${ARCH}"

echo "📦 [1/3] Compilazione release di smartcard_manager..."
REMAP_FLAGS="--remap-path-prefix=${PROJECT_DIR}=smartcard_manager --remap-path-prefix=${CARGO_HOME:-${HOME}/.cargo}=cargo --remap-path-prefix=${RUSTUP_HOME:-${HOME}/.rustup}=rustup --remap-path-prefix=${HOME}=home/builder"
RUSTFLAGS="${REMAP_FLAGS}${RUSTFLAGS:+ ${RUSTFLAGS}}" cargo build --release --offline || RUSTFLAGS="${REMAP_FLAGS}${RUSTFLAGS:+ ${RUSTFLAGS}}" cargo build --release

echo "📂 [2/3] Preparazione struttura pacchetto Debian (${DEB_NAME})..."
rm -rf "${BUILD_ROOT}"
mkdir -p "${BUILD_ROOT}/DEBIAN"
mkdir -p "${BUILD_ROOT}/usr/bin"
mkdir -p "${BUILD_ROOT}/usr/share/applications"
mkdir -p "${BUILD_ROOT}/usr/share/icons/hicolor/128x128/apps"
mkdir -p "${BUILD_ROOT}/usr/share/icons/hicolor/48x48/apps"
mkdir -p "${BUILD_ROOT}/usr/share/pixmaps"

# Eseguibile principale
install -m 0755 "${PROJECT_DIR}/target/release/smartcard_manager" "${BUILD_ROOT}/usr/bin/smartcard_manager"
strip --strip-unneeded "${BUILD_ROOT}/usr/bin/smartcard_manager"

# Icone
install -m 0644 "${PROJECT_DIR}/resources/smartcard-icon-128.png" "${BUILD_ROOT}/usr/share/icons/hicolor/128x128/apps/smartcard-icon.png"
install -m 0644 "${PROJECT_DIR}/resources/smartcard-icon-48.png" "${BUILD_ROOT}/usr/share/icons/hicolor/48x48/apps/smartcard-icon.png"
install -m 0644 "${PROJECT_DIR}/resources/smartcard-icon-128.png" "${BUILD_ROOT}/usr/share/pixmaps/smartcard-icon.png"

# File .desktop di sistema
cat << 'EOF' > "${BUILD_ROOT}/usr/share/applications/org.smartcard.smartcard_manager.desktop"
[Desktop Entry]
Name=Gestore Smart Card
Name[en]=Smart Card Manager
GenericName=Gestore Smart Card ATe & CNS
GenericName[en]=ATe & CNS Smart Card Manager
Comment=Gestione Smart Card Modello ATe e CNS, PIN/PUK, certificati X.509 e diagnostica hardware/driver
Comment[en]=Modello ATe and CNS smart card management, PIN/PUK, X.509 certificates, and hardware/driver diagnostics
Exec=/usr/bin/smartcard_manager
Icon=smartcard-icon
Terminal=false
Type=Application
Categories=Utility;Security;Settings;
StartupWMClass=org.smartcard.smartcard_manager
Keywords=smartcard;cns;ate;pin;puk;certificati;token;pkcs11;
Keywords[en]=smartcard;cns;ate;pin;puk;certificates;token;pkcs11;
EOF
chmod 0644 "${BUILD_ROOT}/usr/share/applications/org.smartcard.smartcard_manager.desktop"

# Calcolo Installed-Size in KB
INSTALLED_SIZE="$(du -sk "${BUILD_ROOT}" | cut -f1)"

# DEBIAN/control — richiede il driver ate-pkcs11 e l'intera suite PKCS#11 / PC/SC
cat << EOF > "${BUILD_ROOT}/DEBIAN/control"
Package: ${PKG_NAME}
Version: ${PKG_VERSION}
Section: utils
Priority: optional
Architecture: ${ARCH}
Installed-Size: ${INSTALLED_SIZE}
Depends: ate-pkcs11 (>= 0.1.0), pcscd, libpcsclite1, p11-kit, p11-kit-modules, libp11-kit0, opensc, opensc-pkcs11, libpam-pkcs11, libgtk-4-1, libc6 (>= 2.34)
Maintainer: Smart Card Suite Maintainers <root@localhost>
Description: Gestore nativo GTK4 per Smart Card ATe e CNS
 Applicazione desktop nativa in Rust e GTK4 per la gestione completa delle Smart Card
 Modello ATe (su chip Oberthur/IDEMIA COSMO v7/v9, Incard, CardOS) e delle Carte
 Nazionali dei Servizi (CNS).
 .
 Funzionalità principali:
  * Lettura dati anagrafici e di servizio (EF.DatiPersonali, EF.DatiAggiuntivi,
    EF.DatiVariabili) con rilevamento automatico inserimento/rimozione carta in tempo reale.
  * Ispezione approfondita ed esportazione (PEM/DER) dei certificati X.509 di Firma
    Qualificata e Autenticazione CNS con calcolo impronte SHA-1 e SHA-256.
  * Gestione completa dei codici di sicurezza (Verifica, Modifica e Sblocco tramite PUK)
    sia per il PIN Carta (CNS) sia per il PIN di Firma Qualificata in Secure Messaging 3DES.
  * Diagnostica integrata del modulo PKCS#11 nativo (libate_pkcs11.so) e del demone PC/SC.
EOF
chmod 0644 "${BUILD_ROOT}/DEBIAN/control"

# DEBIAN/postinst
cat << 'EOF' > "${BUILD_ROOT}/DEBIAN/postinst"
#!/bin/sh
set -e
if [ "$1" = "configure" ]; then
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
    fi
fi
exit 0
EOF
chmod 0755 "${BUILD_ROOT}/DEBIAN/postinst"

# DEBIAN/postrm
cat << 'EOF' > "${BUILD_ROOT}/DEBIAN/postrm"
#!/bin/sh
set -e
if [ "$1" = "remove" ] || [ "$1" = "purge" ]; then
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t /usr/share/icons/hicolor >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database /usr/share/applications >/dev/null 2>&1 || true
    fi
fi
exit 0
EOF
chmod 0755 "${BUILD_ROOT}/DEBIAN/postrm"

echo "🔨 [3/3] Generazione pacchetto ${DEB_NAME}..."
dpkg-deb --build --root-owner-group "${BUILD_ROOT}" "${PROJECT_DIR}/${DEB_NAME}"
echo "✅ Pacchetto creato: ${PROJECT_DIR}/${DEB_NAME}"
