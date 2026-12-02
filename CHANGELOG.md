# Changelog

Cambios y decisiones de vidrio por versión, en términos del producto.

## [0.1.0] — 2026-12-02

Primera versión de vidrio: un motor de navegador completo, escrito desde cero, para Arch Linux x86_64 con X11. Solo depende del kernel, glibc, libxcb y libxcb-shm.

### Qué hace

- **Navegador `vidrio`:** `vidrio URL` abre una ventana X11 de 800×600 y pinta la página; responde a clics, teclado, rueda y cambios de tamaño. Con `--headless` no abre ventana, y con `--webdriver=PUERTO` expone un servidor WebDriver con el que corre el arnés oficial de web-platform-tests.
- **Red:** carga `http:`, `https:`, `file:`, `data:` y `blob:` con HTTP/1.1, TLS 1.3, validación X.509, gzip, deflate y Brotli propios; `fetch`, `XMLHttpRequest` y cookies.
- **Documento:** decodifica las codificaciones de WHATWG Encoding, analiza URL con IDNA, construye el DOM con el parser HTML del estándar, serializa fragmentos y corre el bucle de eventos de HTML con scripts clásicos y módulos, temporizadores, microtareas, `postMessage`, historial, iframes y workers dedicados y compartidos.
- **CSS:** sintaxis, valores y unidades, propiedades personalizadas, selectores, cascada con capas y ámbitos, CSSOM y CSSOM View, fuentes web (TrueType, CFF, WOFF y WOFF2) con la API CSS Font Loading, y animaciones y transiciones CSS.
- **Layout y pintado:** bloque e inline con flotantes, posicionado, flex, grid con subgrid y tablas; texto con shaping, kerning, cortes de línea y bidi; fondos, bordes, sombras, imágenes PNG, GIF y JPEG, rasterizado propio con antialiasing y capturas PNG.
- **Motor JavaScript `vjs`:** parser con errores tempranos, compilador a bytecode, intérprete, recolector mark-sweep compartido con el DOM, módulos, llamadas de cola en funciones estrictas, RegExp propio y los built-ins de ECMAScript, incluido Temporal con las zonas horarias de la PC. El shell `vjs` ejecuta scripts y módulos e instala `$262` para test262.

### Medido

En esta PC, con web-platform-tests `77787fe5fe23`, test262 `9ae074624e2d`, Firefox 159.0.1, Chromium 156.0.8078.79, Servo 0.8.0 y Boa 0.22.0 (`bench/results/ratio.json`; binarios de K5 para vidrio y `vjs`):

- **test262:** `vjs` pasa 91 984 de 92 012 escenarios (`P` = 0.9997), por encima de Boa (`P_boa` = 0.9846).
- **web-platform-tests:** `R(total)` = 0.9883 contra Firefox y 0.9798 contra Chromium en los 26 directorios del alcance, por encima del piso `R_servo(total)` = 0.9869. Ningún directorio queda en cero; el `R(D)` más bajo es 0.6778, en `css/cssom-view`.

## Historia de 0.1.0 por fase

### K5 — Conformidad y pisos de éxito

#### Añadido

- **Workers:** `Worker` y `SharedWorker` con scripts clásicos, `importScripts`, `self`, `location`, `navigator`, `postMessage`, `close` y `terminate`, sobre el mismo agente y bucle de eventos que la ventana.
- **Animaciones y transiciones CSS:** `@keyframes`, `animation-*` con `animation-composition` y `transition-*`, con interpolación de los valores computados.
- **CSS:** `progress()` y `clamp()` con lados `none` entre las funciones matemáticas, argumentos de las funciones de transformación y `transform` resuelto como `matrix()` o `matrix3d()`, las abreviadas `font`, `font-variant`, `font-synthesis`, `white-space`, `text-wrap`, `grid` y `grid-template` expandidas en sus longhands, los alias `-webkit-` de flexbox, `color-mix()` con varios colores, `alpha()`, y las reglas `@font-feature-values` en CSSOM.
- **DOM y HTML:** propiedades con nombre de `Window`, `title`, `lang`, `accessKey` y `dir` de `HTMLElement`, `HTMLTemplateElement.content`, `click()` con comportamientos de activación, `MouseEvent` y `WheelEvent`, los setters de `innerText` y `outerText`, `load` y `error` en `img` con `complete` y tamaños naturales, `width` y `height` de `canvas`, `SVGElement` y la importación de módulos de texto.

