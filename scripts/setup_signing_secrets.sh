#!/usr/bin/env bash
set -euo pipefail

if ! command -v gh >/dev/null 2>&1; then
  echo "Error: gh (GitHub CLI) no está instalado." >&2
  exit 1
fi

if ! command -v openssl >/dev/null 2>&1; then
  echo "Error: openssl no está instalado." >&2
  exit 1
fi

if ! command -v security >/dev/null 2>&1; then
  echo "Error: este script está pensado para macOS (falta comando security)." >&2
  exit 1
fi

if ! gh auth status >/dev/null 2>&1; then
  echo "Error: no hay sesión válida en gh. Ejecuta: gh auth login -h github.com" >&2
  exit 1
fi

DEFAULT_REPO="wilfredor/familybook"
read -r -p "Repo destino para secrets [${DEFAULT_REPO}]: " REPO
REPO="${REPO:-$DEFAULT_REPO}"

echo ""
echo "Buscando certificados .p12/.pfx en HOME (puede tardar)..."
find "$HOME" -type f \( -name "*.p12" -o -name "*.pfx" \) 2>/dev/null | sed 's/^/  - /' || true

echo ""
read -r -p "Ruta del certificado macOS (.p12): " MAC_P12
if [[ ! -f "$MAC_P12" ]]; then
  echo "Error: no existe $MAC_P12" >&2
  exit 1
fi

read -r -s -p "Password del .p12: " MAC_P12_PASSWORD
echo ""

MAC_P12_B64="$(base64 -i "$MAC_P12" | tr -d '\n')"

echo ""
echo "Identidades de firma detectadas:"
security find-identity -v -p codesigning || true
echo ""
read -r -p "MACOS_SIGNING_IDENTITY exacta (ej: Developer ID Application: ...): " MAC_SIGNING_IDENTITY
if [[ -z "$MAC_SIGNING_IDENTITY" ]]; then
  echo "Error: MACOS_SIGNING_IDENTITY no puede estar vacía" >&2
  exit 1
fi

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
