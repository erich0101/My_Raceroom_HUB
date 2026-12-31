# **Especificación Técnica: RaceRoom Telemetry, CMRT-Style HUD & AI Setup Analyst (App Standalone)**

Documento normativo de arquitectura, contratos de datos, diseño de base de datos e ingeniería de audio para la implementación del ecosistema de telemetría y análisis para RaceRoom Racing Experience.

# **1\. Resumen Ejecutivo y Objetivos del Producto**

## **1.1 Propósito**

El sistema consiste en una aplicación de escritorio nativa, standalone y autocontenida para Microsoft Windows (x64). Su objetivo es operar mediante ejecución directa sin capas de virtualización (Docker), orquestadores de procesos manuales ni dependencias de navegadores web externos. La aplicación consume la telemetría en tiempo real expuesta por el simulador *RaceRoom Racing Experience* (`RRRE.exe`) mediante el mecanismo estándar de memoria compartida de Windows (`$R3E`), procesando y persistiendo los datos para alimentar una interfaz de visualización en vivo, un motor analítico y un pipeline de preparación de datos para agentes de Inteligencia Artificial.

## **1.2 Pilares Funcionales**

* **Colector de telemetría en vivo:** Lector nativo en Windows Shared Memory operando a 60 Hz con latencia inferior a 2 ms y validación estructural de memoria.  
* **HUD Overlay modular estilo CMRT Essential HUD:** Capa visual sin bordes, transparente, fijada siempre al frente (*always-on-top*), sin interrupción del foco de entrada (*click-through*) y reconfigurable en vivo mediante un modo de edición contextual.  
* **Motor de persistencia local SQLite:** Almacenamiento optimizado de sesiones, vueltas, sectores y muestras normalizadas uniformemente por distancia de pista, integrando un libro de cambios de setup manual.  
* **Pipeline de exportación para IA:** Generador automatizado de diagnósticos compactos en formatos `.json` y `.md` estructurados por tramos de pista y deltas relativos, complementado con un exportador `.csv` submuestreado y un generador de directivas de prompt para modelos de lenguaje.  
* **Ingeniero de pista local en español latino:** Módulo de audio offline compuesto por reproducción de baja latencia para avisos preventivos y síntesis de voz neuronal (TTS local) para telemetría de sector, gestión de consumo y análisis post-curva.

# **2\. Restricciones Técnicas y Decisiones de Arquitectura No Negociables**

## **2.1 Restricción de Plataforma (Windows x64 Exclusivo)**

La memoria compartida de RaceRoom está expuesta a través de las APIs Win32 `OpenFileMappingW` y `MapViewOfFile`. Toda la arquitectura de captura, resolución de punteros e invocaciones de sistema está confinada a la plataforma Windows x64.

## **2.2 Topología de Renderizado de Overlay (Borderless Windowed)**

El overlay opera exclusivamente sobre *RaceRoom Racing Experience* configurado en modo **Ventana sin bordes** (*Borderless Windowed*). Queda formalmente prohibida la inyección de bibliotecas dinámicas (DLL injection) y la interceptación (*hooking*) del pipeline de presentación de DirectX 9 o DirectX 11\. Esto previene penalizaciones de estabilidad por parches del ejecutable del juego y elimina falsos positivos en los sistemas de detección de trampas. La ventana del HUD debe utilizar flags nativos de Win32 para mantenerse por encima del juego e ignorar eventos del mouse durante la conducción.

## **2.3 Registro Manual de Setups**

La estructura expuesta en `$R3E` carece intencionalmente de la configuración mecánica granular (clicks de amortiguadores, presiones iniciales de setup, barras estabilizadoras, ángulos de ataque). La persistencia de setup se resuelve mediante un subsistema de etiquetado y versionado manual rápido por tanda (*stint*), permitiendo la clonación con un solo clic del setup anterior y la captura incremental de parámetros modificados.

## **2.4 Bifurcación entre Ruta Caliente y Ruta Fría**

* **Ruta Caliente (HUD en vivo y Audio Inmediato):** La lectura del bloque de memoria `$R3E` a 60 Hz actualiza una estructura en memoria RAM compartida por hilos. Las actualizaciones visuales se transmiten al runtime de UI mediante eventos internos de IPC o WebSocket local a 30–60 Hz. Ningún componente del HUD o del subsistema de audio de baja latencia puede realizar consultas `SELECT` directas a disco ni transacciones de base de datos durante la captura en vivo.  
* **Ruta Fría (Persistencia y Agregación):** Los paquetes de 60 Hz se encolan en un buffer circular en memoria. Al completarse un sector, una vuelta o transcurrir una ventana fija de tiempo (ej. cada 2 segundos), un hilo de trabajo asíncrono realiza la interpolación por distancia y escribe en lotes (*batch insert*) dentro de SQLite en una única transacción.

## **2.5 Normalización y Prohibición de Datos Crudos para Agentes IA**

Queda prohibido el envío de telemetría cruda temporal (60 Hz x 120 s \= 7.200 muestras multiparámetro) hacia modelos de lenguaje. La exportación primaria para consumo de IA debe reducir el volumen de datos entre un 95% y 98%, agrupando las métricas en sectores y segmentos geométricos normalizados por distancia de pista (intervalos de 100 a 250 metros o delimitaciones de curvas por gradiente de desaceleración).

# **3\. Stack Tecnológico y Estructura del Repositorio**

## **3.1 Decisiones del Stack**

* **Shell de Escritorio:** **Tauri v2**. Garantiza un empaquetado nativo ligero, huella de memoria mínima en comparación con Electron y acceso directo a APIs de Windows en Rust.  
* **Frontend (HUD y Panel de Control):** **React 18 / 19 \+ TypeScript \+ Tailwind CSS**. El renderizado de trazas gráficas de alta frecuencia (pedalera, radar) se implementa mediante `HTML5 Canvas 2D` desacoplado del árbol de reconciliación de React.  
* **Backend de Telemetría (Core):**  
  * *Opción Primaria (Recomendada):* **Rust nativo** integrado en el proceso core de Tauri mediante los crates `windows-sys` (o `windows`) para mapear `$R3E`. Unifica el ciclo de vida en un único binario ejecutable.  
  * *Opción Alternativa (Fallback):* Sidecar en **C\# (.NET 8 AOT)** utilizando la referencia oficial `r3e-api`, comunicándose con Tauri vía pipes nombrados locales (`Named Pipes`) en caso de que se requiera delegar el mantenimiento de la estructura de C++.  