#### Medido

- **web-platform-tests en los 26 directorios del alcance:** `R(total)` contra Firefox = 0.9883 (1 321 759 de 1 337 421 unidades) y contra Chromium = 0.9798. El piso `R(total) ≥ R_servo(total)` (0.9869; Servo suma 1 319 965 unidades) se cumple.
- **Directorios:** ninguno queda en cero. `R(D)` contra Firefox va de 0.6778 en `css/cssom-view` a 1.0597 en `html/syntax/serializing-html-fragments`; en K4 el más bajo era 0.2241, en `css/css-flexbox`, que ahora está en 0.6968.
- **test262:** `vjs` pasa 91 984 de 92 012 escenarios (`P` = 0.9997; 91 956 en K4), y ningún escenario que pasaba deja de pasar.
- **Estabilidad:** dos corridas de `dom` con el mismo binario solo difieren en las pruebas de `bench/flaky.json` (3, con un tope de 4.275).
- **Memoria:** cada corrida de vidrio quedó bajo el límite de 10 GiB; el pico más alto fue 9 503 895 552 B, en `encoding`.
- **Sin red externa:** la corrida completa de los 26 directorios terminó dentro del aislamiento de red.

#### Corregido

- **vjs:** `Temporal.PlainYearMonth.prototype.add` y `subtract` parten del primer día del mes y rechazan con `RangeError` las semanas, los días y las unidades de tiempo; el texto de `eval` conserva los sustitutos UTF-16 sueltos en cadenas, plantillas y expresiones regulares.
- **Bidi:** los bordes de una caja inline ya no parten los tramos de nivel más alto al reordenar: en un párrafo de derecha a izquierda, un texto de izquierda a derecha con una caja inline dentro conserva su orden lógico.
- **XHTML:** los `script` de un documento XML corren en orden de árbol y un script externo bloquea a los siguientes, como en el parser; antes los scripts en línea corrían antes que `testharness.js` y las pruebas `.xhtml`, `.xht` y `.svg` terminaban en `TIMEOUT`.
- **Selection API:** `getSelection()` de `Window` y `Document` y la interfaz `Selection`, con un solo rango vivo que siguen las mutaciones del documento.
- **Layout:** márgenes del `body`, bordes colapsados de tablas, tablas inline anónimas, `min-size: auto` y porcentajes relativos en flex, filas en porcentaje contra la altura intrínseca del grid, el área de grid de los descendientes absolutos de un ítem, `stretch` en tamaños mínimos y máximos, `aspect-ratio` declarado según `box-sizing`, cajas reemplazadas con límites por contenido, bloques dentro de una inline con posición relativa, y los bordes de una inline partida por un bloque.
- **Estilo y unidades:** las unidades de viewport usan el viewport del propio documento; `ch` y `ex` se miden en la primera fuente disponible, incluidas las fuentes web; el orden de las caras oblicuas sigue el emparejamiento revisado; `line-break: loose`.
- **Documento:** un script en línea del parser espera a las hojas de estilo que bloquean scripts; los rangos vivos pasan a otro documento al cambiar sus límites; un documento termina de cargar si se quitan sus iframes en carga; el parser XML define las entidades HTML de los doctypes XHTML; el clonado estructurado copia `cause` de los errores, `Blob`, `File` y buffers redimensionables.

### K4 — CSS, layout, texto, pintado y ventana

#### Añadido

