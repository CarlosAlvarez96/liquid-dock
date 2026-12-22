<div align="center">

# Vitral

**Un dock de cristal para Windows 11, con tus apps, tu música, tus mensajes y tu Claude Code.**

![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![Rust](https://img.shields.io/badge/Rust-nativo-B7410E)
![Licencia MIT](https://img.shields.io/badge/licencia-MIT-3DA639)
![1 MB](https://img.shields.io/badge/tamaño-1_MB-8A2BE2)

![Vitral en el escritorio](docs/dock.png)

</div>

Vitral sustituye la barra de tareas por un dock translúcido que ocupa solo lo que ocupa su contenido.
Está escrito en Rust sobre las API gráficas de Windows: sin Electron, sin WebView y sin telemetría.
En el equipo donde se desarrolla usa unos 70 MB de RAM y menos del 1 % de un núcleo en reposo.

## Qué hace

| | |
|---|---|
| **Cristal de verdad** | Desenfoca en directo lo que tiene detrás, con brillo y borde. |
| **Zoom al pasar** | Los iconos crecen bajo el cursor sin que se mueva lo que estás señalando. |
| **Claude Code** | Tu última sesión y su estado, tokens de hoy y de 7 días, y los límites del plan. |
| **Spotify** | Un icono que se despliega con portada, progreso y controles cuando hay música. |
| **WhatsApp** | Carrusel de mensajes pendientes. El texto solo aparece al pasar el ratón. |
| **Steam** | Tus tres últimos juegos, a un clic. |
| **Centro de control** | Iconos de la bandeja, red, volumen, calendario y notificaciones. |
| **No molesta al jugar** | Desaparece con cualquier aplicación a pantalla completa. |

![Zoom de los iconos](docs/zoom.png)

## Instalación

1. Descarga `vitral-windows-x64.zip` desde [Releases](../../releases/latest) y descomprímelo donde quieras.
2. Abre `vitral.exe`. La primera vez copia las apps que tengas ancladas en la barra de tareas.
3. Engranaje, junto al volumen → **Iniciar con Windows**, si quieres que arranque solo.

El ejecutable no está firmado, así que SmartScreen mostrará un aviso. Si prefieres no fiarte, compílalo tú:
son dos órdenes, más abajo.

> **¿Y si algo va mal?** Un proceso vigilante devuelve la barra de Windows si el dock se cierra de golpe.
> Si aun así no vuelve, ejecuta `vitral.exe --restore`.

## Uso

| Dónde | Clic | Clic derecho | Otros |
|---|---|---|---|
| App | Abrir, enfocar o minimizar | Ventanas, anclar, cerrar | Clic central: nueva ventana |
| Sesión de Claude | Ir a ella o reanudarla | Las 8 últimas | |
| Consumo de Claude | Desglose | | |
| Spotify | Abrir; pausa y siguiente | Controles, quitar | |
| YouTube | Abrir | Suscripciones, ver más tarde, quitar | |
| WhatsApp | Abrir | Quitar | Rueda: cambiar de mensaje |
| Juego | Jugar | Biblioteca, abrir Steam, quitar | |
| Volumen | Salidas de sonido | Silenciar, mezclador, ajustes | Rueda: subir o bajar. Clic central: silenciar |
| Engranaje | Preferencias: tamaño, icono de Inicio, widgets, salir | Lo mismo | |
| Reloj | Calendario | Ajustar fecha y hora | |

Arrastra apps y widgets para ordenarlos como quieras.

### Límites del plan de Claude

Claude Code los entrega a su línea de estado. Para que Vitral los vea, añade esto a `~/.claude/settings.json`
(con barras `/`):

```json
"statusLine": { "type": "command", "command": "C:/ruta/a/vitral.exe --statusline" }
```

## Configuración

`%APPDATA%\Vitral\config.json`. Los cambios se aplican al guardar.

| Clave | Por defecto | |
|---|---|---|
| `size` | `0.9` | Tamaño general, sobre la escala de pantalla |
| `icon_size` | `39` | Tamaño de los iconos |
| `zoom` | `1.55` | Aumento al pasar el ratón (`1` lo desactiva) |
| `tint` | `0.22` | Oscuridad del cristal, de `0` a `1` |
| `start_icon` | `"azul"` | También `"loseta"` o `"puntos"` |
| `widgets` | `["spotify", "youtube", "whatsapp", "steam"]` | Cuáles se muestran |
| `order` | | Orden de apps y widgets; se guarda al arrastrarlos |
| `pins` | | Rutas de `.exe` o identificadores de app |
| `hide_taskbar` | `true` | Ocultar la barra de Windows (requiere reiniciar el dock) |

## Privacidad

- No pide cuentas ni contraseñas, y no hace conexiones de red propias.
- **Claude Code:** lee las transcripciones y el estado de las sesiones en `~/.claude`. No abre las credenciales.
- **WhatsApp:** lee las notificaciones de Windows, solo en memoria. Nunca las guarda.
- **Steam:** lee sus archivos locales (juegos instalados, últimas partidas y carátulas).
- No inyecta código en otros programas.

## Limitaciones

- El dock aparece solo en el monitor principal; la barra de Windows se oculta en todos.
- Los chats de WhatsApp silenciados no generan notificación, así que no salen.
- No está probado con sistemas anti-cheat.
- Usa algunos comportamientos de Windows sin documentar (la bandeja, los menús oscuros) que una actualización
  podría cambiar.

## Compilar

Necesitas [Rust](https://rustup.rs) y las Build Tools de Visual Studio (C++ y SDK de Windows 11).

```
cargo build --release
target\release\vitral.exe
```

Para probar sin ocultar la barra: `vitral.exe --keep-taskbar`. Para hacer capturas con datos inventados:
`vitral.exe --demo`.

<details>
<summary>Cómo está organizado</summary>

| Archivo | |
|---|---|
| `main.rs` | Arranque, ventanas, hilos y vigilante |
| `app.rs` | Contenido, disposición, animación e interacción |
| `gfx.rs`, `glass.rs` | Composición, cristal y dibujo |
| `feeds.rs` | Spotify, WhatsApp y Steam |
| `claude.rs` | Sesiones, tokens y límites |
| `taskbar.rs`, `tray.rs` | Barra de Windows, espacio reservado y bandeja |
| `windows_list.rs`, `system.rs` | Ventanas, iconos, red y volumen |

</details>

## Licencia

[MIT](LICENSE). Proyecto independiente, sin relación con Anthropic, Microsoft, Spotify, WhatsApp, YouTube ni Valve.
Sus nombres e iconos pertenecen a sus dueños.