* **Persistencia Local:** **SQLite 3** mediante el crate `rusqlite` con bindings directos. La base de datos opera bajo `PRAGMA journal_mode = WAL;` permitiendo lecturas concurrentes sin bloqueo del colector.  
* **Motor de Voz y Alertas:** Clips `.wav` PCM sin comprimir para respuestas instantáneas (\< 10 ms) procesados por el backend de Rust con el crate `rodio`, complementados con **Piper TTS** (binario standalone offline con modelo ONNX en español latino `es_MX` o `es_AR`) para mensajes dinámicos sintetizados en hilos de baja prioridad.

## **3.2 Estructura del Árbol de Directorios**

```
r3e-telemetry-app/
├── Cargo.toml
├── package.json
├── tauri.conf.json
├── tsconfig.json
├── tailwind.config.js
├── assets/
│   ├── audio/
│   │   ├── cues/
│   │   │   ├── beep_brake_point.wav
│   │   │   └── alert_chime.wav
│   │   └── voice_latam/
│   │       ├── delta_neg.wav
│   │       └── delta_pos.wav
│   └── piper/
│       ├── piper.exe
│       ├── es_MX-claude-high.onnx
│       └── es_MX-claude-high.onnx.json
├── src/
│   ├── index.html
│   ├── main.tsx
│   ├── shared/
│   │   ├── types/
│   │   │   ├── telemetry.ts
│   │   │   ├── setup.ts
│   │   │   ├── export.ts
│   │   │   └── events.ts
│   │   └── constants/
│   │       └── memory_flags.ts
│   ├── windows/
│   │   ├── hud/
│   │   │   ├── HudRoot.tsx
│   │   │   ├── components/
│   │   │   │   ├── PedalWidget.tsx
│   │   │   │   ├── GearRpmWidget.tsx
│   │   │   │   ├── DeltaWidget.tsx
│   │   │   │   ├── TyreBrakeWidget.tsx
│   │   │   │   ├── FuelWidget.tsx
│   │   │   │   ├── RelativeWidget.tsx
│   │   │   │   └── RadarWidget.tsx
│   │   │   └── hooks/
│   │   │       └── useHudTelemetry.ts
│   │   └── dashboard/
│   │       ├── DashboardRoot.tsx
│   │       ├── views/
│   │       │   ├── SetupManagerView.tsx
│   │       │   ├── AnalysisView.tsx
│   │       │   ├── ExporterView.tsx
│   │       │   └── SettingsView.tsx
│   │       └── components/
│   │           ├── LapTraceChart.tsx
│   │           └── SetupDiffTable.tsx
├── src-tauri/
│   ├── Cargo.toml
│   ├── build.rs
│   └── src/
│       ├── main.rs
│       ├── core/
│       │   ├── telemetry/
│       │   │   ├── mod.rs
│       │   │   ├── r3e_binding.rs
│       │   │   ├── shared_memory.rs
│       │   │   └── validator.rs
│       │   ├── db/
│       │   │   ├── mod.rs
│       │   │   ├── schema.rs
│       │   │   ├── connection.rs
│       │   │   ├── repository.rs
│       │   │   └── batch_writer.rs
│       │   ├── audio/
│       │   │   ├── mod.rs
│       │   │   ├── audio_engine.rs
│       │   │   ├── piper_driver.rs
│       │   │   └── priority_queue.rs
│       │   └── exporter/
│       │       ├── mod.rs
│       │       ├── segmentation.rs
│       │       └── json_builder.rs
│       └── commands/
│           ├── telemetry_cmd.rs
│           ├── setup_cmd.rs
│           └── export_cmd.rs
```

# **4\. Integración con RaceRoom Shared Memory (`$R3E`)**

## **4.1 Identificador y Ciclo de Vida**

El handle de memoria se obtiene invocando `OpenFileMappingW(FILE_MAP_READ, FALSE, "$R3E")`. Si el handle retornado es nulo (`NULL`), el colector asume que el proceso no está disponible y permanece en polling pasivo (1000 ms) sin penalización de CPU.

El ciclo de estados del colector es el siguiente:

```
[DISCONNECTED] -> (Handle $R3E válido) -> [WAITING_SESSION]
      ^                                         |
      |-- (Handle inválido / Proceso cerrado)   v
[PAUSED] <-------- (game_paused == 1) -------- [IN_MENU / ON_TRACK]
```

## **4.2 Validación y Consistencia de Memoria**

Para evitar corrupción por lectura en colisión o inicialización parcial, se implementa una rutina de descarte en el backend Rust:

1. Verificar que `version_major >= 2`. Si no coincide, pausar el procesamiento.  
2. Descartar el frame si variables críticas de control contienen `NaN` o valores infinitos (`f32::is_nan()`, `f32::is_infinite()`).  
3. Comprobar que `track_length > 0.0`.  
4. Validar que la variable de distancia (`lap_distance`) no reporte saltos instantáneos mayores a 200 metros por frame, a excepción del reinicio a zona cero al cruzar la meta.

## **4.3 Campos Mapeados de la Estructura `$R3E`**

