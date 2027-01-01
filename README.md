<div align="center">
  <img src="assets/rocabuzon_icon.png" alt="RocaBuzon Logo" width="128" />
  <h1>RocaBuzon</h1>
  <p><strong>Buzón P2P asíncrono de archivos, carpetas y mensajes en red local (Wi-Fi + VPN)</strong></p>
  <p>
    Envía archivos, carpetas o notas a otro dispositivo aunque en ese momento esté apagado o fuera de casa.<br />
    Cuando el destinatario abra RocaBuzon, lo recibirá automáticamente con verificación SHA-256.
  </p>

  <p>
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon.exe">
      <img src="https://img.shields.io/badge/Descargar_Windows-.exe-3B82F6?style=for-the-badge&logo=windows&logoColor=white" alt="Descargar para Windows (.exe)" />
    </a>
    &nbsp;
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon_amd64.deb">
      <img src="https://img.shields.io/badge/Linux_Ubuntu/Debian-.deb-E95420?style=for-the-badge&logo=ubuntu&logoColor=white" alt="Descargar .deb para Ubuntu/Debian" />
    </a>
    &nbsp;
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon-x86_64.AppImage">
      <img src="https://img.shields.io/badge/Linux_Universal-.AppImage-F59E0B?style=for-the-badge&logo=linux&logoColor=white" alt="Descargar AppImage para Linux" />
    </a>
    &nbsp;
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon.apk">
      <img src="https://img.shields.io/badge/Descargar_Android-.apk-10B981?style=for-the-badge&logo=android&logoColor=white" alt="Descargar para Android (.apk)" />
    </a>
  </p>

  <p>
    <sub>También disponible el <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon-linux-x86_64">binario portable Linux (x86_64)</a> · <a href="https://github.com/RocamanMC/RocaBuzon/releases">Ver todas las releases</a></sub>
  </p>
</div>

---

## Vista previa

<div align="center">
  <table>
    <tr>
      <td align="center"><strong>Windows (Rust + GPUI)</strong></td>
      <td align="center"><strong>Android (Kotlin + Compose)</strong></td>
    </tr>
    <tr>
      <td align="center"><img src="assets/screenshot_pc.png?v=2" alt="RocaBuzon en Windows" width="560" /></td>
      <td align="center"><img src="assets/screenshot_android.png?v=2" alt="RocaBuzon en Android" width="185" /></td>
    </tr>
  </table>
</div>

---

## Características

- **Multiplataforma:** **Windows**, **Linux** (Wayland/X11, `xdg-open`, `notify-send`, `~/.config/autostart`) y **Android**.
- **P2P sin servidor central:** cada equipo guarda su propia cola de salida y entrega al instante cuando el destinatario se conecta.
- **Wi-Fi (LAN) + VPN:** funciona tanto en la misma red local (descubrimiento automático por UDP `42777`) como a través de VPN (`Tailscale`, `ZeroTier`, `WireGuard`, etc.) guardando ambas IPs por dispositivo sin sobrescribirse.
- **Flujo estilo LocalSend:** primero eliges **Archivo**, **Carpeta** (se envía archivo por archivo sin `.zip`, recreando la estructura real), **Texto** o **Pegar**, y luego eliges a qué equipo enviárselo.
- **Drag & Drop en Windows:** arrastra archivos o carpetas directamente sobre la ventana de RocaBuzon.
- **Compartir desde Android:** usa **Compartir → RocaBuzon** desde Galería, Chrome, WhatsApp o cualquier app.
- **Copiar texto, abrir enlaces y visor de fotos:** botón **Copiar** en mensajes, **Abrir enlace** automático para URLs y **Ver foto** integrado para imágenes (`PNG`, `JPG`, `WEBP`, `GIF`, `BMP`).
- **Grupos y seguridad (VLAN + PIN):** agrupa destinatarios con entrega independiente por persona, protege tu red con Subred/VLAN + PIN (hash SHA-256) y aviso al cerrar si hay envíos pendientes.
- **Personalización:** 4 temas visuales (**Turquesa**, **Ámbar**, **Azul** y **Esmeralda**), 24 iconos diferentes, nombres personalizados y filtros por dispositivo y estado.
- **Integridad y bajo consumo:** streaming TCP (`42778`) con verificación **SHA-256**, confirmación **ACK**, progreso real y botones **Cancelar / Reintentar**.
- **Actualizaciones:** actualización automática en **1 clic** desde Windows y binario portable Linux (GitHub Releases), y soporte **RocaStore** en Android.

## Puertos usados

| Protocolo | Puerto | Uso |
| :--- | :---: | :--- |
| UDP | `42777` | Descubrimiento automático en LAN |
| TCP | `42778` | Transferencia de archivos/mensajes y ACK |

> **Windows SmartScreen:** Al ser una app independiente sin certificado de firma de pago, la primera vez Windows puede mostrar *"Windows protegió su PC"*. Pulsa **Más información → Ejecutar de todas formas**.
>
> **Firewall de Windows:** la primera vez que la abras pulsa **Permitir acceso** en **Red privada**.

## Cómo instalar o ejecutar en Linux

Todos los paquetes son para **64 bits (`x86_64` / `amd64`)** y funcionan en **Ubuntu 22.04/24.04+**, **Linux Mint**, **Pop!_OS**, **Debian 12+**, **Fedora**, **Arch**, etc. *(no compatible con ARM64/Raspberry Pi)*.

- **Opción 1 — Instalador `.deb` (recomendado en Ubuntu / Debian / Mint / Pop!_OS):**
  ```bash
  sudo apt install ./RocaBuzon_amd64.deb
  ```
  Añade el icono y el acceso directo al menú de aplicaciones.

- **Opción 2 — `.AppImage` (universal):**
  ```bash
  chmod +x RocaBuzon-x86_64.AppImage
  ./RocaBuzon-x86_64.AppImage
  ```

- **Opción 3 — Binario portable:**
  ```bash
  chmod +x RocaBuzon-linux-x86_64
  ./RocaBuzon-linux-x86_64
  ```

- **Dependencias recomendadas** (suelen venir ya instaladas): `libnotify-bin` (para notificaciones), `xdg-utils` (para abrir archivos/enlaces) y drivers gráficos con soporte **Vulkan / Wayland / X11**.
- **Si usas Firewall (`ufw`)**:
  ```bash
  sudo ufw allow 42777/udp
  sudo ufw allow 42778/tcp
  ```

## Compilar desde código fuente

### Windows (Rust + GPUI)
```powershell
cargo build --release
```
El ejecutable portable se genera en `target\release\RocaBuzon.exe`.

### Linux (Rust + GPUI)
```bash
sudo apt install pkg-config cmake libssl-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxcb-randr0-dev libfontconfig1-dev libfreetype6-dev libvulkan-dev libgtk-3-dev libasound2-dev
cargo build --release
chmod +x target/release/RocaBuzon
```
El binario portable se genera en `target/release/RocaBuzon` (y también se compila automáticamente en GitHub Actions como `RocaBuzon-linux-x86_64`).

### Android (Kotlin + Jetpack Compose)
```powershell
cd android
.\gradlew.bat assembleDebug
```
La APK se genera en `android\app\build\outputs\apk\debug\app-debug.apk`.