- **CSS:** tokenizador y parser de CSS Syntax 3 con reglas anidadas, media queries, `@import`, `@media`, `@supports`, `@layer`, `@namespace`, `@font-face`, `@property` y `@scope`, hojas de `<style>` y `<link rel=stylesheet>`, y CSSOM: hojas construibles, `adoptedStyleSheets`, reglas, `element.style`, `MediaList`, el namespace `CSS` y `matchMedia`.
- **Valores y cascada:** base de datos de propiedades con sus gramáticas, colores de CSS Color 4 y 5, `color-mix()`, gradientes, funciones matemáticas, `var()` y `attr()` con propiedades personalizadas registradas, hoja de agente de usuario e indicaciones de presentación de HTML, y una cascada con orígenes, capas, ámbitos e `!important`. `getComputedStyle` devuelve valores computados y, donde dependen del layout, valores resueltos.
- **Fuentes y texto:** lectura de OpenType (TrueType y CFF), WOFF y WOFF2 con un decodificador Brotli propio, índice de las fuentes de `/usr/share/fonts` con las familias genéricas de D-15 y respaldo en Noto, shaping con ligaduras y kerning, rasterizado de glifos con antialiasing, y la API CSS Font Loading (`FontFace` y `document.fonts`).
- **Layout:** bloque e inline con flotantes, márgenes que colapsan, cortes de línea de UAX #14 y bidi de UAX #9; posicionado relativo, absoluto, fijo y `sticky`; overflow y contenedores de scroll; `display`, box y sizing con palabras clave intrínsecas y `aspect-ratio`; flex, grid con subgrid y tablas con bordes separados y colapsados.
- **Pintado:** lista de pintado en el orden del Apéndice E de CSS 2 con fondos, bordes, `border-radius`, `border-image`, sombras, contornos y opacidad; rasterizado propio con antialiasing; decodificadores PNG, GIF y JPEG, y un codificador PNG para las capturas de WebDriver.
- **Ventana y CSSOM View:** `vidrio URL` abre una ventana X11 de 800×600 en (0, 0) y entrega sus cuadros por MIT-SHM. Recibe clics, teclado, rueda y cambios de tamaño. CSSOM View aporta rectángulos de cliente, métricas de offset, client y scroll, métodos de desplazamiento, `elementFromPoint` y `caretPositionFromPoint`.
- **DOM y formularios:** `element.style`, `dataset`, envío de formularios con `form.submit()` y los miembros de URL de `a`, `area` y `base`.

#### Medido

- **web-platform-tests en los 26 directorios del alcance:** `R(total)` contra Firefox = 0.9410 y contra Chromium = 0.9329. El piso `R(total) ≥ R_servo(total)` (0.9869) todavía no se cumple.
- **Directorios de CSS:** ninguno queda en cero. `R(D)` contra Firefox va de 0.2241 en `css/css-flexbox` a 0.8491 en `css/css-color`; los 19 juntos suman 48 442 unidades contra 93 476 de Firefox.
- **Directorios de documento:** `R(D)` contra Firefox de 0.9423 en `html/syntax/parsing`, 1.0511 en `html/syntax/serializing-html-fragments`, 0.7893 en `dom`, 0.9890 en `encoding` (0.0104 en K3), 0.7188 en `url`, 0.3666 en `html/semantics/scripting-1` y 0.5874 en `html/webappapis`.
- **Reftests y primer cuadro:** de los 14 147 reftests de CSS, 9 305 dan `PASS`. El primer cuadro de la página de prueba en la ventana X11 coincide al píxel con la imagen esperada bajo Xvfb.
- **Crashtests:** dan `PASS` 60 de 67 en los directorios de documento (1 en K3) y 323 de 332 en CSS.
- **test262:** sin cambios, porque el binario `vjs` es el mismo de K3: 91 956 de 92 012 escenarios (`P` = 0.9994).
- **Memoria:** cada corrida quedó bajo el límite de 10 GiB; el pico más alto fue 5 465 169 920 B, en `encoding`.

#### Corregido

- **vidrio:**
  - Una sustitución de `var()` que crece de forma exponencial ya no agota la memoria: pasados 65 536 tokens, el valor es inválido.
  - Las listas de valores muy largas (100 000 `repeat()` en `grid-template-columns`) se emparejan en tiempo lineal.
  - Los reftests del arnés ya no terminan en `ERROR`: `outerWidth` y `outerHeight` existen, y `POST /window/rect` acepta la petición y deja la ventana fija.
  - El primer `requestAnimationFrame` corre con el reloj real.
  - `HTMLCollection` y `NamedNodeMap` son iterables.
  - Una referencia de WebDriver a un documento reemplazado responde `stale element reference`.
  - Los márgenes sobrerrestringidos usan la `direction` del bloque contenedor.
  - Los anchos iniciales de borde valen 0 cuando el borde no tiene estilo.
  - El texto en Liberation Sans recibe el kerning de GPOS.
- **vnet:** el decodificador Brotli inicializa el anillo de distancias en el orden de RFC 7932.
- **Arnés:** una corrida de WPT que muere antes de escribir su reporte se repite en la siguiente invocación, en lugar de darse por hecha con un reporte vacío.