| Dominio | Variable Interna C++ | Tipo | Factor / Conversión | Propósito Funcional |
| :---- | :---- | :---- | :---- | :---- |
| **Sesión / Pista** | `game_paused` | `i32` | Booleano (1/0) | Detención de telemetría activa |
|  | `in_pitlane` | `i32` | Booleano (1/0) | Filtrado de vueltas de salida/entrada |
|  | `session_type` | `i32` | Enum (Práctica, Qualy, Carrera) | Metadatos de la sesión |
|  | `session_phase` | `i32` | Enum (Green, Checkered, etc.) | Estado competitivo global |
|  | `track_id` / `layout_id` | `i32` | ID Numérico | Identificación unívoca del circuito |
|  | `track_length` | `f32` | Metros | Normalización de distancias de pista |
|  | `ambient_temp` / `track_temp` | `f32` | Grados Celsius | Contexto térmico de adherencia |
|  | `fuel_left` / `fuel_capacity` | `f32` | Litros | Monitor de consumo y estrategia |
| **Tiempos** | `completed_laps` | `i32` | Entero | Contador absoluto de vueltas |
|  | `lap_distance` | `f32` | Metros | Posición longitudinal en circuito |
|  | `lap_time_current_self` | `f32` | Segundos | Cronómetro en vivo |
|  | `lap_time_best_self` | `f32` | Segundos | Referencia base de delta |
|  | `sector_time_current_self` | `f32` | Segundos | Tiempo del sector en ejecución |
|  | `cut_track_warnings` | `i32` | Contador acumulativo | Invalidación de vuelta actual |
| **Inputs / Mecánica** | `car_speed` | `f32` | m/s \-\> multiplicar por 3.6 | Velocidad en km/h |
|  | `engine_rps` | `f32` | RPS \-\> rps \* (60 / 2pi) | RPM reales de motor |
|  | `upshift_rps` | `f32` | RPS \-\> RPM | Umbral de corte de shift lights |
|  | `gear` | `i32` | \-1=R, 0=N, 1..n=Marchas | Indicador de marcha engranada |
|  | `throttle_raw` / `brake_raw` | `f32` | Normalizado 0.0 a 1.0 | Visualización de inputs físicos |
|  | `steer_input_raw` | `f32` | Normalizado \-1.0 a \+1.0 | Ángulo del volante físico |
|  | `tc_setting` / `abs_setting` | `i32` | Nivel de mapa electrónico | Diagnóstico de ayudas dinámicas |
| **Neumáticos** | `tire_temp[4][3]` | `f32` | Celsius (Interior, Medio, Exterior) | Balance térmico por compuesto |
|  | `tire_pressure[4]` | `f32` | KPa \-\> Bar o PSI | Monitor de presiones |
|  | `tire_wear[4]` | `f32` | Escala 0.0 a 1.0 | Porcentaje de vida restante |
|  | `brake_temp[4]` | `f32` | Celsius | Estado térmico de discos/pastillas |
| **Físicas** | `acceleration_local` | `f32[3]` | Metros/segundo al cuadrado | Fuerzas G lateral, longitudinal, vertical |
| **Oponentes** | `driver_data[128]` | `struct[]` | Arreglo de competidores | Posición, distancias y tiempos de relativo |

## **4.4 Normalización y Detección de Cruce de Meta**

La distancia lineal de vuelta se normaliza restrictivamente al rango `[0.0, track_length]`. La condición de cruce de meta se determina mediante dos eventos concurrentes:

1. `completed_laps(t) == completed_laps(t-1) + 1`  
2. Discontinuidad métrica donde `lap_distance(t-1) > track_length * 0.95` y `lap_distance(t) < track_length * 0.05`.

Al registrarse la transición, se consolida la vuelta terminada y se transfieren las muestras del buffer a la cola de escritura de la base de datos.

# **5\. Esquema de Base de Datos Local (SQLite)**

La base de datos local SQLite implementa el modo WAL (*Write-Ahead Logging*) para habilitar transacciones concurrentes de lectura y escritura entre el frontend y el backend sin bloqueos de tabla.

## **5.1 DDL Completo**

l  
PRAGMA journal\_mode \= WAL;  
PRAGMA foreign\_keys \= ON;  
PRAGMA synchronous \= NORMAL;

\-- Tabla de versiones manuales de Setup  
CREATE TABLE IF NOT EXISTS setups (  
id INTEGER PRIMARY KEY AUTOINCREMENT,  
car\_id INTEGER NOT NULL,  
car\_name TEXT NOT NULL,  
track\_id INTEGER NOT NULL,  
track\_name TEXT NOT NULL,  
tag TEXT NOT NULL,  
parent\_setup\_id INTEGER,  
notes TEXT,  
params\_json TEXT NOT NULL,  
created\_at DATETIME DEFAULT CURRENT\_TIMESTAMP,  
FOREIGN KEY(parent\_setup\_id) REFERENCES setups(id) ON DELETE SET NULL  
);

\-- Tabla de Sesiones capturadas  
CREATE TABLE IF NOT EXISTS sessions (  
id INTEGER PRIMARY KEY AUTOINCREMENT,  
sim TEXT NOT NULL DEFAULT 'RaceRoom',  
track\_id INTEGER NOT NULL,  
track\_name TEXT NOT NULL,  
layout\_id INTEGER NOT NULL,  
track\_length\_m REAL NOT NULL,  
car\_id INTEGER NOT NULL,  
car\_name TEXT NOT NULL,  
session\_type TEXT NOT NULL,  
ambient\_temp\_c REAL,  
track\_temp\_c REAL,  
setup\_id INTEGER,  
started\_at DATETIME NOT NULL,  
ended\_at DATETIME,  
notes TEXT,  
FOREIGN KEY(setup\_id) REFERENCES setups(id) ON DELETE SET NULL  
);

\-- Tabla de Vueltas completadas  
CREATE TABLE IF NOT EXISTS laps (  
id INTEGER PRIMARY KEY AUTOINCREMENT,  
session\_id INTEGER NOT NULL,  
lap\_number INTEGER NOT NULL,  
lap\_time\_sec REAL NOT NULL,  
sector\_1\_sec REAL,  
sector\_2\_sec REAL,  
sector\_3\_sec REAL,  
is\_valid INTEGER NOT NULL DEFAULT 1,  
is\_outlap INTEGER NOT NULL DEFAULT 0,  
is\_inlap INTEGER NOT NULL DEFAULT 0,  
fuel\_start\_l REAL,  
fuel\_used\_l REAL,  
max\_speed\_kmh REAL,  
min\_speed\_kmh REAL,  
avg\_speed\_kmh REAL,  
created\_at DATETIME DEFAULT CURRENT\_TIMESTAMP,  
FOREIGN KEY(session\_id) REFERENCES sessions(id) ON DELETE CASCADE  
);

