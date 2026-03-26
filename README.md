# FamilyBook

FamilyBook es una aplicación de escritorio para la gestión de genealogía y árboles genealógicos, construida con Rust y [GPUI](https://gpui.rs/). Está diseñada para ser rápida, confiable y capaz de sincronizarse directamente con FamilySearch.

## Características Principales

- **Base de datos local:** Acceso rápido en modo sin conexión (offline) utilizando SQLite.
- **Sincronización con FamilySearch:** Descarga, visualiza y sincroniza tu árbol genealógico directamente desde FamilySearch mediante OAuth.
- **Interfaz Moderna:** Construida íntegramente de forma nativa utilizando el motor GPUI, acelerada por GPU para una experiencia de usuario rápida y fluida.
- **Multiplataforma:** Compatible de forma nativa con compilación para Windows, macOS y Linux.
- **Visores incorporados:** Explora datos vitales, contexto histórico, ADN, gestión de duplicados y detalles multimedia desde un solo lugar.

## Compilación desde el código fuente

### Requisitos previos
- [Rust toolchain](https://rustup.rs/) (estable).

#### Dependencias adicionales en Linux
En distribuciones basadas en Ubuntu/Debian, necesitas instalar los siguientes paquetes exigidos por GPUI:
```bash
sudo apt-get update
sudo apt-get install -y pkg-config libxcb-xfixes0-dev libxcb-shape0-dev libxcb-xkb-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev libssl-dev cmake
```

### Ejecutar
Para iniciar la aplicación en modo desarrollo, clona este repositorio y navega a su directorio:
```bash
cargo run
```

Para mayor rendimiento, puedes compilarla en modo *release*:
```bash
cargo run --release
```

## Descargas

El proyecto utiliza **GitHub Actions** para compilar automáticamente los binarios de la aplicación. 
Puedes descargar los binarios listos para usar (Windows, macOS y Linux) en la pestaña de [**Releases**](../../releases) del repositorio de GitHub.
