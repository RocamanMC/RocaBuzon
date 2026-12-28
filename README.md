<div align="center">
  <img src="assets/rocabuzon_icon.png" alt="RocaBuzon Logo" width="128" />
  <h1>RocaBuzon</h1>
  <p><strong>Buzón P2P asíncrono de archivos, carpetas y mensajes en red local (Wi-Fi + VPN)</strong></p>
  <p>
    Envía archivos, carpetas o notas a otro dispositivo aunque en ese momento esté apagado o fuera de casa.<br />
    Cuando el destinatario abra RocaBuzon, lo recibirá automáticamente con verificación SHA-256.
  </p>

  <p>
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/roca.RocaBuzon.exe">
      <img src="https://img.shields.io/badge/Descargar_Windows-.exe-3B82F6?style=for-the-badge&logo=windows&logoColor=white" alt="Descargar para Windows (.exe)" />
    </a>
    &nbsp;
    <a href="https://github.com/RocamanMC/RocaBuzon/releases/latest/download/RocaBuzon.apk">
      <img src="https://img.shields.io/badge/Descargar_Android-.apk-10B981?style=for-the-badge&logo=android&logoColor=white" alt="Descargar para Android (.apk)" />
    </a>
  </p>

  <p>
    <a href="https://github.com/RocamanMC/RocaBuzon/releases">Ver todas las releases</a>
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

- **P2P sin servidor central:** cada equipo guarda su propia cola de salida y entrega al instante cuando el destinatario se conecta.
- **Wi-Fi (LAN) + VPN:** funciona tanto en la misma red local (descubrimiento automático por UDP `42777`) como a través de VPN (`Tailscale`, `ZeroTier`, `WireGuard`, etc.) guardando ambas IPs por dispositivo sin sobrescribirse.
- **Flujo estilo LocalSend:** primero eliges **Archivo**, **Carpeta** (se envía archivo por archivo sin `.zip`, recreando la estructura real), **Texto** o **Pegar**, y luego eliges a qué equipo enviárselo.
- **Drag & Drop en Windows:** arrastra archivos o carpetas directamente sobre la ventana de RocaBuzon.
- **Compartir desde Android:** usa **Compartir → RocaBuzon** desde Galería, Chrome, WhatsApp o cualquier app.
- **Copiar texto, abrir enlaces y visor de fotos:** botón **Copiar** en mensajes, **Abrir enlace** automático para URLs y **Ver foto** integrado para imágenes (`PNG`, `JPG`, `WEBP`, `GIF`, `BMP`).
- **Grupos y seguridad (VLAN + PIN):** agrupa destinatarios con entrega independiente por persona, protege tu red con Subred/VLAN + PIN (hash SHA-256) y aviso al cerrar si hay envíos pendientes.
- **Personalización:** 24 iconos diferentes, nombres personalizados y filtros por dispositivo y estado.
- **Integridad y bajo consumo:** streaming TCP (`42778`) con verificación **SHA-256** y confirmación **ACK**.

## Puertos usados

| Protocolo | Puerto | Uso |
| :--- | :---: | :--- |
| UDP | `42777` | Descubrimiento automático en LAN |
| TCP | `42778` | Transferencia de archivos/mensajes y ACK |

> En Windows, la primera vez que lo abras pulsa **Permitir acceso** en **Red privada** en el Firewall de Windows.

## Compilar desde código fuente

### Windows (Rust + GPUI)
```powershell
cargo build --release
```
El ejecutable portable se genera en `target\release\roca.RocaBuzon.exe`.

### Android (Kotlin + Jetpack Compose)
```powershell
cd android
.\gradlew.bat assembleDebug
```
La APK se genera en `android\app\build\outputs\apk\debug\app-debug.apk`.