\-- Tabla de Muestras continuas normalizadas por distancia (intervalos fijos de 5m o 10m)  
CREATE TABLE IF NOT EXISTS lap\_samples (  
lap\_id INTEGER NOT NULL,  
dist\_m REAL NOT NULL,  
time\_from\_lap\_start\_sec REAL NOT NULL,  
speed\_kmh REAL NOT NULL,  
throttle\_pct REAL NOT NULL,  
brake\_pct REAL NOT NULL,  
clutch\_pct REAL NOT NULL,  
steer\_norm REAL NOT NULL,  
gear INTEGER NOT NULL,  
rpm REAL NOT NULL,  
g\_lat REAL NOT NULL,  
g\_lon REAL NOT NULL,  
tyre\_temp\_fl\_c REAL NOT NULL,  
tyre\_temp\_fr\_c REAL NOT NULL,  
tyre\_temp\_rl\_c REAL NOT NULL,  
tyre\_temp\_rr\_c REAL NOT NULL,  
tyre\_wear\_fl\_pct REAL NOT NULL,  
tyre\_wear\_fr\_pct REAL NOT NULL,  
tyre\_wear\_rl\_pct REAL NOT NULL,  
tyre\_wear\_rr\_pct REAL NOT NULL,  
brake\_temp\_fl\_c REAL NOT NULL,  
brake\_temp\_fr\_c REAL NOT NULL,  
brake\_temp\_rl\_c REAL NOT NULL,  
brake\_temp\_rr\_c REAL NOT NULL,  
PRIMARY KEY(lap\_id, dist\_m),  
FOREIGN KEY(lap\_id) REFERENCES laps(id) ON DELETE CASCADE  
);

\-- Tabla de Segmentos precalculados para acelerar comparaciones de setup y prompts de IA  
CREATE TABLE IF NOT EXISTS segments\_cache (  
id INTEGER PRIMARY KEY AUTOINCREMENT,  
lap\_id INTEGER NOT NULL,  
segment\_index INTEGER NOT NULL,  
start\_dist\_m REAL NOT NULL,  
end\_dist\_m REAL NOT NULL,  
elapsed\_time\_sec REAL NOT NULL,  
entry\_speed\_kmh REAL NOT NULL,  
min\_speed\_kmh REAL NOT NULL,  
exit\_speed\_kmh REAL NOT NULL,  
brake\_start\_dist\_m REAL,  
throttle\_full\_dist\_m REAL,  
coasting\_time\_sec REAL NOT NULL,  
avg\_tyre\_temp\_c REAL NOT NULL,  
FOREIGN KEY(lap\_id) REFERENCES laps(id) ON DELETE CASCADE  
);

\-- Índices de alto rendimiento para búsqueda y filtrado  
CREATE INDEX IF NOT EXISTS idx\_sessions\_car\_track ON sessions(car\_id, track\_id);  
CREATE INDEX IF NOT EXISTS idx\_laps\_session\_valid ON laps(session\_id, is\_valid);  
CREATE INDEX IF NOT EXISTS idx\_samples\_lookup ON lap\_samples(lap\_id, dist\_m);  
CREATE INDEX IF NOT EXISTS idx\_segments\_lap ON segments\_cache(lap\_id, segment\_index);

````

### 5.2 Justificación de la Normalización Espacial
Almacenar muestras de telemetría indexadas estrictamente por distancia recorrida (`dist_m` a pasos discretos de 5 metros mediante interpolación lineal de los frames de 60 Hz) en lugar de intervalos basados en tiempo resuelve dos problemas de simracing:
1. Elimina la necesidad de alineación algorítmica compleja (como *Dynamic Time Warping*) en el comparador visual. Una curva ubicada en el metro 1.250 se evalúa exactamente en el mismo índice de registro para cualquier vuelta.
2. Reduce la huella de datos en disco a aproximadamente 800 a 1.000 filas por vuelta de un circuito promedio de 4.5 km, acelerando las sentencias de unión (`JOIN`) y la generación de métricas para la IA.

## 6. Diseño del HUD Overlay Estilo CMRT (Ventana Transparente)

### 6.1 Propiedades de la Ventana en Tauri v2
El overlay se ejecuta en un proceso de ventana secundario aislado del panel de administración:
* `transparent`: `true`
* `decorations`: `false`
* `alwaysOnTop`: `true`
* `skipTaskbar`: `true`
* `resizable`: `false`
* `fullscreen`: `true` (mapeada a la resolución del monitor activo)

La propiedad `ignoreCursorEvents(true)` se activa por defecto en el arranque mediante el comando nativo de Tauri Win32:

```rust
// Invocación a nivel de ventana para Windows API
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT
};

pub fn set_click_through(hwnd: isize, enable: bool) {
    unsafe {
        let initial_style = GetWindowLongW(hwnd as _, GWL_EXSTYLE);
        if enable {
            SetWindowLongW(hwnd as _, GWL_EXSTYLE, initial_style | WS_EX_LAYERED as i32 | WS_EX_TRANSPARENT as i32);
        } else {
            SetWindowLongW(hwnd as _, GWL_EXSTYLE, initial_style & !(WS_EX_TRANSPARENT as i32));
        }
    }
}
````

## **6.2 Atajos Globales y Modo de Edición**

* `Ctrl + Shift + H`: Alterna el **Modo Edición**. Desactiva `WS_EX_TRANSPARENT`, dibuja bordes de delimitación sutiles (`1px dashed #64748B`), activa manijas de arrastre (*drag handles*) en cada widget y visualiza las coordenadas relativas en píxeles.  
* `Ctrl + Shift + O`: Alterna la visibilidad global (*Master Visibility Toggle*) de todos los componentes activos del HUD.

