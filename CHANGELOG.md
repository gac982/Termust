# Changelog

Todos los cambios notables de este proyecto se documentan en este archivo.
El formato sigue [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/)
y el versionado es [SemVer](https://semver.org/lang/es/).

## [1.7.1] - 2026-12-09

Hotfix de la revisión post-1.7.0.

### Fixed

- El foco de teclado vuelve al panel activo al cambiar de pestaña o panel,
  dividir, y al cerrar el visor o el panel Git.
- zsh conserva `ZDOTDIR` (ya no lo exporta vacío); bash y zsh emiten
  `OSC 133;C` aunque el comando se omita del historial.
- El hub PTY se recupera tras backpressure (sin `ENOENT` de epoll), conserva
  el orden FIFO y no pierde chunks al cerrar; las pestañas ocultas siguen
  drenando `Exited` y cambios de agentes.
- La caché de queries de tree-sitter distingue TypeScript de TSX.
- El pegado elimina ESC/C0/C1 y no se puede evadir con marcadores anidados.
- La importación de historial conserva la ejecución más reciente y aplica el
  tope en lote, sin reconstrucciones O(N²) en el hilo GTK.
- Seguridad de remotes: `GIT_TERMINAL_PROMPT` llega al host, FIFOs con RAII,
  credenciales zeroizadas, validación de usuario/ruta SSH y `GIT_SSH_COMMAND`
  ya no se fuerza a `ssh`.
- Release/CI: validación del tag y de la versión contra `Cargo.toml`,
  restauración de `set -e`, sin `dmesg` público y gate completo en el SDK
  GNOME 51.
- Correcciones medias: DPI en métricas Cairo, parser `.po` multilínea,
  strings de i18n, cobertura del visor en arquitectura, `NOTICE`, keymap,
  límites de sesión, cierre ordenado del `SessionSaver`, `host-pty`, contraste
  de pestañas y licencia de Zenburn.

### Changed

- `git_async` ejecuta cada tarea en un solo hilo (`spawn_bg`) y aplica el
  resultado en el hilo GTK.
- `host-pty` usa escrituras no bloqueantes con `POLLOUT`, colas acotadas y
  flush final con timeout, para que Ctrl+C siga funcionando con la salida
  backpressureada.

## [1.7.0] - 2026-12-08

Rendimiento, modularización, seguridad y correcciones de interfaz.

### Added

- Vista de pestañas y overview sin controles de ventana duplicados.
- Carga asíncrona del visor, editor externo, remotes y credenciales; el hilo
  GTK deja de bloquearse con I/O.
- CI para checks de formato/i18n/metadatos y build Flatpak.
- Chequeo de sincronía entre `flatpak/cargo-sources.json` y `Cargo.lock`.

### Changed

- El panel visible usa wakeups del PTY en vez de un timer de 16 ms; las
  pestañas ocultas no despiertan.
- El bucle global de estado pasa a 1 s y la sesión usa un flag `dirty`.
- El visor comparte `Arc<str>`/`Arc<[usize]>`; folds y outline van al hilo de
  syntax; el resaltado borra solo el rango anterior.
- `git diff` corta por bytes/líneas; el historial deduplica en O(1); el panel
  de archivos ordena con claves cacheadas.
- i18n: validador con placeholders/fuzzy/escapes y soporte de tablas
  dinámicas; catálogo sin msgids huérfanos.
- CSS migrado a variables de libadwaita y `color-mix()`.
- `main.rs` reducido de ~4.000 a ~1.470 líneas; hooks de test en
  `app/src/test_hooks/*.inc.rs`.

### Fixed

- Cerrar una división con `Ctrl+D` dejaba la pestaña vacía; ahora el panel
  restante sigue visible y mapeado.
- El cambio de idioma no se aplicaba al reiniciar por leer mal el grupo y las
  comillas del keyfile de GSettings.
- La vista de pestañas repetía los controles de ventana de la barra principal.
- El panel de archivos abría en el cwd de la pestaña activa y el historial
  queda asociado a sus paneles.

### Security

- OSC 7 solo acepta el hostname local, loopback o host vacío.
- Vault: archivo y WAL/SHM en `0600`; no se cambia el modo de un padre
  arbitrario.
- Backups con directorios `0700` y checkpoint WAL antes de copiar.
- Helper del PTY y shell integration en directorios `0700`.
- Push HTTPS valida credenciales/UTF-8 antes de lanzar git y limpia FIFOs en
  todos los errores.

## [1.6.1] - 2026-12-06

Correcciones de entrada, panel de archivos, historial por pestaña y pegado de
capturas.

### Fixed

- `Shift+Tab` se envía como backtab (`CSI Z`) y ya no mueve el foco a la barra
  superior; el Enter del teclado numérico funciona como Enter.
- El panel de archivos abre en el directorio de la pestaña activa aunque el
  seguimiento continuo esté apagado.
- El historial de comandos se filtra por pestaña y sobrevive a reinicios: cada
  comando queda asociado a los paneles que lo ejecutaron.
- Pegar una captura en OpenCode o Pi Agent reenvía `Ctrl+V` para que la TUI
  adjunte la imagen; el shell ya no recibe rutas de imágenes.

## [1.6.0] - 2026-11-27

Menú contextual con el mouse y Shift+Enter dentro de apps de pantalla completa.

### Added

- Click derecho en el terminal abre un menú con Copiar y Pegar. Copiar se
  habilita solo con selección y Pegar respeta bracketed paste.
- El botón derecho queda reservado para Termust aunque la TUI pida reporte de
  mouse (btop, OpenCode, vim): esas apps siguen recibiendo click izquierdo,
  arrastre y rueda.
- Click medio pega la selección primaria.

### Fixed

- `Shift+Enter` ahora también inserta un salto de línea dentro de TUIs que
  usan bracketed paste (OpenCode, Claude Code), no solo en el prompt.
- El gesto de mouse escuchaba solo el botón primario, por eso el click derecho
  y el del medio no llegaban al terminal.

## [1.5.0] - 2026-11-27

Atajos de teclado editables, salto de línea con Shift+Enter y copiar/pegar
dentro del mismo mapa de atajos.

### Added

- Panel de atajos editable (menú → Keyboard shortcuts o `Ctrl+Shift+?`): clic
  en una fila y se presiona la combinación nueva. Los conflictos se rechazan
  con un aviso que nombra la acción que ya la usa.
- Restablecer por atajo y «Reset all» a los valores de fábrica; los cambios se
  guardan en GSettings y sobreviven reinicios y actualizaciones.
- `Shift+Enter` inserta un salto de línea sin ejecutar (bracketed paste). En
  TUIs de pantalla completa sigue siendo un Enter normal.
- Copiar y pegar (`Ctrl+Shift+C`/`Ctrl+Shift+V`) pasan por el mapa editable.

### Changed

- `Ctrl+1…9` para cambiar de pestaña quedan fijos y no se editan.

## [1.4.0] - 2026-11-25

Pestañas con el directorio y el programa en ejecución, historial persistente y
gráficos de btop/htop correctamente alineados.

### Added

- La pestaña muestra el nombre del directorio en el prompt y el del programa
  mientras está en ejecución (`btop`, `vim`, `cargo`…). Un nombre manual de
  pestaña sigue teniendo prioridad y la ruta completa queda en el tooltip.
- El historial de comandos de la sesión se guarda en
  `~/.local/state/termust/history.jsonl` y sobrevive a cerrar la app o a
  reiniciar la máquina, aunque el shell no llegue a volcar su historial.

### Fixed

- Los gráficos braille de btop/htop y el dibujo de cajas ya no se desalinean:
  los glifos que faltan en la fuente usan un fallback monoespaciado y cada
  celda se pinta en su columna.

## [1.3.3] - 2026-11-24

Corrección del render del scrollback al usar la rueda.

### Fixed

- Al desplazar la rueda hacia el scrollback, las líneas se vuelven a dibujar.
  Las líneas con índice negativo se descartaban y el panel quedaba vacío.
- La rueda al prompt sigue sin enviarse a zle y no repinta si el offset no
  cambia.

## [1.3.2] - 2026-11-24

Corrección de persistencia de sesión para que las pruebas y los arranques de
depuración no pisen las pestañas reales.

### Fixed

- `--no-restore` y los hooks de test ya no guardan la sesión; no pueden
  reemplazar las pestañas, paneles y directorios del usuario.
- La sesión se sigue guardando normalmente al usar la app y al cerrar.

## [1.3.1] - 2026-11-24

Corrección del historial de comandos para bash y zsh, y backup automático de
configuración, sesión y datos de la app.

### Fixed

- El comando aparece en el historial al empezar a ejecutarse, incluso si sigue
  corriendo (por ejemplo `ping`) o se interrumpe con Ctrl+C.
- Los comandos de la sesión se muestran antes que el historial importado de la
  shell; el modal se refresca cuando llegan comandos nuevos y mantiene los más
  recientes primero.
- La integración de bash captura el comando desde `PS0`; zsh sigue usando
  `preexec`.

### Added

- Backup automático en `~/.local/share/termust/backups` de settings, sesión,
  vault y temas importados, conservando las últimas 5 copias.

## [1.3.0] - 2026-11-24

Interfaz multiidioma completa, con inglés como idioma fuente y un selector de
idioma en Preferencias.

### Added

- Inglés como idioma fuente y traducción completa al español; cualquier locale
  sin catálogo cae a inglés.
- Preferencias → General → Language con `System`, `English` y `Español`; el
  cambio se aplica al reiniciar.
- `TERMUST_LANG` para forzar el idioma en pruebas y capturas.

### Fixed

- El historial muestra primero los comandos ejecutados más recientemente;
  elegir uno viejo ya no lo mueve al principio.

## [1.2.3] - 2026-11-23

Alineación del app ID con el repositorio público de GitHub antes de la primera
publicación.

### Changed

- El app ID pasa a `io.github.gac982.Termust` para coincidir con
  `github.com/gac982/Termust`; Flathub deriva la URL del repositorio a partir
  del ID. Sin cambios funcionales.

## [1.2.2] - 2026-11-23

Corrección del identificador de la aplicación antes de la primera publicación
en GitHub y Flathub.

### Fixed

- El app ID tenía una `o` de más en el segmento final; se corrigió en el
  escritorio, metainfo, esquema de GSettings, manifiesto de Flatpak, iconos y
  script de release.

## [1.2.1] - 2026-11-23

Corrección del parpadeo del prompt al usar la rueda y del envío de la rueda a
zle en el prompt. El historial muestra título y botón de cerrar.

### Fixed

- La rueda sobre el prompt recorre el scrollback aunque el shell tenga reporte
  de ratón activo; ya no se le envía a zle, que redibujaba el prompt y lo hacía
  parpadear.
- La rueda ya no repinta la terminal cuando no hay scrollback ni el
  desplazamiento cambia; se elimina el parpadeo del prompt en ese caso.

### Changed

- El modal del historial muestra título y botón de cerrar.

## [1.2.0] - 2026-11-23

Release de tipografía y tamaño del terminal, transparencia acotada al fondo de
la consola e historial de comandos como modal interno.

### Added

- Preferencias → Texto: tipografía (familias monoespaciadas instaladas) y
  tamaño (6–32 puntos) del terminal, con vista previa. El zoom sigue
  multiplicando el tamaño elegido.

### Fixed

- La transparencia afecta solo al fondo del terminal: la barra superior y los
  paneles quedan opacos, y el fondo tiene un tope del 80 % para que el texto
  siga siendo legible.
- El historial de comandos se muestra como modal interno centrado sobre la
  ventana (búsqueda, flechas, Enter y Esc) en vez de una ventana flotante; se
  elimina el warning de GDK del popup anterior.

## [1.1.0] - 2026-11-23

Segunda versión estable: columna de archivos con diff de git por archivo, vista
renderizada de Markdown y corrección del prompt duplicado al abrir paneles.

### Added

- Tercera columna de archivos a la derecha del terminal: al abrir un `.md` o un
  archivo de código desde el árbol, el visor se muestra como columna con
  pestañas `Archivo | Diff`. El diff del archivo abierto usa el motor de git
  local (working tree o index) y se recarga al entrar a la pestaña.
- En ventanas angostas (<720 px), abrir un archivo oculta el árbol y abrir el
  árbol cierra la columna, sin cambiar la preferencia guardada de `F9`.
- Vista renderizada de Markdown en la columna de archivos: los `.md` abren como
  documento (títulos, listas, citas, código, tablas, imágenes locales y links
  clickeables), con toggle `Vista | Fuente`; el editor externo sigue disponible.

### Fixed

- El prompt del terminal ya no se duplica al abrir la columna de archivos: los
  cambios de tamaño durante la animación se agrupan en un único resize y el
  shell recibe un solo `SIGWINCH`.

## [1.0.0] - 2026-11-22

Primera versión estable de Termust: terminal para GNOME con pestañas, paneles,
archivos, visor, git, agentes, temas, historial y una base de accesibilidad.

### Added

- Motor VT sobre `alacritty_terminal` con OSC 7/133/633, scrollback y conformidad
  básica; integración bash/zsh sin tocar dotfiles.
- Pestañas horizontales y verticales, restauración de sesión atómica, splits
  hasta 4 paneles, ratios y foco persistidos, confirmación de cierre.
- Panel de archivos lazy con watch, type-ahead, colores/iconos y acciones de
  solo lectura; panel de git local (status, stage/unstage, diff, commit) y
  remotos con push SSH/HTTPS, vault cifrado y keyring del host.
- Visor de solo lectura con tree-sitter para 14 lenguajes, folds, outline,
  búsqueda, límites de tamaño y garantía de no escritura.
- Historial de comandos de 10k/2 MB, importación lazy y popup con búsqueda;
  temas (37 paletas), transparencia, zoom y preferencias Adwaita.
- Detección de agentes `opencode`, `pi` y `agy` con reglas TOML, estados y barra
  de agente; HIG (About/Shortcuts/Overview), accesibilidad básica e i18n es/en.
- Presupuesto de performance medido: hard limits verdes local y Flatpak, GL
  descartado por PSS y cap global de scrollback de 64 MB.

### Security

- Vault SQLite con XChaCha20-Poly1305, AAD por origen, zeroize y clave maestra
  en Secret Service; remotes validados y push sin secretos en argv/env/URL/disco.
- Sin telemetría, sin lectura de `~/.ssh` ni claves; Flatpak con `--filesystem=host`
  documentado y `flatpak-spawn` encapsulado.

### Known limitations

- Cobertura i18n parcial (superficie principal; quedan strings en módulos).
- Orca no verificado end-to-end; screenshots de AppStream pendientes.
- Caché de render/GL no adoptada; Flatpak está por encima de los objetivos de
  PSS/arranque aunque dentro de los hard limits.
- Sin staging por hunk, sin force push, sin edición de archivos.

## [0.1.0] - 2026-11-17

### Added

- Repositorio inicial: licencia GPL-3.0-or-later, README y este changelog.
- Workspace con 15 crates, `app` y harness de conformidad.
- Tests de arquitectura (8 reglas), higiene del repo y consistencia del App ID.
- Ventana vacía con `AdwApplicationWindow`; Cairo por defecto y GL opt-in.
- Flatpak mínimo para GNOME 51 con build offline, `.desktop`, metainfo, gschema e iconos.
