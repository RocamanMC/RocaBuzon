# RocaBuzon

Buzón asíncrono **P2P en red local** hecho en **Rust + GPUI**.

Diseñado para consumir muy pocos recursos en segundo plano: cuando quieres enviar archivos o mensajes a otro equipo (por ejemplo, el ordenador de tu hermana), los dejas en **cola local** en tu propio PC. Cuando el destinatario abre RocaBuzon (o su equipo se detecta en la LAN), descarga automáticamente lo pendiente, verifica integridad con SHA-256 y envía confirmación de entrega (**ACK**).

## Características (v0.1)

- **P2P sin servidor central** en red local.
- **Descubrimiento automático UDP** (`42777`) + **transferencia TCP** (`42778`) con streaming y verificación SHA-256.
- **Contactos / IPs guardados**: asigna nombres personalizados (ej. *Ordenador de mi hermana*), iconos, puerto y notas.
- **Filtros rápidos**: por dispositivo, estado (*Todos, En cola, Entregados, Recibidos, Enviados*) y búsqueda de texto.
- **Ultra bajo consumo**: motor P2P sobre un único hilo ligero de Tokio (`current_thread`).
- **Persistencia local** en `%APPDATA%\RocaBuzon` (`config.json`, `contacts.json`, `queue.json`) y descargas en `Descargas\RocaBuzon`.

## Compilar y ejecutar

```powershell
cargo run --release
```