Las coordenadas de posición y factores de escala de cada widget se persisten localmente en `%APPDATA%/R3ETelemetry/config.json` serializadas por resolución de pantalla detectada:

```
{
  "resolution": "2560x1440",
  "widgets": {
    "pedals": { "x": 1150, "y": 1220, "scale": 1.0, "visible": true },
    "gear_rpm": { "x": 1230, "y": 1100, "scale": 1.1, "visible": true },
    "delta": { "x": 1180, "y": 250, "scale": 1.0, "visible": true },
    "tyres": { "x": 180, "y": 1150, "scale": 0.95, "visible": true },
    "fuel": { "x": 420, "y": 1280, "scale": 0.9, "visible": true },
    "relative": { "x": 2180, "y": 750, "scale": 1.0, "visible": true },
    "radar": { "x": 1200, "y": 680, "scale": 1.0, "visible": true }
  }
}
```

## **6.3 Especificaciones de Estilo y Catálogo de Widgets**

* **Estética General:** Fondo oscuro minimalista `rgba(12, 14, 18, 0.82)`, bordes con grosor exacto de `1px` en color `rgba(255, 255, 255, 0.08)`, tipografía sans-serif de grado técnico con soporte para espaciado tabular (`font-variant-numeric: tabular-nums`).

```
.cmrt-panel {
  background-color: rgba(12, 14, 18, 0.82);
  border: 1px solid rgba(255, 255, 255, 0.08);
  border-radius: 4px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
  font-family: 'Inter', -apple-system, sans-serif;
  font-variant-numeric: tabular-nums;
  backdrop-filter: blur(4px);
}
```

* **Widget 1: Pedales y Ángulo de Dirección**  
  * Tres barras verticales de ancho 12px y alto 120px: Acelerador (`#22C55E`), Freno (`#EF4444`), Embrague (`#3B82F6`).  
  * Canvas de 2 segundos que renderiza el historial de inputs continuos mediante curvas deslizantes.  
  * Línea horizontal indicadora del ángulo de dirección en grados reales calculada a partir de `steer_input_raw`.  
* **Widget 2: Marcha, Velocidad y Shift Lights**  
  * Bloque numérico principal: Marcha en tipografía de alto contraste (tamaño 48pt). Neutro (`N`) en `#EAB308`, Reversa (`R`) en `#EF4444`.  
  * Indicador de velocidad en km/h (`tabular-nums`, tamaño 18pt).  
  * Barra de RPM lineal superior con matriz de 10 segmentos LED: 4 verdes (60–80% del rango útil), 3 amarillos (80–92%), 3 rojos (92–98%) y parpadeo general en azul cuando `engine_rps >= upshift_rps`.  
  * Badges activos para TC y ABS que iluminan en amarillo cuando el juego detecta intervención activa.  
* **Widget 3: Delta de Tiempo en Vivo**  
  * Valor textual grande: `+0.24` en rojo (`#EF4444`), `-0.18` en verde (`#22C55E`).  
  * Barra horizontal centrada en 0 con rango dinámico de \+/- 1.0 segundo.  
  * Selector del objetivo de referencia: Vuelta óptima de la sesión actual, récord histórico con el setup activo, o vuelta cargada desde un archivo exportado.  
* **Widget 4: Neumáticos y Frenos**  
  * Esquema representativo de cuatro ruedas con 3 zonas de temperatura superficial por neumático (interior, media, exterior) con gradiente cromático: azul (\< 70°C), verde óptimo (75°C – 95°C), naranja (95°C – 105°C) y rojo (\> 105°C).  
  * Presión de aire en PSI / bar dentro del contorno.  
  * Barra horizontal de desgaste residual con alerta de cambio de color al descender del 30%.  
  * Temperatura de disco de freno con indicador de color blanco cuando excede los 750°C.  
* **Widget 5: Combustible y Gestión de Parada**  
  * Volumen total restante en litros.  
  * Consumo promedio por vuelta calculada tras un mínimo de 2 vueltas limpias consecutivas.  
  * Autonomía proyectada en número de vueltas enteras (`vueltas_restantes = combustible_actual / consumo_por_vuelta`).  
  * Cálculo sugerido de recarga para finalizar el tiempo de carrera estipulado.  
* **Widget 6: Relativo (Radar de Tiempos)**  
  * Listado vertical ordenado por posición en pista con los 3 autos delante y los 3 detrás.  
  * Columnas: Posición general, Número, Nombre del piloto truncado a 12 caracteres, Diferencia de tiempo relativa (+/- s) y código de color según clase de vehículo.  
* **Widget 7: Radar de Proximidad**  
  * Canvas central activado únicamente cuando un competidor se encuentra en un radio inferior a 12 metros.  
  * Vista cenital del vehículo propio en el centro con cajas delimitadoras representando los autos adyacentes, cambiando de color según proximidad (amarillo: 8 m, rojo: \< 3 m).

# **7\. Panel de Análisis de Escritorio y Gestión de Setups**

## **7.1 Arquitectura del Dashboard**

El panel de control es una ventana estándar de escritorio administrada por Tauri, diseñada para utilizarse fuera de pista o en un segundo monitor. Permite la visualización global de la base de datos sin requerir que RaceRoom esté en ejecución.

## **7.2 Módulo de Gestión de Setups (Manual Diffing)**

* **Captura Rápida de Parámetros:** Formulario técnico agrupado por subconjuntos mecánicos:  
  * *Neumáticos:* Presiones en frío (FL, FR, RL, RR) y ángulos de caída (*camber*) y convergencia (*toe*).  
  * *Suspensión:* Muelles (*springs*), barras estabilizadoras (*anti-roll bars* delantera y trasera), altura de carrocería (*ride height*).  
  * *Amortiguación:* Compresión y rebote lento y rápido.  
  * *Transmisión y Frenos:* Reparto de frenada (*brake bias*), presión máxima, bloqueo de diferencial en aceleración y desaceleración.  
  * *Aerodinámica:* Carga de alerón delantero y trasero.  
  * *Electrónica:* Mapas de motor, control de tracción y corte de ABS.  