### K3 — Red, documento, DOM, bucle de eventos y WebDriver

#### Añadido

- **Red:** cliente HTTP/1.1 con conexiones persistentes, contenido gzip y deflate, y resolución de hosts por `HOST_FILE`. Cliente TLS 1.3 con criptografía propia y validación X.509 contra el almacén del sistema o un certificado dado con `--ca-cert`.
- **Encoding, URL y MIME:** las 40 codificaciones de WHATWG Encoding, el parser de URL con IDNA y el análisis de tipos MIME.
- **HTML y DOM:** parser HTML con todos los modos de inserción y `document.write`, serialización de fragmentos, el DOM con sus algoritmos de mutación, eventos, `MutationObserver`, rangos, recorridos, shadow DOM con slots, y los selectores de nivel 4 para `matches`, `closest` y `querySelector`.
- **Bindings:** generador propio de bindings Web IDL que conecta el DOM con `vjs`, con un wrapper por nodo.
- **Bucle de eventos:** tareas, microtareas, temporizadores, `requestAnimationFrame`, navegación, `iframe`, `window.open`, scripts clásicos y módulos con import maps, `postMessage` y `MessageChannel`, y clonado estructurado.
- **APIs de datos:** `fetch` con CORS, redirecciones y cookies, `XMLHttpRequest`, `Blob`, `File`, `FileReader`, `FormData`, URLs `blob:`, `URL`, `TextEncoder`, `TextDecoder`, `DOMParser` y `XMLSerializer` con un parser XML propio.
- **WebDriver y línea de comandos:** `vidrio --webdriver=PUERTO [--headless] [--ca-cert=RUTA] [URL]` expone el subconjunto WebDriver del contrato. Sin `--webdriver`, carga la URL y sale.

#### Medido

- **test262:** `vjs` pasa 91 956 de 92 012 escenarios (`P` = 0.9994), contra 90 598 de Boa 0.22.0 (`P_boa` = 0.9846). El piso `P ≥ P_boa` se cumple, y ningún escenario que pasaba en K2 falla.
- **web-platform-tests, directorios de documento:** `R(D)` contra Firefox de 0.3015 en `html/syntax/parsing`, 1.0483 en `html/syntax/serializing-html-fragments`, 0.7040 en `dom`, 0.0104 en `encoding`, 0.5163 en `url`, 0.3562 en `html/semantics/scripting-1` y 0.5841 en `html/webappapis`. Ninguno es cero.
- **HTTPS, crashtests y test262 en el navegador:** 11 de 25 pruebas `https` terminan en `OK` por el TLS propio, un crashtest da `PASS`, y vidrio pasa 49 455 subtests de `third_party/test262` de WPT.
- **Memoria:** cada corrida quedó bajo el límite de 10 GiB; el pico más alto fue 4 999 114 752 B, en `encoding`.

#### Corregido

- **vjs:**
  - Cadenas de Temporal: se rechaza el signo menos U+2212 y se ignoran las anotaciones de calendario donde corresponde.
  - `caller` en funciones no estrictas, `byteLength` y `byteOffset` de `DataView` fuera de rango, el límite de `Iterator.prototype.take` y `drop`, y `Promise.try`.
  - Asignaciones dentro de `with` cuyo lado derecho cambia el enlace, y el orden de `super[…]`.
  - Las referencias de los Script Records ya no mantienen vivo el realm de una ventana cerrada.
- **vidrio:**
  - El decodificador conserva la codificación elegida por el BOM al terminar el flujo.
  - `<meta>` expone sus atributos reflejados.
  - Los comandos WebDriver ya no esperan al siguiente temporizador de la página.
  - El módulo de producto del arnés sirve las pruebas en `127.0.0.1`.

### K2 — Motor JavaScript `vjs` medido con test262

#### Añadido

