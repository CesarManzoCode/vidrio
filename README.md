# vidrio

vidrio es un motor de navegador escrito desde cero para Arch Linux: parser HTML, DOM, CSS con selectores, cascada y herencia, layout block, inline, flex, grid y tablas, texto, pintado con rasterizado propio, HTTP y TLS propios y un motor de JavaScript propio (`vjs`) con bucle de eventos. No usa V8, QuickJS, SpiderMonkey, JavaScriptCore, Servo, WebKit, Blink ni Gecko. Sus únicas dependencias externas son el kernel, glibc, libxcb y la extensión MIT-SHM de X.

Su calidad se mide solo con suites oficiales, en la misma PC, contra navegadores y motores reales:

- web-platform-tests con su arnés oficial (`./wpt run`) contra Firefox, Chromium y Servo;
- test262 contra Boa, con el mismo corredor para todos.

El contrato técnico está en [`vault/CONTRACT.md`](vault/CONTRACT.md) y las fuentes con sus revisiones fijadas en [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra está en [`LIMITATIONS.md`](LIMITATIONS.md).

<table>
  <tr>
    <td width="42%"><img src=".github/media/vidrio-python.webp" alt="python.org renderizado por vidrio 0.1.0 con su propio TLS 1.3 en una ventana de 800×600, con el aviso rojo del propio sitio de que sus scripts interactivos no corrieron en vidrio." width="100%"></td>
    <td width="58%"><img src=".github/media/vidrio-wpt.webp" alt="web-platform-tests, R(D) contra Firefox por directorio: el cociente de vidrio junto al de Servo en los 26 directorios." width="100%"></td>
  </tr>
  <tr>
    <td><sub>python.org, renderizado por vidrio 0.1.0 con su propio TLS 1.3, 2026-12-03. El aviso rojo es el respaldo del propio sitio: sus scripts no corrieron en vidrio. Una captura, no una medición.</sub></td>
    <td><sub>R(D) por directorio contra Firefox, vidrio y Servo, dibujado con <code>bench/results/ratio.json</code>. Imagen del <a href="https://cesarmanzo-portafolio.vercel.app/projects/vidrio">portafolio</a>.</sub></td>
  </tr>
</table>

## Estado

| Fase | Contenido | Estado |
| --- | --- | --- |
| K0 | Fundación: contrato, investigación, plan | Cerrada |
| K1 | Arnés de medición y referencias (Firefox, Chromium, Servo, Boa) | Cerrada |
| K2 | Motor JavaScript `vjs` medido con test262 | Cerrada |
| K3 | Red, TLS, documento, DOM, bucle de eventos y WebDriver | Cerrada |
| K4 | CSS, layout, texto, pintado y ventana | Cerrada |
| K5 | Conformidad y pisos de éxito | Cerrada |

## Resultados

Cifras de `bench/results/ratio.json` (salida de `bench/ratio.py`, escrita el 2026-12-02 en la verificación de cierre de K5), medidas en esta PC con estas revisiones fijadas (`bench/pins.json`):

- web-platform-tests `77787fe5fe2339a45c740638c5a65345911e80bf`, con el arnés oficial `./wpt run`;
- test262 `9ae074624e2de0ac79e5e29945d2523c69f8582f`, con el mismo corredor (`bench/test262.py`) para todos los motores;
- Firefox 159.0.1 con geckodriver 0.37.1, Chromium y chromedriver 156.0.8078.79, Servo 0.8.0 y Boa 0.22.0;
- vidrio con el binario `2df55c8dc9ddbf2d` (reportes `bench/results/wpt/vidrio/2df55c8dc9ddbf2d-77787fe5fe23/`) y `vjs` con el binario `c4269d58d363ddab` (`bench/results/test262/vjs/c4269d58d363ddab.json`), los dos de K5.

| Piso | Valor | Referencia | ¿Se cumple? |
| --- | ---: | ---: | --- |
| `R(total) ≥ R_servo(total)` | `R(total)` = **0.9883** contra Firefox (0.9798 contra Chromium) | `R_servo(total)` = **0.9869** | Sí |
| `P ≥ P_boa` | `P` = **0.9997** | `P_boa` = **0.9846** | Sí |
| Ningún `R(D) = 0` | El más bajo es 0.6778 (`css/cssom-view`) | — | Sí |

Unidades PASS (§5.3 del contrato) y `R(D)` por directorio:

| Directorio | vidrio | Firefox | Chromium | `R(D)` vs Firefox | `R(D)` vs Chromium | `R_servo(D)` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `html/syntax/parsing` | 8 093 | 7 867 | 8 127 | 1.0287 | 0.9958 | 0.9978 |
| `html/syntax/serializing-html-fragments` | 373 | 352 | 376 | 1.0597 | 0.9920 | 1.0312 |
| `dom` | 64 543 | 65 255 | 66 186 | 0.9891 | 0.9752 | 0.9923 |
| `encoding` | 1 151 515 | 1 152 129 | 1 152 093 | 0.9995 | 0.9995 | 0.9997 |
| `url` | 11 445 | 11 021 | 11 643 | 1.0385 | 0.9830 | 1.0236 |
| `html/semantics/scripting-1` | 3 239 | 3 950 | 4 434 | 0.8200 | 0.7305 | 0.8696 |
| `html/webappapis` | 3 231 | 3 371 | 3 586 | 0.9585 | 0.9010 | 1.0237 |
| `css/css-syntax` | 313 | 347 | 440 | 0.9020 | 0.7114 | 0.9654 |
| `css/css-values` | 5 734 | 6 150 | 10 115 | 0.9324 | 0.5669 | 0.9553 |
| `css/css-variables` | 546 | 686 | 697 | 0.7959 | 0.7834 | 0.9329 |
| `css/selectors` | 5 670 | 6 188 | 5 651 | 0.9163 | 1.0034 | 0.7059 |
| `css/css-cascade` | 1 451 | 1 693 | 1 802 | 0.8571 | 0.8052 | 0.6627 |
| `css/cssom` | 3 984 | 4 377 | 4 354 | 0.9102 | 0.9150 | 0.8677 |
| `css/cssom-view` | 1 563 | 2 306 | 2 501 | 0.6778 | 0.6250 | 0.6470 |
| `css/CSS2` | 8 079 | 8 534 | 8 741 | 0.9467 | 0.9243 | 0.9578 |
| `css/css-display` | 504 | 570 | 657 | 0.8842 | 0.7671 | 0.7877 |
| `css/css-box` | 679 | 917 | 1 012 | 0.7405 | 0.6709 | 0.7383 |
| `css/css-sizing` | 5 151 | 5 636 | 6 794 | 0.9139 | 0.7582 | 0.8437 |
| `css/css-position` | 1 166 | 1 626 | 1 808 | 0.7171 | 0.6449 | 0.7983 |
| `css/css-flexbox` | 3 918 | 5 623 | 5 819 | 0.6968 | 0.6733 | 0.7412 |
| `css/css-grid` | 10 850 | 15 268 | 17 222 | 0.7106 | 0.6300 | 0.7323 |
| `css/css-tables` | 852 | 1 028 | 1 117 | 0.8288 | 0.7628 | 0.9426 |
| `css/css-text` | 5 007 | 5 366 | 6 615 | 0.9331 | 0.7569 | 0.8627 |
| `css/css-fonts` | 7 151 | 8 618 | 8 763 | 0.8298 | 0.8160 | 0.7175 |
| `css/css-backgrounds` | 4 886 | 6 637 | 6 711 | 0.7362 | 0.7281 | 0.7720 |
| `css/css-color` | 11 816 | 11 906 | 11 715 | 0.9924 | 1.0086 | 0.9882 |
| **Total** | **1 321 759** | **1 337 421** | **1 348 979** | **0.9883** | **0.9798** | **0.9869** |

`R(total)` es un cociente de sumas y `encoding` pesa el 87.1 % de las unidades de vidrio, así que para los otros 25 directorios cuentan sus `R(D)`. vidrio suma 1 321 759 unidades y Servo 1 319 965. En test262, `vjs` pasa 91 984 de 92 012 escenarios y Boa 90 598, con las mismas 17 features en propuesta excluidas para los dos:

| Área | `vjs` | Boa 0.22.0 |
| --- | ---: | ---: |
| `test/language` | 43 784 / 43 802 | 43 437 / 43 802 |
| `test/built-ins` | 46 879 / 46 885 | 45 861 / 46 885 |
| `test/annexB` | 1 321 / 1 325 | 1 300 / 1 325 |
| **Total** | **91 984 / 92 012** | **90 598 / 92 012** |

Además, en la medición de K5:

- **Memoria:** cada corrida de directorio de vidrio quedó bajo el límite de 10 GiB de `memory.peak`; el pico fue 9 503 895 552 B (`encoding`). El de las referencias, medido en K1, fue 8 883 073 024 B (Chromium, `css/css-grid`).
- **Estabilidad:** dos corridas de vidrio sobre `dom` con el mismo binario no difieren en ninguna prueba fuera de `bench/flaky.json`, que lista 3 pruebas (tope: 4.275 de las 855 de `dom`).
- **Sin red externa:** la corrida de los 26 directorios terminó completa dentro del aislamiento de red.
- **Tamaño del arnés:** 3 971 líneas no vacías en `bench/` y `tests/`, contra 171 119 del producto en `crates/` (sin `tests/` ni tablas generadas).
- **Dependencias:** los binarios `vidrio` y `vjs` solo enlazan bibliotecas permitidas.

En la medición de K4 (binario `96580b5999f3f306`), que K5 no repitió:

- **Reftests:** de los 14 147 reftests de CSS, 9 305 dan `PASS`.
- **Primer cuadro:** bajo Xvfb, el primer cuadro de `tests/first-frame/page.html` en la ventana X11 de vidrio coincide al píxel con `tests/first-frame/expected.png`.
- **HTTPS:** las pruebas `https` cargan por el TLS 1.3 propio; en los directorios de documento, 13 de 25 terminan en `OK` o `PASS`.
- **Crashtests:** dan `PASS` 60 de 67 en los directorios de documento y 323 de 332 en CSS.

## Uso

```sh
make check                                    # formato, tipos, tests y dependencias prohibidas
python3 bench/fetch.py                        # descarga WPT, test262, Servo, Boa y lo que ./wpt run baja al arrancar (requisitos, MojoJS, OpenH264) y aplica el parche
python3 bench/pins_check.py                   # comprueba que árboles y binarios están en sus revisiones fijadas
python3 bench/scope_check.py                  # comprueba que cada directorio del alcance tiene pruebas en el manifiesto
python3 bench/deps.py ldd BIN…                # comprueba que las bibliotecas enlazadas de BIN están permitidas
python3 bench/deps.py forbidden               # comprueba que no hay dependencias prohibidas
python3 bench/wptrun.py --product P --all     # corre WPT aislado para P (también --dir D…, --path T…, --run N, --force)
python3 bench/wptrun.py --net-probe           # comprueba que el aislamiento deja loopback y bloquea la red externa
python3 bench/test262.py --engine E           # corre test262 con E ∈ {node, boa, vjs} (--control: conjunto de control)
target/release/vjs [--strict] [--module] [--test262] ARCHIVO…  # ejecuta scripts o módulos con vjs (--test262 instala $262)
python3 bench/ratio.py                        # calcula R, R_servo, P y P_boa en bench/results/ratio.json
python3 bench/stability.py --product vidrio --dir D  # compara dos corridas de D contra bench/flaky.json
```

El navegador:

```sh
target/release/vidrio [--webdriver=PUERTO] [--headless] [--ca-cert=RUTA] [URL]  # con --webdriver expone el servidor WebDriver del arnés
target/release/vidrio --version
```

## Licencia

BSD-2-Clause. Ver [`LICENSE`](LICENSE).