* **Función de Clonación:** Permite duplicar el registro del setup base con un clic asignándole un sufijo correlativo (`v1_base` \-\> `v2_ala_baja`), permitiendo modificar únicamente los valores que han cambiado.  
* **Setup Diff Engine:** Compara dos setups en base de datos resaltando en verde o rojo las variaciones puntuales en una tabla comparativa dedicada.

## **7.3 Comparador de Trazas de Telemetría**

* **Selector Sincronizado:** Permite emparejar una Vuelta A (Línea de base) contra una Vuelta B (Vuelta objetivo).  
* **Canales en el Eje X (Distancia):** Gráficas alineadas estrictamente de 0 a `track_length_m` que muestran:  
  1. *Delta Temporal:* Representación de la evolución acumulada de ganancia o pérdida en segundos.  
  2. *Velocidad:* Superposición de curvas de velocidad punta, desaceleración y velocidad mínima en vértice.  
  3. *Inputs del Conductor:* Gráfica de porcentaje de acelerador (0–100%) y presión de freno (0–100%).  
  4. *Marcha y RPM:* Indicación continua de la marcha seleccionada en cada punto de la pista.  
  5. *Balance Térmico:* Temperaturas y desgaste de neumáticos proyectados a lo largo del recorrido.  
* **Filtros de Exclusión:** Exclusión automática de vueltas marcadas con `is_outlap = 1`, `is_inlap = 1` o `is_valid = 0` (cortes de pista o banderas negras) para no sesgar promedios ni referencias.

# **8\. Motor de Exportación Optimizado para Agentes/Chats de IA**

## **8.1 Estrategia de Exportación en Dos Niveles**

El motor reduce la telemetría a una representación analítica estructurada para modelos de lenguaje:

1. **Archivo Principal (`.json` y opcional `.md`):** `comparativa_<track>_<setupA>_vs_<setupB>.json`. Contiene metadatos, diferencias mecánicas de setup, agregados estadísticos y la descomposición técnica por sectores y segmentos geométricos de la pista.  
2. **Archivo Secundario (`.csv`):** `trazas_<track>_<setupA>_vs_<setupB>.csv`. Submuestreado cada 10 metros, con las variables esenciales de velocidad, posición del acelerador, freno y delta para permitir trazado de curvas mediante herramientas de ejecución de código.

## **8.2 Contrato de Datos JSON para IA**

```
{
  "meta": {
    "sim": "RaceRoom Racing Experience",
    "track_name": "Nürburgring Grand Prix",
    "layout_name": "Sprint",
    "track_length_m": 3629.0,
    "car_name": "Porsche 911 GT3 R (992)",
    "timestamp_export": "2025-05-18T15:30:00Z",
    "ambient_temp_c": 22.4,
    "track_temp_c": 31.8
  },
  "setup_diff": {
    "setup_a_tag": "v1_base",
    "setup_b_tag": "v2_rear_wing_minus1",
    "changed_fields": [
      {
        "component": "aerodynamics",
        "parameter": "rear_wing_angle",
        "value_a": 9,
        "value_b": 8,
        "unit": "clicks"
      },
      {
        "component": "brakes",
        "parameter": "brake_bias_front",
        "value_a": 56.5,
        "value_b": 55.5,
        "unit": "pct"
      }
    ]
  },
  "comparison_summary": {
    "best_lap_a_sec": 92.450,
    "best_lap_b_sec": 92.110,
    "delta_lap_sec": -0.340,
    "top5_avg_lap_a_sec": 92.680,
    "top5_avg_lap_b_sec": 92.240,
    "consistency_stddev_a": 0.165,
    "consistency_stddev_b": 0.098,
    "fuel_consumption_per_lap_l_a": 2.85,
    "fuel_consumption_per_lap_l_b": 2.82,
    "tyre_wear_per_lap_pct_a": { "fl": 0.42, "fr": 0.38, "rl": 0.35, "rr": 0.33 },
    "tyre_wear_per_lap_pct_b": { "fl": 0.39, "fr": 0.36, "rl": 0.37, "rr": 0.34 }
  },
  "sectors": [
    {
      "sector": 1,
      "time_a_sec": 30.120,
      "time_b_sec": 29.950,
      "delta_sec": -0.170,
      "vmax_kmh_a": 235.4,
      "vmax_kmh_b": 238.2,
      "vmin_kmh_a": 64.2,
      "vmin_kmh_b": 65.0
    },
    {
      "sector": 2,
      "time_a_sec": 34.210,
      "time_b_sec": 34.110,
      "delta_sec": -0.100,
      "vmax_kmh_a": 210.1,
      "vmax_kmh_b": 211.5,
      "vmin_kmh_a": 78.5,
      "vmin_kmh_b": 77.8
    },
    {
      "sector": 3,
      "time_a_sec": 28.120,
      "time_b_sec": 28.050,
      "delta_sec": -0.070,
      "vmax_kmh_a": 242.0,
      "vmax_kmh_b": 244.8,
      "vmin_kmh_a": 92.1,
      "vmin_kmh_b": 92.5
    }
  ],
  "segments_analysis": [
    {
      "segment_id": "T1_Castrol_S",
      "start_dist_m": 250.0,
      "end_dist_m": 620.0,
      "delta_time_sec": -0.120,
      "min_speed_kmh_a": 64.2,
      "min_speed_kmh_b": 66.1,
      "min_speed_delta_kmh": 1.9,
      "brake_start_dist_m_a": 322.0,
      "brake_start_dist_m_b": 328.5,
      "brake_start_delta_m": 6.5,
      "entry_brake_pct_avg_a": 94.2,
      "entry_brake_pct_avg_b": 88.5,
      "coasting_pct_a": 12.4,
      "coasting_pct_b": 4.1,
      "throttle_full_delay_m_a": 48.0,
      "throttle_full_delay_m_b": 36.2,
      "tyre_temp_peak_c_fl_a": 98.2,
      "tyre_temp_peak_c_fl_b": 95.4
    },
    {
      "segment_id": "T2_Mercedes_Arena",
      "start_dist_m": 620.0,
      "end_dist_m": 1100.0,
      "delta_time_sec": -0.050,
      "min_speed_kmh_a": 72.1,
      "min_speed_kmh_b": 71.8,
      "min_speed_delta_kmh": -0.3,
      "brake_start_dist_m_a": 685.0,
      "brake_start_dist_m_b": 684.0,
      "brake_start_delta_m": -1.0,
      "entry_brake_pct_avg_a": 85.0,
      "entry_brake_pct_avg_b": 86.2,
      "coasting_pct_a": 8.0,
      "coasting_pct_b": 7.5,
      "throttle_full_delay_m_a": 52.0,
      "throttle_full_delay_m_b": 50.5,
      "tyre_temp_peak_c_fl_a": 96.0,
      "tyre_temp_peak_c_fl_b": 95.8
    }
  ]
}
```

