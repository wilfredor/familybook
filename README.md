# FamilyBook

FamilyBook es una aplicación de escritorio para la gestión de genealogía y árboles genealógicos, construida con Rust y [GPUI](https://gpui.rs/). Está diseñada para ser rápida, confiable y capaz de sincronizarse directamente con FamilySearch.

## Características Principales

- **Base de datos local:** Acceso rápido en modo sin conexión (offline) utilizando SQLite.
- **Sincronización con FamilySearch:** Descarga, visualiza y sincroniza tu árbol genealógico directamente desde FamilySearch mediante OAuth.
- **Interfaz Moderna:** Construida íntegramente de forma nativa utilizando el motor GPUI, acelerada por GPU para una experiencia de usuario rápida y fluida.
- **Multiplataforma:** Compatible de forma nativa con compilación para Windows, macOS y Linux.
- **Visores incorporados:** Explora datos vitales, contexto histórico, ADN, gestión de duplicados y detalles multimedia desde un solo lugar.

## Descargas

Las builds se publican como **snapshot releases** en GitHub.

Descarga desde:
[https://github.com/wilfredor/familybook/releases](https://github.com/wilfredor/familybook/releases)

En cada release encontrarás estos artefactos por plataforma:

- `familybook-windows-x86_64.zip` (Windows x86_64)
- `familybook-macos-x86_64.tar.gz` (macOS Intel)
- `familybook-macos-arm64.tar.gz` (macOS Apple Silicon)
- `familybook-linux-x86_64.tar.gz` (Linux x86_64)
- `familybook-installer-windows-x86_64.msi` (instalador Windows)
- `familybook-installer-macos-x86_64.dmg` (instalador macOS Intel)
- `familybook-installer-macos-arm64.dmg` (instalador macOS Apple Silicon)
- `familybook-installer-linux-x86_64.deb` (instalador Linux)
- `SHA256SUMS.txt` (checksums de verificación)

## Verificación de Integridad

Después de descargar un artefacto, verifica su checksum con `SHA256SUMS.txt`.

macOS / Linux:

```bash
shasum -a 256 -c SHA256SUMS.txt
```

Windows (PowerShell):

```powershell
Get-FileHash .\familybook-installer-windows-x86_64.msi -Algorithm SHA256
```

Compara el hash mostrado con el valor correspondiente en `SHA256SUMS.txt`.

## Firma y Notarización (CI)

El workflow firma instaladores de forma **opcional** cuando detecta secrets configurados.

Windows (`.msi`):

- `WINDOWS_SIGN_PFX_BASE64` (certificado `.pfx` en base64)
- `WINDOWS_SIGN_PASSWORD` (password del `.pfx`)

macOS (`.dmg`):

- `MACOS_CERTIFICATE_P12_BASE64` (certificado `.p12` en base64)
- `MACOS_CERTIFICATE_PASSWORD` (password del `.p12`)
- `MACOS_SIGNING_IDENTITY` (ej: `Developer ID Application: ...`)

Notarización Apple (opcional, recomendado para release estable):

- `APPLE_ID`
- `APPLE_APP_SPECIFIC_PASSWORD`
- `APPLE_TEAM_ID`

Si esos secrets no existen, el pipeline sigue construyendo instaladores sin firmar.