- **Parser:** analizador léxico y sintáctico de ECMAScript con errores tempranos, scripts y módulos.
- **Motor:** heap con recolector mark-sweep, modelo de objetos, compilador a bytecode e intérprete, módulos y llamadas de cola en funciones estrictas.
- **Built-ins:** `Object`, `Function`, errores, `Symbol`, `Reflect`, `Proxy`, `Number`, `Math`, `BigInt`, `String` con tablas de Unicode 17.0.0, `RegExp` con motor propio, `Array`, ayudantes de iteradores, colecciones con clave y referencias débiles, `ArrayBuffer`, TypedArrays, `DataView`, `Atomics`, `Promise`, `JSON`, `Date`, Temporal (con lectura de TZif de la PC), `DisposableStack` y `AsyncDisposableStack`, y lo del Anexo B (funciones en bloques, `escape`, `unescape`, métodos HTML de `String` y `getYear` y `setYear` de `Date`).
- **Shell `vjs`:** ejecuta scripts y módulos (`--strict`, `--module`) y, con `--test262`, instala `$262` con agentes para el corredor de test262.

#### Medido

- **test262:** `vjs` pasa 91 753 de 92 012 escenarios (`P` = 0.9972), contra 90 598 de Boa 0.22.0 (`P_boa` = 0.9846), con el mismo corredor, la misma lista de exclusión y la misma revisión `9ae074624e2d`.
- **Por área:** `test/language` 43 738 de 43 802, `test/built-ins` 46 698 de 46 885 y `test/annexB` 1 317 de 1 325. Ninguna de las 90 áreas de segundo nivel de `test/language` y `test/built-ins` queda en cero, y ningún escenario falló por tiempo límite.
- **Dependencias:** el binario `vjs` solo enlaza bibliotecas permitidas.

#### Corregido

- `let`, `const` o `class` en el nivel superior de un `eval` ya no provocan un pánico.
- Las funciones en bloques del Anexo B.3.2 crean su enlace `var` también en el código global.
- El redondeo de Temporal con signo negativo redondea el valor con signo, no su magnitud.

### K1 — Arnés de medición y referencias

#### Añadido

- **Esqueleto:** los cuatro componentes de vidrio (motor JS, red, gráficos y navegador) y los binarios `vidrio` y `vjs`, que por ahora solo responden a `--version`. Los binarios solo enlazan bibliotecas permitidas y el proyecto no tiene ninguna dependencia prohibida.
- **Revisiones fijadas:** WPT, test262, Firefox, geckodriver, Chromium, chromedriver, Servo, Boa, Node y Xvfb, con descarga local, comprobación de versiones y comprobación de que los 26 directorios del alcance tienen pruebas.
- **Corredor de test262:** propio, igual para Node, Boa y `vjs`, y validado contra Node con doce archivos de control.
- **Corredor de web-platform-tests:** sin red externa y sin sudo, con el pico de memoria registrado por corrida y el módulo de producto `vidrio` para el arnés oficial `./wpt run`.
- **Cálculo de proporciones y estabilidad:** `R`, `R_servo`, `P` y `P_boa`, y comparación de dos corridas contra la lista de pruebas inestables.

#### Medido

- **Piso de web-platform-tests:** `R_servo(total)` = 0.9869 (Servo 0.8.0 contra Firefox 159.0.1, 26 directorios).
- **Piso de test262:** `P_boa` = 0.9846 (Boa 0.22.0: 90 598 de 92 012 escenarios).
- **Memoria:** las tres referencias corrieron los 26 directorios bajo el límite de 10 GiB por corrida; el pico más alto fue 8 883 073 024 B, en Chromium.

#### Cambiado

- **Hosts de prueba de Chromium:** como el arnés fijado exige que los hosts de prueba estén en `/etc/hosts`, Chromium corre con una copia privada de ese archivo; el archivo real no cambia.
- **Reftests de Firefox:** usan el comparador externo por capturas, porque el paquete de Arch no trae el corredor interno.

### Decidido

- Rust sin crates de terceros para el navegador y el motor JS; el runtime de GCC se enlaza estático para que el binario solo dependa de glibc y libxcb.
- Un solo proceso con DOM en arena, motor JS de bytecode con recolector mark-sweep compartido con el DOM, y lista de pintado propia rasterizada por software.
- Integración con web-platform-tests mediante un servidor WebDriver propio y los ejecutores WebDriver genéricos de wptrunner.
- Revisiones fijadas: web-platform-tests `77787fe5fe23`, test262 `9ae074624e2d`, Firefox 159.0.1, Chromium 156.0.8078.79, Servo 0.8.0, Boa 0.22.0.
- Medición sin red externa y sin sudo, con un espacio de red propio por corrida.