## **8.3 Formato del Prompt Prearmado**

El botón **"Copiar Prompt \+ Resumen"** genera una directiva de ingeniería de contexto con la siguiente estructura:

```
Actúa como un Ingeniero de Pista de Competición y Especialista en Dinámica Vehicular para RaceRoom Racing Experience.

Analiza la comparativa adjunta entre el Setup A (Línea de base) y el Setup B (Modificado) para el auto y circuito indicados.

Instrucciones de análisis obligatorias:
1. DESACOPLAMIENTO DE FACTORES: Separa de forma explícita qué ganancias o pérdidas de tiempo provienen de la física modificada del auto (velocidades puntas en recta, rotación mecánica en vértice) frente a las variaciones provocadas por el estilo de conducción del piloto (puntos de frenada anticipados o retrasados, porcentaje de coasting, modulación del acelerador).
2. TRAMOS CRÍTICOS: Identifica los 2 o 3 segmentos donde se produce la mayor pérdida de tiempo relativo o donde se compromete la estabilidad en la salida de curva.
3. RECOMENDACIÓN UNITARIA: Propón UN ÚNICO cambio de setup prioritario para la siguiente tanda de pruebas (especificando componente, parámetro y magnitud de clicks/valor). Justifica técnicamente cómo ese ajuste resolverá la deficiencia principal sin desestabilizar otras fases de la curva.

A continuación, los datos estructurados:
[PEGAR AQUÍ EL CONTENIDO DE comparativa_<track>_<setupA>_vs_<setupB>.json]
```

# **9\. Ingeniero de Pista Local / Alertas de Voz en Español Latino**

## **9.1 Motor de Audio Asíncrono**

El hilo de audio en Rust procesa una cola de prioridad no bloqueante con tres niveles jerárquicos:

* `CRITICAL` (Prioridad 1): Alertadores de daño de motor inminente, sobrecalentamiento crítico de neumáticos (\> 115°C) o nivel de reserva de combustible (\< 1.5 vueltas). Interrumpe cualquier mensaje informativo en reproducción.  
* `WARNING` (Prioridad 2): Avisos de punto de frenado preventivo (tonos de frecuencia pura / bips) y límites de delta de vuelta.  
* `INFO` (Prioridad 3): Delimitaciones de tiempo por sector, balances dinámicos post-curva y balances de tanda emitidos por Piper TTS.

## **9.2 Reglas de Disparo y Síntesis Offline**

* **Tiempos y Deltas de Sector:** Se disparan en una ventana de 15 a 30 metros tras cruzar la línea de detección de cada sector.  
  * Regla: Si `abs(delta_sector) >= 0.05 s`, se reproduce el aviso de voz: *"Sector uno, dos décimas más rápido"* o *"Sector dos, una décima abajo"*. Si la diferencia es menor a 0.05 s, se omite para evitar saturación verbal.  
* **Aviso Preventivo de Frenado (Bip Corto):**  
  * Para evitar la latencia de procesamiento de una frase verbal en el cerebro del piloto, el sistema emite un pulso senoidal corto de 800 Hz y 60 ms de duración.  
  * El disparo ocurre evaluando: `lap_distance_actual >= (brake_start_dist_referencia - compensacion_velocidad)`, donde la compensación anticipa entre 30 y 60 metros según el valor instantáneo de `car_speed`.  
* **Coaching Post-Curva en Recta:**  
  * Si en el vértice de una curva la velocidad mínima del auto fue inferior en más de 4 km/h respecto a la mejor vuelta, o el piloto aplicó un frenado con arrastre excesivo (*coasting* prolongado), el sistema encola la retroalimentación técnica.  
  * Condición de reproducción: Solo se ejecuta si el auto ya salió de la curva, el pedal de acelerador está a más del 90%, el volante tiene un ángulo menor a 15 grados y no hay zonas de frenada en los próximos 200 metros.  
  * Ejemplo de salida de voz: *"Entrada pasada en curva tres, dos décimas perdidas en aceleración"*.

## **9.3 Reglas Anti-Molestia y Modos Operativos**

* **Cooldown de Mensajes:** Período de silencio obligatorio de 10 segundos entre mensajes verbales de nivel `INFO`.  
* **Prohibición en Zona de Frenado:** Queda suspendida la reproducción de cualquier mensaje de voz de nivel `INFO` si `brake_pct > 10%` o si la desaceleración longitudinal excede los `0.8 G`.  
* **Histéresis Térmica:** Una alerta de temperatura no volverá a dispararse hasta que el valor descienda 6°C por debajo del umbral de activación antes de volver a subir.  
* **Selector de Modo en UI:**  
  * `Silencio`: Desactiva completamente el sistema de audio.  
  * `Solo bips y críticos`: Tonos preventivos de frenada y alertas mecánicas graves.  
  * `Ingeniero Completo`: Incluye coaching post-curva, balances de sector y telemetría de combustible.

