#!/usr/bin/env bash
set -euo pipefail

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "Error: falta comando requerido: $1" >&2
    exit 1
  fi
}

require_cmd gh
require_cmd openssl
require_cmd security
require_cmd base64

if ! gh auth status >/dev/null 2>&1; then
  echo "Error: no hay sesión válida en gh. Ejecuta: gh auth login -h github.com" >&2
  exit 1
fi

WORKDIR_DEFAULT="$HOME/.familybook-signing"
DEFAULT_REPO="wilfredor/familybook"

count_identities() {
  local n
  n="$(security find-identity -v -p codesigning 2>/dev/null | grep -c "Developer ID Application:" || true)"
  echo "$n"
}

choose_identity() {
  echo ""
  echo "Identidades de firma detectadas:"
  security find-identity -v -p codesigning || true
  echo ""
  read -r -p "MACOS_SIGNING_IDENTITY exacta (Developer ID Application: ...): " MAC_SIGNING_IDENTITY
  if [[ -z "${MAC_SIGNING_IDENTITY}" ]]; then
    echo "Error: MACOS_SIGNING_IDENTITY no puede estar vacía" >&2
    exit 1
  fi
}

create_and_import_developer_id() {
  echo ""
  echo "No se encontró Developer ID Application en el llavero."
  echo "Voy a preparar CSR + private key para que emitas el certificado en Apple Developer."

  read -r -p "Directorio de trabajo para certificados [${WORKDIR_DEFAULT}]: " WORKDIR
  WORKDIR="${WORKDIR:-$WORKDIR_DEFAULT}"
  mkdir -p "$WORKDIR"

  read -r -p "Common Name para CSR (ej: Tu Nombre): " CSR_CN
  if [[ -z "$CSR_CN" ]]; then
    echo "Error: Common Name no puede estar vacío" >&2
    exit 1
  fi

  read -r -p "Email para CSR: " CSR_EMAIL
  if [[ -z "$CSR_EMAIL" ]]; then
    echo "Error: Email no puede estar vacío" >&2
    exit 1
  fi

  local key_path csr_path cert_path cert_pem p12_path
  key_path="$WORKDIR/developer_id_application.key.pem"
  csr_path="$WORKDIR/developer_id_application.csr"
  cert_path="$WORKDIR/developer_id_application.cer"
  cert_pem="$WORKDIR/developer_id_application.cert.pem"
  p12_path="$WORKDIR/macos-signing.p12"

  echo ""
  echo "Generando private key y CSR..."
  openssl genrsa -out "$key_path" 2048 >/dev/null 2>&1
  openssl req -new -key "$key_path" -out "$csr_path" \
    -subj "/CN=${CSR_CN}/emailAddress=${CSR_EMAIL}/C=US"

  echo "CSR generado: $csr_path"
  echo ""
  echo "Ahora en Apple Developer:"
  echo "1) Certificates -> '+' -> Developer ID Application"
  echo "2) Sube este CSR: $csr_path"
  echo "3) Descarga el .cer emitido"
  echo ""
  if command -v open >/dev/null 2>&1; then
    open "https://developer.apple.com/account/resources/certificates/list" || true
  fi

  read -r -p "Ruta del .cer descargado (Enter para usar ${cert_path}): " input_cer
  if [[ -n "$input_cer" ]]; then
    cert_path="$input_cer"
  fi

  if [[ ! -f "$cert_path" ]]; then
    echo "Error: no existe el certificado .cer en $cert_path" >&2
    exit 1
  fi

  echo "Convirtiendo .cer a PEM..."
  if ! openssl x509 -inform DER -in "$cert_path" -out "$cert_pem" 2>/dev/null; then
    openssl x509 -in "$cert_path" -out "$cert_pem"
  fi

  read -r -s -p "Password para exportar macos-signing.p12: " MAC_P12_PASSWORD
  echo ""
  if [[ -z "$MAC_P12_PASSWORD" ]]; then
    echo "Error: password .p12 no puede estar vacía" >&2
    exit 1
  fi

  echo "Generando P12..."
  openssl pkcs12 -export \
    -inkey "$key_path" \
    -in "$cert_pem" \
    -out "$p12_path" \
    -passout "pass:${MAC_P12_PASSWORD}"

  echo "Importando P12 a keychain login..."
  security import "$p12_path" -k "$HOME/Library/Keychains/login.keychain-db" -P "$MAC_P12_PASSWORD" -T /usr/bin/codesign

  echo ""
  echo "Listo. P12 generado en: $p12_path"
  MAC_P12="$p12_path"
}

find_certs() {
  echo ""
  echo "Buscando .p12/.pfx en HOME (puede tardar)..."
  find "$HOME" -type f \( -name "*.p12" -o -name "*.pfx" \) 2>/dev/null \
    | grep -v '/.cargo/registry/' \
    | grep -v '/tests/' \
    | sed 's/^/  - /' || true
}

read -r -p "Repo destino para secrets [${DEFAULT_REPO}]: " REPO
REPO="${REPO:-$DEFAULT_REPO}"

