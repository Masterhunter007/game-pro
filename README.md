# 🎮 Game Pro v2.9

**Game Pro** es una suite de optimización, monitoreo y utilidades para gaming en Windows construida **100% en Rust nativo** (`egui`/`eframe`). Es ultra ligera, sin Electron ni procesos pesados en segundo plano, con una interfaz minimalista inspirada en **iOS/macOS** (temas Negro, Blanco y Gris).

---

## ✨ Características principales

* **📊 Dashboard y Estado de Juego:** Monitoreo en tiempo real de CPU y RAM con gráficas fluidas, cronómetro de sesión, tiempo encendido del PC (*uptime*), picos máximos y optimización en 1 clic.
* **🦀 Motor Rust & Optimización:**
  * Limpieza real de RAM en Windows (`EmptyWorkingSet`).
  * Ajuste de prioridad del proceso (`SetPriorityClass`).
  * Detección automática de instrucciones SIMD del procesador (`AVX-512` / `AVX2` / `SSE4.2`).
  * Liberación automática de RAM cada 30 minutos.
* **⚡ Rendimiento y Turbo:** Cambio real de planes de energía en Windows (`powercfg` Alto Rendimiento / Equilibrado) y ajuste de política térmica de refrigeración.
* **🌐 Red y Baja Latencia:** Vaciado real de caché DNS (`ipconfig /flushdns`), optimización de búfer TCP (`netsh`) y controles QoS.
* **🎧 Audio y Multimedia:** Ecualizador de 7 bandas con presets (*FPS / Pasos*, *Mundo Abierto*, *Chat Claro*), mezclador *Game vs Chat* y **controles multimedia reales** (Reproducir/Pausar, Siguiente, Anterior, Silenciar y Volumen) compatibles con Spotify, YouTube Music y Apple Music.
* **🎬 Captura y Overlay Flotante:** Mini HUD transparente siempre visible encima del juego y grabación rápida de clips de 30 segundos en MP4 (vía `ffmpeg`).
* **🎮 Biblioteca de Juegos:** Agrega cualquier `.exe` de tu PC y lánzalo directamente desde la app.

---

## ⌨️ Atajos globales en vivo

Funcionan incluso cuando estás dentro de un juego:

| Atajo | Acción |
| :--- | :--- |
| `Ctrl + Alt + T` | Activar / desactivar Turbo Boost |
| `Ctrl + Alt + O` | Mostrar / ocultar Mini Overlay HUD |
| `Ctrl + Alt + K` | Liberar RAM instantáneamente |
| `Ctrl + Alt + R` | Grabar clip de 30 segundos (`ffmpeg`) |

---

## 📥 Descarga e instalación

1. Ve a la pestaña **Actions** de este repositorio.
2. Entra a la ejecución más reciente con el check verde ✅.
3. Baja hasta **Artifacts** y descarga **`GamePro-Windows`**.
4. Descomprime el `.zip` y abre **`game_pro.exe`**.

### Requisitos y notas
* **Sistema:** Windows 10 / 11 (64 bits).
* **Permisos:** Para aplicar la optimización de red TCP (`netsh`), ejecuta `game_pro.exe` como **Administrador**.
* **Clips MP4:** La grabación directa requiere tener **`ffmpeg`** instalado en el sistema (o puedes usar `Win + Alt + G` de Windows).

---

## 🛠️ Compilación automática

El proyecto se compila automáticamente en la nube mediante **GitHub Actions** (`.github/workflows/build.yml`) con optimización `release` + `LTO` + `strip` para generar un ejecutable lo más ligero y rápido posible.