# **10\. Plan de Implementación por Fases**

## **Fase 1: MVP Base (Colector Shared Memory y SQLite WAL)**

* Implementar bindings Win32 (`OpenFileMappingW`) en Rust.  
* Configurar la máquina de estados del colector y la validación de frames a 60 Hz.  
* Construir la capa de base de datos SQLite con tablas normalizadas por distancia de 5 metros y modo WAL.  
* Desarrollar pruebas unitarias de persistencia masiva y validación con telemetría simulada.

## **Fase 2: HUD Modular CMRT en Vivo**

* Crear la ventana secundaria transparente y *always-on-top* en Tauri v2.  
* Desarrollar la rutina Win32 para `WS_EX_TRANSPARENT` y conmutación de *click-through*.  
* Implementar el modo de edición (hotkey `Ctrl+Shift+H`), persistencia de layouts en `config.json` y componentes de visualización:  
  * Widget de Pedales y Ángulo de giro con Canvas 2D.  
  * Widget de Marcha, Velocidad y RPM con lógica de *shift lights*.  
  * Widget de Delta en tiempo real versus mejor vuelta.  
  * Widget térmico y presiones de 4 neumáticos.

## **Fase 3: Setup Logger, Análisis y Exportación IA**

* Desarrollar la ventana de dashboard de escritorio principal.  
* Diseñar el CRUD de setups, función de clonado rápido y cálculo de diferencias (*diff*).  
* Implementar el visualizador de trazas de telemetría comparativa con sincronización por distancia.  
* Construir el motor de segmentación geométrica de circuitos (identificación de curvas por derivada de velocidad).  
* Implementar la exportación del contrato JSON para IA, generación de CSV submuestreado a 10 metros y botón de copiado de prompt contextual.

## **Fase 4: Ingeniero de Audio Local y Widgets Secundarios**

* Integrar el reproductor de audio PCM (`rodio`) para bips de frenado de baja latencia.  
* Implementar el pipeline offline de síntesis de voz con Piper TTS en español latino.  
* Codificar los algoritmos de detección de post-curva y validación de recta libre para retroalimentación técnica.  
* Integrar los widgets complementarios del HUD: Monitor de Combustible, Relativo de pilotos y Radar cenital de proximidad.

# **11\. Criterios de Aceptación y Casos Borde**

## **11.1 Criterios de Aceptación Cuantitativos**

* **Consumo de Recursos:** El hilo de lectura del colector debe mantener un uso sostenido de CPU inferior al 1.0% en procesadores x64 modernos. El consumo agregado de CPU de toda la aplicación en modo overlay (Tauri \+ React \+ Canvas) no debe exceder el 3.5%.  
* **Latencia de Audio Crítico:** El pulso sonoro preventivo de frenada debe emitirse dentro de una ventana máxima de 15 ms respecto al cruce del punto métrico programado.  
* **Integridad del JSON de Exportación:** El archivo generado para IA debe tener un tamaño promedio de entre 40 KB y 120 KB, excluyendo de forma estricta cualquier valor `null`, `NaN` o `Infinity`.  
* **Precisión de Normalización por Distancia:** Las muestras de vuelta interpoladas no deben mostrar desviaciones longitudinales superiores a \+/- 2.5 metros respecto a la geometría de pista.

## **11.2 Manejo de Casos Borde**

* **Cierre Abrupto o Caída del Simulador (`RRRE.exe` Crash):** El colector debe capturar el error de lectura, vaciar el buffer en memoria hacia SQLite marcando la vuelta actual como no finalizada (`is_valid = 0`), cerrar los descriptores de archivo y volver al estado `DISCONNECTED` sin bloquear el frontend ni generar fallos de proceso.  
* **Teletransporte a Boxes / Reset a Pista:** Si `lap_distance` experimenta una variación negativa superior a 300 metros sin transitar por el cruce normal de meta, la vuelta activa se marca como inválida y se descartan sus muestras para evitar aberraciones estadísticas.  
* **Pausa Prolongada:** Al detectarse `game_paused == 1`, se detiene de inmediato el reloj de cálculo interno de combustible y deltas de tiempo para no registrar promedios erróneos por inactividad.  
* **Resoluciones Ultranchas (Ultrawide / Triple Pantalla):** El HUD debe admitir resoluciones comunes (16:9, 21:9, 32:9) mapeando el overlay en coordenadas globales fijas y permitiendo posicionar cada widget en cualquier área del monitor principal sin deformación geométrica.

# **12\. Prompt de Arranque para el Agente de Desarrollo**

```
Lee exhaustivamente esta Especificación Técnica para la aplicación standalone de telemetría de RaceRoom Racing Experience.

Tu objetivo de implementación inmediato está delimitado EXCLUSIVAMENTE a la FASE 1:
1. Configurar la estructura de carpetas en Tauri v2 con Rust en el backend y TypeScript en el frontend.
2. Implementar el módulo de lectura de memoria compartida para Windows en `src-tauri/src/core/telemetry/shared_memory.rs` accediendo a '$R3E' mediante APIs nativas de Win32, asegurando validación de versiones y descarte de valores corruptos (NaN, infinitos).
3. Configurar SQLite mediante rusqlite con modo WAL activo y crear la estructura de tablas para sesiones, vueltas y muestras indexadas uniformemente cada 5 metros según el DDL normativo de la Sección 5.
4. Implementar un generador de telemetría simulada (mock generator) que replique la struct de RaceRoom a 60 Hz para probar todo el flujo de captura y persistencia sin requerir el juego en ejecución.
5. Desarrollar pruebas unitarias completas para:
   - Validación de consistencia de memoria.
   - Algoritmo de normalización e interpolación lineal de muestras de telemetría por distancia (5 metros).
   - Detección de paso por meta y marcado de vueltas inválidas.

No implementes componentes visuales del HUD (Fase 2) ni módulos de audio/TTS (Fase 4) hasta que la Fase 1 compile sin errores, pase todas las pruebas unitarias y demuestre lecturas libres de pérdidas de memoria.
```

