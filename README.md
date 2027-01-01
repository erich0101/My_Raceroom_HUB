# My RaceRoom HUB

Aplicación de escritorio **standalone para Windows x64** de telemetría en tiempo real, HUD overlay transparente, gestión de setups, análisis comparativo por distancia, estrategia de combustible y diagnóstico de daños/aerodinámica para **RaceRoom Racing Experience** (`RRRE.exe`).

Construida con **Tauri v2 + Rust** en el backend y **React + TypeScript + Tailwind CSS + Canvas 2D/SVG** en el frontend, sin inyección de DLLs ni hooks de DirectX.

![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square&logo=windows)
![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri)
![Rust](https://img.shields.io/badge/Rust-stable-DEA584?style=flat-square&logo=rust)
![React](https://img.shields.io/badge/React-TypeScript-61DAFB?style=flat-square&logo=react)
![SQLite WAL](https://img.shields.io/badge/SQLite-WAL-003B57?style=flat-square&logo=sqlite)

---

## Vistas previas

> *Capturas reales de los componentes de la aplicación renderizados con datos de demostración.*

### HUD Overlay Transparente (Estilo Track Impulse)
![Vista previa del HUD Overlay](docs/images/hud-overview.png)

### Dashboard de Escritorio y Análisis
![Vista previa del Dashboard](docs/images/dashboard-overview.png)

---

## Características principales

### 1. Colector nativo `$R3E` a 60 Hz + SQLite WAL
- Lectura directa de la memoria compartida Win32 (`$R3E`, `r3e.h` v3.6) sin bloquear el juego.
- Validación estricta de versión, `NaN`, `Infinity`, saltos corruptos de distancia (`> 200 m`), teletransportes a boxes (`< -300 m`) y pausa.
- **Normalización espacial exacta cada 5.0 metros** (interpolación lineal para canales continuos y vecino más cercano para marchas).
- Persistencia asíncrona en **Cold Path** (`SQLite` en modo `WAL`) para mantener el hilo caliente de 60 Hz libre de consultas a disco.
- **Generador Mock 60 Hz integrado** (Nürburgring GP Sprint, Porsche 911 GT3 R, parrilla multiclase GT3/GT4) para probar todo el HUD y la base de datos sin abrir RaceRoom.

### 2. HUD Overlay Transparente (Click-Through)
Todos los widgets comparten una estética de vidrio oscuro de alto contraste inspirada en **Track Impulse**, con posicionamiento y escala persistentes por resolución (`16:9`, `21:9`, `32:9`) en `%APPDATA%/R3ETelemetry/config.json`.

| Widget | Qué muestra |
| :--- | :--- |
| **Cluster / Tacómetro (`gear_rpm`)** | Tacómetro analógico circular SVG (auto-escalado a `maxRpm`), marcha gigante, `km/h`, `RPM`, mini *Battle Bar*, `INCIDENTS`, `DELTA`, `ABS`/`TC`, curva/grip próximo, `THIS LAP`/`LAST`/`BEST`, reloj de carrera, badge `P#`, **alerta visual de banderas** (amarilla, azul, negra, B/N, blanca y cuadros), **nombre del piloto y auto**, fuel, grip y daño. |
| **Tabla de Posiciones + Relative (`relative`)** | *Battle Bar* superior (brecha verde/roja) + tabla moderna con badges inclinados `P#`, fila propia resaltada (`YOU`), clase (`GT3`/`GT4`), rating, reputación, gap, **3 micro-barras de sectores** (violeta/verde/ámbar), `BEST`, `LAST` y anillo de compuesto de neumático. |
| **Pedales y Volante (`pedals`)** | Traza en tiempo real de 2 s (Canvas 2D a 60 FPS) para acelerador, freno y embrague, barras verticales con degradado e indicador de ángulo real del volante en grados. |
| **Delta (`delta`)** | Diferencia de tiempo en vivo frente a *Mejor de sesión*, *Récord histórico (SQLite)* o *Archivo JSON cargado*. |
| **Neumáticos / Grip (`tyres`)** | 3 zonas térmicas por rueda, presión (`PSI` o `bar`), desgaste residual, temperatura de frenos, **% de grip individual** y badge de causa raíz (`OK`, `LOCK`, `SPIN`, `VEL/SLIP`, `SUCIO`, `PASTO`/`PIANO`, `PSI ↓`, `PSI ↑`). |
| **Combustible (`fuel`)** | Cascada automática de 3 niveles (`VIVO` → `HIST` → `EST`) con autonomía pre-calculada en **vueltas exactas/completas** y **minutos de carrera** desde boxes/vuelta 0, consumo/vuelta, ritmo de referencia y recarga sugerida. |
| **Radar de proximidad (`radar`)** | Radar cenital radial (`< 12 m`) con arcos de alerta en `< 8 m` y `< 3 m`. |
| **Alerta Dinámica de Frenada (`brake_alert`)** | Punto de frenada aprendido por curva ajustado dinámicamente según velocidad actual y nivel de grip efectivo. |
| **Daños / Control Aero (`damage_diag`)** | Esquema SVG superior del auto con severidad por subsistema (Aero, Suspensión por esquina `FL/FR/RL/RR`, Motor y Caja), zona afectada (delantera vs trasera), tendencia (`Subviraje`/`Sobreviraje` rápido), pérdida de carga `%`, penalización estimada de punta (`-km/h`), metros extra de frenada (`+m`), desvío de volante en recta (`°`) y último golpe registrado (`V# · ####m`). |

### 3. Dashboard de Escritorio
- **Monitor en Vivo**: contadores del colector, snapshot en tiempo real, resumen de combustible, sesiones y vueltas guardadas.
- **Calculadora Pre-Carrera de Combustible**: autocompletado desde el histórico SQLite por `(Auto · Circuito)` o sesión activa; calcula autonomía en vueltas + minutos y cuánto cargar **Por Tiempo** (`15m`–`60m` + opción *Tiempo + 1 vuelta*) o **Por Vueltas**, más margen de seguridad.
- **Diagnóstico de Daños & Aerodinámica**: desglose de los 4 subsistemas, impacto aerodinámico por eje, geometría de suspensión (`ΔAltura mm`, `ΔCaída °`, flatspots) e historial de los últimos 5 golpes en pista.
- **Setups & Diff**: CRUD manual de setups, clonado correlativo en 1 clic, asignación por sesión y tabla comparativa de diferencias.
- **Comparador de Trazas**: gráficos Canvas 2D alineados por distancia con crosshair sincronizado y zoom por arrastre.
- **Exportador IA**: genera un paquete JSON estructurado (`40–120 KB`, validado sin `null`/`NaN`/`Infinity`), CSV submuestreado cada 10 m, resumen Markdown y prompt prearmado en español para análisis técnico con IA.
- **Ajustes**: unidad de presión (`PSI`/`bar`), ventana óptima de presiones en caliente (presets `GT3/DTM`, `GT4/Cup`, `TCR`), modo de referencia delta y restablecimiento de layout.

---

## Arquitectura

```mermaid
flowchart LR
    R3E["RaceRoom ($R3E)<br/>o Mock 60 Hz"] --> COL["Collector Hot Path<br/>(60 Hz, cero SQL)"]
    COL --> VAL["Validator + Normalizer<br/>(5m linear grid)"]
    VAL --> ENG["Motores en RAM<br/>Delta · Fuel · Braking<br/>Damage/Aero · Opponents"]
    ENG --> IPC["Tauri IPC<br/>(telemetry:frame)"]
    IPC --> HUD["HUD Overlay Win32<br/>(Click-Through Transparent)"]
    IPC --> DASH["Dashboard Escritorio<br/>(Setup · Trazas · Export IA)"]
    VAL --> BW["BatchWriter Cold Path<br/>(Hilo dedicado)"]
    BW --> DB["SQLite WAL<br/>sessions · laps · lap_samples<br/>segments_cache · setups"]
    DB -.->|"Seed 1 vez al<br/>cambiar combo"| ENG
```

---

## Atajos globales de teclado

| Atajo | Acción |
| :--- | :--- |
| `Ctrl + Shift + H` | Activar / bloquear **Modo Edición** del HUD (mover, escalar y ocultar widgets) |
| `Ctrl + Shift + O` | Mostrar / ocultar completamente el HUD overlay |

> **Consejo:** En Modo Edición aparecen datos de vista previa para que puedas acomodar todos los widgets cómodamente incluso sin tener RaceRoom abierto.

---

## Requisitos e instalación

### Requisitos previos (Windows x64)
- **Node.js LTS** (`v20+`)
- **Rust** (`stable-x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** con la carga de trabajo *Desarrollo para el escritorio con C++* (`VCTools`)
- **Microsoft Edge WebView2 Runtime** (preinstalado en Windows 10/11 modernos)

### Clonar e instalar dependencias

```powershell
git clone https://github.com/erich0101/My_Raceroom_HUB.git
cd My_Raceroom_HUB
npm.cmd install
```

### Ejecutar en modo desarrollo

```powershell
npm.cmd run tauri dev
```

*(En PowerShell, si las políticas de ejecución bloquean `npm.ps1`, usa `npm.cmd`.)*

### Compilar instalador / ejecutable standalone

```powershell
npm.cmd run tauri build
```

Los artefactos generados quedarán en `src-tauri/target/release/bundle/`.

### Pruebas y verificación

```powershell
# Pruebas unitarias e integración en Rust (52 tests)
cargo test --manifest-path src-tauri/Cargo.toml

# Verificación de compilación del binario
cargo check --manifest-path src-tauri/Cargo.toml --bins

# Verificación de tipos TypeScript y bundle Vite
npm.cmd run build
```

---

## Notas y limitaciones conocidas

- **Daños en RaceRoom (`$R3E`)**: la API oficial expone un único valor `0.0–1.0` por subsistema (`engine`, `transmission`, `aerodynamics`, `suspension`) e indica que el de aerodinámica es orientativo. La localización del impacto (delantero/trasero/esquina) y las penalizaciones (`km/h`, `m` de frenada, subviraje/sobreviraje) se **estiman** a partir de fuerzas G, carga por rueda y `current_downforce` comparado contra la línea base en recta (`> 130 km/h`).
- **Datos exclusivos de iRacing**: RaceRoom no expone `SOF`, `iRating Gain` ni lluvia dinámica en `$R3E`, por lo que esos espacios muestran métricas nativas útiles (`Delta`, `Grip %`, `Combustible`, `Daño %`, `Rating`/`Reputación` de RaceRoom).
- **Configuración local**:
  - Layout del HUD y ventana de presiones: `%APPDATA%\R3ETelemetry\config.json`
  - Base de datos SQLite WAL: en el directorio de datos local de la app (excluida de Git por `.gitignore`).

---

## Hoja de ruta

- [x] **Fase 1**: Colector `$R3E` Win32, validación, normalización 5 m, Mock 60 Hz y SQLite WAL.
- [x] **Fase 2**: Overlay transparente Win32 click-through, atajos globales y widgets estilo Track Impulse.
- [x] **Fase 3**: Gestor de setups/diff, comparador de trazas y exportador IA (`JSON` + `CSV` + prompt).
- [x] **Extras**: Alerta dinámica de frenada + diagnóstico de grip por rueda, pre-cálculo de combustible (vueltas + minutos) + calculadora pre-carrera + alertas de exceso/falta en práctica, diagnóstico de daños/control aero, banderas, piloto/auto con medallón de avatar local, ancho fijo en cluster y rediseño UI de escritorio estilo **RaceRoom 2026**.
- [x] **Fase 4**: Ingeniero de pista local en español con cola de prioridades (`CRITICAL` / `WARNING` / `INFO`), bips preventivos de frenada (`800 Hz`, `60 ms` vía WinMM), caché local WAV instantáneo (`%APPDATA%\R3ETelemetry\tts_cache\`), **Piper TTS Offline** (`Ald es_MX`, `DaveFX`, `CarlFM`) con selector en vivo desde *Ajustes*, reglas anti-molestia (cooldown `10 s`, silencio en frenada, histéresis térmica `6°C`), banderas amarillas adelante/atrás, combustible pre-carrera, sectores, rivales por sector, consejos de presión en práctica, daños y consecuencias aerodinámicas.
