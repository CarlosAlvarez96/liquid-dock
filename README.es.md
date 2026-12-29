<div align="center">

# Liquid Dock

**Un dock de cristal para Windows 11, con tus apps, tu música, tus mensajes y tu Claude Code.**

[English](README.md) · **Español**

![Beta](https://img.shields.io/badge/estado-beta-F5A623)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
![Rust](https://img.shields.io/badge/Rust-nativo-B7410E)
![Licencia MIT](https://img.shields.io/badge/licencia-MIT-3DA639)
![1.7 MB](https://img.shields.io/badge/tamaño-1.7_MB-8A2BE2)

![Los iconos crecen al pasar el ratón y YouTube cambia de sitio al arrastrarlo](docs/es/demo.gif)

**[⬇ Descargar para Windows 11](https://github.com/CarlosAlvarez96/liquid-dock/releases/latest/download/Instalar-Liquid-Dock.exe)**

</div>

Liquid Dock sustituye la barra de tareas por un dock translúcido que ocupa solo lo que ocupa su contenido.
Está escrito en Rust sobre las API gráficas de Windows: sin Electron, sin WebView y sin telemetría.
En el equipo donde se desarrolla usa unos 100 MB de RAM y alrededor del 1 % de un núcleo.

## Lo mejor, en movimiento

<table>
<tr>
<td width="50%"><img src="docs/es/themes.gif" alt="Cambio entre los seis temas de cristal desde las preferencias"></td>
<td width="50%"><img src="docs/es/controls.gif" alt="Se cambia el volumen, se abre el mezclador por app y se conecta un altavoz Bluetooth"></td>
</tr>
<tr>
<td valign="top"><b>A tu gusto.</b> Seis temas y tres niveles de opacidad, que se aplican al momento en el dock y en todos los paneles.</td>
<td valign="top"><b>Todo a mano.</b> Volumen, salida de sonido, un mezclador para cada app y tus auriculares a un clic.</td>
</tr>
</table>

### Cristal de verdad, en seis colores

Lo que hay detrás del dock se ve a través, desenfocado en directo. De arriba abajo: Original, Claro, Océano, Aurora, Atardecer y Bosque.

![Los seis temas sobre un fondo de colores](docs/es/themes.png)

### Paneles a juego

El consumo de Claude Code, las redes wifi cercanas y las preferencias, con el mismo cristal.

![Paneles de consumo de Claude Code, wifi y preferencias](docs/es/panels.png)

### Tus sesiones de Claude, a un clic

Sin ninguna abierta queda solo la mascota. Púlsala para reanudar una guardada en una pestaña nueva de la terminal, o fija las que te importen.

<img src="docs/es/sessions.png" width="640" alt="Panel con las sesiones guardadas de Claude Code, una de ellas fijada">

<sub>Grabado en modo demostración: la sesión, la canción, los mensajes, las redes y los dispositivos son inventados.</sub>

## Qué hace

**Aspecto**

| | |
|---|---|
| 🪟 **Cristal de verdad** | Desenfoca en directo lo que tiene detrás, con brillo y borde. |
| 🎨 **Temas** | Seis colores de cristal, uno de ellos claro, y tres niveles de opacidad. |
| 🌍 **Seis idiomas** | Español, inglés, portugués de Brasil, francés, alemán e italiano. Lo cambias cuando quieras en el engranaje. |
| 🔍 **Zoom al pasar** | Los iconos crecen bajo el cursor sin que se mueva lo que estás señalando. |
| ⚖️ **Iconos parejos** | Cada icono se ajusta para que todos tengan el mismo peso visual. |

**Widgets**

| | |
|---|---|
| 👾 **Claude Code** | Tu sesión abierta y su estado, un panel con las guardadas, tokens de hoy y de 7 días, y los límites del plan. |
| 🎵 **Spotify** | Un icono que se despliega con portada, progreso y controles cuando hay música. |
| 💬 **WhatsApp** | Carrusel de mensajes pendientes. El texto solo aparece al pasar el ratón. |
| 🎮 **Steam** | Tus tres últimos juegos, a un clic. |
| 🗑️ **Papelera** | Opcional: ve de un vistazo si está vacía, ábrela, vacíala o suelta archivos encima. Se activa en el engranaje. |

**Centro de control**

| | |
|---|---|
| 🔊 **Sonido** | Volumen general, salida de sonido y un mezclador para cada app. |
| 🎧 **Bluetooth** | Conecta o desconecta auriculares y altavoces con un clic. |
| 📶 **Wifi** | Las redes cercanas, y las que tengas guardadas a un clic. |
| 🔋 **Y lo demás** | Iconos de la bandeja, batería, calendario y notificaciones. |

**Comportamiento**

| | |
|---|---|
| 📐 **Siempre cabe** | Si falta sitio recoge los widgets, después encoge un poco y, por último, pasa las apps menos usadas a un menú **+N**. |
| 🕹️ **No molesta al jugar** | Desaparece con cualquier aplicación a pantalla completa. |
| 🪶 **Ligero** | Un solo programa de 1,7 MB. Sin Electron, sin WebView y sin telemetría. |

## Instalación

### [⬇ Descargar Liquid Dock](https://github.com/CarlosAlvarez96/liquid-dock/releases/latest/download/Instalar-Liquid-Dock.exe)

1. Abre el archivo descargado, `Instalar-Liquid-Dock.exe`.
2. Si Windows dice que **protegió tu PC**, pulsa **Más información** y luego **Ejecutar de todas formas**.
   Sale porque el programa no está firmado, algo que cuesta dinero.
3. Pulsa **Siguiente** hasta terminar. No pide contraseña de administrador.

> **Liquid Dock está en beta.** Se ha probado en muy pocos equipos y puede tener fallos. Si encuentras uno,
> [cuéntalo aquí](https://github.com/CarlosAlvarez96/liquid-dock/issues).

Necesitas Windows 11. El instalador te pregunta el idioma: español, inglés, portugués de Brasil, francés, alemán o italiano.
Liquid Dock copia las apps que tengas ancladas en la barra de tareas y activa solo los widgets
de las apps que tengas instaladas.

**¿Sale de verdad de este código?** Desde la versión 0.13.1, el instalador lo crea GitHub a partir de este repositorio, a la vista
de todos, y certifica su origen. Para comprobar tu descarga con [GitHub CLI](https://cli.github.com):
`gh attestation verify Instalar-Liquid-Dock.exe --repo CarlosAlvarez96/liquid-dock`

**¿Quieres volver a la barra de siempre?** Pulsa el engranaje, junto al reloj, y **Salir de Liquid Dock**.
Para quitarlo del todo, vuelve a abrir el instalador y elige **Desinstalar Liquid Dock**, o ve a Configuración → Aplicaciones → Aplicaciones instaladas → Liquid Dock → Desinstalar.

**¿Ya lo tienes y hay versión nueva?** Desde la 0.14.0, pulsa el engranaje y **Buscar actualizaciones**. Si la hay, pulsa
**Actualizar**: la descarga de GitHub, comprueba que su huella es la publicada, la instala y vuelve a abrir el dock. También puedes abrir tú el instalador nuevo: detecta la anterior, la quita y conserva tus ajustes.

**¿No aparece la barra de Windows?** Un proceso vigilante la devuelve si Liquid Dock se cierra de golpe. Si aun así
falta, abre Liquid Dock desde el menú Inicio (tecla Windows) y sal desde el engranaje.

**¿Windows lo bloquea sin dejarte continuar?** Es el Control inteligente de aplicaciones, que no admite programas
sin firmar. En ese equipo no podrás usar Liquid Dock; no recomendamos desactivarlo solo por esto.

## Uso

| Dónde | Clic | Clic derecho | Otros |
|---|---|---|---|
| App | Abrir, enfocar o minimizar. Con varias ventanas, sus miniaturas en vivo | Ventanas, anclar, cerrar | Dejar el ratón encima: miniaturas de sus ventanas, si tiene varias. Clic central: nueva ventana |
| Sesión de Claude | Ir a su pestaña de la terminal. Sin ninguna abierta queda solo la mascota: púlsala para ver las guardadas | Sesiones guardadas | En el panel: pulsa una para reanudarla en una pestaña nueva, fija las que quieras o empieza otra |
| Consumo de Claude | Desglose | | |
| Spotify | Abrir; pausa y siguiente | Controles, quitar | |
| YouTube | Abrir | Suscripciones, ver más tarde, quitar | |
| WhatsApp | Abrir | Quitar | Rueda: cambiar de mensaje |
| Juego | Jugar | Biblioteca, abrir Steam, quitar | |
| Papelera | Abrir | Abrir, vaciar, quitar | Suelta archivos encima para eliminarlos |
| Volumen | Panel: volumen general, salida de sonido, mezclador por app | Silenciar, ajustes | Rueda: subir o bajar. Clic central: silenciar |
| Red | Panel del wifi: interruptor, redes cercanas, conectar a las guardadas | Configuración de red | |
| Bluetooth | Panel: interruptor, conectar o desconectar auriculares y altavoces | Ajustes, quitar | Clic central: conectar o desconectar, si solo tienes uno |
| Batería | Ajustes de energía | Ajustes de energía | |
| Engranaje | Preferencias: tamaño, tema, opacidad del cristal, icono de Inicio, widgets, idioma, actualizaciones, salir | Lo mismo | |
| +N | Las apps que no caben | Lo mismo | |
| Reloj | Calendario | Ajustar fecha y hora | |

Arrastra apps y widgets para ordenarlos como quieras.

En el engranaje → Widgets eliges cuáles se ven. Los de apps que no tienes salen en gris.

### Límites del plan de Claude

Claude Code los entrega a su línea de estado. Para que Liquid Dock los vea, añade esto a `~/.claude/settings.json`
(con barras `/`):

```json
"statusLine": { "type": "command", "command": "C:/Users/TU_USUARIO/AppData/Local/Programs/LiquidDock/liquid-dock.exe --statusline" }
```

Si desinstalas Liquid Dock, quita también esa línea.

## Configuración

`%APPDATA%\LiquidDock\config.json`. Los cambios se aplican al guardar.

| Clave | Por defecto | |
|---|---|---|
| `size` | `0.9` | Tamaño general, sobre la escala de pantalla |
| `icon_size` | `39` | Tamaño de los iconos |
| `zoom` | `1.55` | Aumento al pasar el ratón (`1` lo desactiva) |
| `theme` | `"original"` | También `"claro"`, `"oceano"`, `"aurora"`, `"atardecer"` o `"bosque"` |
| `tint` | `0.22` | Opacidad del cristal, de `0` a `1` |
| `language` | `"auto"` | El idioma de Windows, o `"es"`, `"en"`, `"pt"`, `"fr"`, `"de"`, `"it"` |
| `start_icon` | `"azul"` | También `"loseta"` o `"puntos"` |
| `hidden` | `[]` | Widgets que has quitado: `claude`, `spotify`, `youtube`, `whatsapp`, `steam` |
| `extras` | `[]` | Widgets opcionales que has activado: `papelera` |
| `pinned_sessions` | `[]` | Sesiones de Claude fijadas arriba en el panel |
| `order` | | Orden de apps y widgets; se guarda al arrastrarlos |
| `pins` | | Rutas de `.exe` o identificadores de app |
| `hide_taskbar` | `true` | Ocultar la barra de Windows (requiere reiniciar el dock) |

## Privacidad

- No pide cuentas ni contraseñas. Solo se conecta a internet cuando pulsas **Buscar actualizaciones** o **Actualizar**: pregunta a GitHub por la última versión y la descarga. No añade a la petición ningún dato tuyo ni de tu PC.
- **Claude Code:** lee las transcripciones y el estado de las sesiones en `~/.claude`. No abre las credenciales.
- **Wifi:** solo busca redes con el panel abierto. Nunca ve ni guarda contraseñas; las nuevas se escriben en Windows.
- **WhatsApp:** lee las notificaciones de Windows, solo en memoria. Nunca las guarda.
- **Steam:** lee sus archivos locales (juegos instalados, últimas partidas y carátulas).
- No inyecta código en otros programas.

## Limitaciones

- El dock aparece solo en el monitor principal; la barra de Windows se oculta en todos.
- Los chats de WhatsApp silenciados no generan notificación, así que no salen.
- No está probado con sistemas anti-cheat.
- El icono de Bluetooth solo muestra dispositivos de sonido ya emparejados. Ratones, teclados y mandos se conectan solos.
- El indicador de batería solo sale en equipos con batería.
- Usa algunos comportamientos de Windows sin documentar (la bandeja, elegir la salida de sonido) que una actualización
  podría cambiar.

## Compilar

Necesitas [Rust](https://rustup.rs) y las Build Tools de Visual Studio (C++ y SDK de Windows 11).

```
cargo build --release
target\release\liquid-dock.exe
```

El instalador necesita además [Inno Setup 6](https://jrsoftware.org/isinfo.php). Esto es lo que ejecuta GitHub en cada versión:
`powershell -ExecutionPolicy Bypass -File instalador\crear.ps1`

Para probar sin ocultar la barra: `liquid-dock.exe --keep-taskbar`. Para hacer capturas con datos inventados:
`liquid-dock.exe --demo` (con `--ancho 1280 --apps 20` simula una pantalla estrecha y muchas apps).

<details>
<summary>Cómo está organizado</summary>

| Archivo | |
|---|---|
| `main.rs` | Arranque, ventanas, hilos y vigilante |
| `app.rs`, `app/*.rs` | Contenido, disposición, animación e interacción; dibujo, paneles y menús |
| `bluetooth.rs` | Dispositivos de sonido Bluetooth: estado, conectar, desconectar |
| `wifi.rs` | Redes cercanas, conectar a las guardadas |
| `update.rs` | Buscar e instalar versiones nuevas |
| `panel.rs` | Las filas que comparten los paneles de volumen, Bluetooth y wifi |
| `fit.rs` | Qué recoger, encoger o esconder cuando no cabe todo |
| `gfx.rs`, `glass.rs` | Composición, cristal y dibujo |
| `feeds.rs` | Spotify, WhatsApp y Steam |
| `idiomas.rs`, `idiomas/*.json` | Idiomas y traducciones |
| `drop.rs` | Soltar archivos en la papelera |
| `claude.rs` | Sesiones, tokens y límites |
| `taskbar.rs`, `tray.rs` | Barra de Windows, espacio reservado y bandeja |
| `windows_list.rs`, `system.rs` | Ventanas, iconos, red y volumen |

</details>

## Licencia

[MIT](LICENSE). Proyecto independiente, sin relación con Anthropic, Microsoft, Spotify, WhatsApp, YouTube ni Valve.
Sus nombres e iconos pertenecen a sus dueños.