MAC_P12=""
MAC_P12_PASSWORD=""
MAC_SIGNING_IDENTITY=""

if [[ "$(count_identities)" -eq 0 ]]; then
  create_and_import_developer_id
else
  find_certs
  echo ""
  read -r -p "Ruta del certificado macOS (.p12): " MAC_P12
  if [[ ! -f "$MAC_P12" ]]; then
    echo "Error: no existe $MAC_P12" >&2
    exit 1
  fi
  read -r -s -p "Password del .p12: " MAC_P12_PASSWORD
  echo ""
fi

choose_identity

if [[ -z "$MAC_P12" ]]; then
  echo "Error interno: no hay ruta .p12" >&2
  exit 1
fi

if [[ -z "$MAC_P12_PASSWORD" ]]; then
  read -r -s -p "Password del .p12 (${MAC_P12}): " MAC_P12_PASSWORD
  echo ""
fi

MAC_P12_B64="$(base64 -i "$MAC_P12" | tr -d '\n')"

echo ""
read -r -p "¿Configurar firma Windows (.pfx)? [Y/n]: " SET_WIN
SET_WIN="${SET_WIN:-Y}"

WIN_PFX_B64=""
WIN_PFX_PASSWORD=""

if [[ "$SET_WIN" =~ ^[Yy]$ ]]; then
  read -r -p "Ruta de .pfx para Windows (Enter para generar desde .p12): " WIN_PFX
  if [[ -z "$WIN_PFX" ]]; then
    TMP_PFX="/tmp/familybook-windows-signing-$(date +%s).pfx"
    read -r -s -p "Password para el .pfx generado: " WIN_PFX_PASSWORD
    echo ""
    if [[ -z "$WIN_PFX_PASSWORD" ]]; then
      echo "Error: password de .pfx no puede estar vacía" >&2
      exit 1
    fi
    openssl pkcs12 \
      -in "$MAC_P12" \
      -passin "pass:${MAC_P12_PASSWORD}" \
      -out "$TMP_PFX" \
      -export \
      -passout "pass:${WIN_PFX_PASSWORD}"
    WIN_PFX="$TMP_PFX"
    echo "Generado: $WIN_PFX"
  else
    if [[ ! -f "$WIN_PFX" ]]; then
      echo "Error: no existe $WIN_PFX" >&2
      exit 1
    fi
    read -r -s -p "Password del .pfx: " WIN_PFX_PASSWORD
    echo ""
    if [[ -z "$WIN_PFX_PASSWORD" ]]; then
      echo "Error: password de .pfx no puede estar vacía" >&2
      exit 1
    fi
  fi

  WIN_PFX_B64="$(base64 -i "$WIN_PFX" | tr -d '\n')"
fi

echo ""
read -r -p "¿Configurar notarización Apple? [Y/n]: " SET_NOTARY
SET_NOTARY="${SET_NOTARY:-Y}"

APPLE_ID=""
APPLE_APP_SPECIFIC_PASSWORD=""
APPLE_TEAM_ID=""

if [[ "$SET_NOTARY" =~ ^[Yy]$ ]]; then
  read -r -p "APPLE_ID (email): " APPLE_ID
  read -r -s -p "APPLE_APP_SPECIFIC_PASSWORD: " APPLE_APP_SPECIFIC_PASSWORD
  echo ""
  read -r -p "APPLE_TEAM_ID: " APPLE_TEAM_ID
fi

echo ""
echo "Cargando secrets en ${REPO}..."

gh secret set MACOS_CERTIFICATE_P12_BASE64 -R "$REPO" -b "$MAC_P12_B64"
gh secret set MACOS_CERTIFICATE_PASSWORD -R "$REPO" -b "$MAC_P12_PASSWORD"
gh secret set MACOS_SIGNING_IDENTITY -R "$REPO" -b "$MAC_SIGNING_IDENTITY"

if [[ "$SET_WIN" =~ ^[Yy]$ ]]; then
  gh secret set WINDOWS_SIGN_PFX_BASE64 -R "$REPO" -b "$WIN_PFX_B64"
  gh secret set WINDOWS_SIGN_PASSWORD -R "$REPO" -b "$WIN_PFX_PASSWORD"
fi

if [[ "$SET_NOTARY" =~ ^[Yy]$ ]]; then
  if [[ -z "$APPLE_ID" || -z "$APPLE_APP_SPECIFIC_PASSWORD" || -z "$APPLE_TEAM_ID" ]]; then
    echo "Error: faltan datos de notarización Apple" >&2
    exit 1
  fi
  gh secret set APPLE_ID -R "$REPO" -b "$APPLE_ID"
  gh secret set APPLE_APP_SPECIFIC_PASSWORD -R "$REPO" -b "$APPLE_APP_SPECIFIC_PASSWORD"
  gh secret set APPLE_TEAM_ID -R "$REPO" -b "$APPLE_TEAM_ID"
fi

echo ""
echo "Listo. Secrets configurados en ${REPO}."
echo "Siguiente paso: push a main (snapshot) o tag v* (stable) para validar firma/notarización."
