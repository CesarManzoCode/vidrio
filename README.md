# vidrio

vidrio es un motor de navegador escrito desde cero para Arch Linux: parser HTML, DOM, CSS con selectores, cascada y herencia, layout block, inline, flex, grid y tablas, texto, pintado con rasterizado propio, HTTP y TLS propios y un motor de JavaScript propio (`vjs`) con bucle de eventos. No usa V8, QuickJS, SpiderMonkey, JavaScriptCore, Servo, WebKit, Blink ni Gecko. Sus únicas dependencias externas son el kernel, glibc, libxcb y la extensión MIT-SHM de X.

Su calidad se mide solo con suites oficiales, en la misma PC, contra navegadores y motores reales:

- web-platform-tests con su arnés oficial (`./wpt run`) contra Firefox, Chromium y Servo;
- test262 contra Boa, con el mismo corredor para todos.

El contrato técnico está en [`vault/CONTRACT.md`](vault/CONTRACT.md) y las fuentes con sus revisiones fijadas en [`vault/RESEARCH.md`](vault/RESEARCH.md). Lo que el proyecto no demuestra está en [`LIMITATIONS.md`](LIMITATIONS.md).

## Estado

| Fase | Contenido | Estado |
| --- | --- | --- |
| K0 | Fundación: contrato, investigación, plan | Cerrada |
| K1 | Arnés de medición y referencias (Firefox, Chromium, Servo, Boa) | Cerrada |
| K2 | Motor JavaScript `vjs` medido con test262 | Cerrada |
| K3 | Red, TLS, documento, DOM, bucle de eventos y WebDriver | Cerrada |
| K4 | CSS, layout, texto, pintado y ventana | Cerrada |
| K5 | Conformidad y pisos de éxito | En cierre |

## Resultados

Cifras de `bench/results/ratio.json` (salida de `bench/ratio.py`, escrita el 2026-11-28), medidas en esta PC con estas revisiones fijadas (`bench/pins.json`):

- web-platform-tests `77787fe5fe2339a45c740638c5a65345911e80bf`, con el arnés oficial `./wpt run`;
- test262 `9ae074624e2de0ac79e5e29945d2523c69f8582f`, con el mismo corredor (`bench/test262.py`) para todos los motores;
- Firefox 159.0.1 con geckodriver 0.37.1, Chromium y chromedriver 156.0.8078.79, Servo 0.8.0 y Boa 0.22.0;
- vidrio con el binario `96580b5999f3f306` (reportes `bench/results/wpt/vidrio/96580b5999f3f306-77787fe5fe23/`, de K4) y `vjs` con el binario `b57e0ba2479a5a38` (`bench/results/test262/vjs/b57e0ba2479a5a38.json`, de K3).

Los cambios de K5 posteriores a esos binarios todavía no están en estas cifras.

| Piso | Valor | Referencia | ¿Se cumple? |
| --- | ---: | ---: | --- |
| `R(total) ≥ R_servo(total)` | `R(total)` = **0.9410** contra Firefox (0.9329 contra Chromium) | `R_servo(total)` = **0.9869** | No |
| `P ≥ P_boa` | `P` = **0.9994** | `P_boa` = **0.9846** | Sí |
| Ningún `R(D) = 0` | El más bajo es 0.2241 (`css/css-flexbox`) | — | Sí |

Unidades PASS (§5.3 del contrato) y `R(D)` por directorio:

| Directorio | vidrio | Firefox | Chromium | `R(D)` vs Firefox | `R(D)` vs Chromium | `R_servo(D)` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `html/syntax/parsing` | 7 413 | 7 867 | 8 127 | 0.9423 | 0.9121 | 0.9978 |
| `html/syntax/serializing-html-fragments` | 370 | 352 | 376 | 1.0511 | 0.9840 | 1.0312 |
| `dom` | 51 504 | 65 255 | 66 186 | 0.7893 | 0.7782 | 0.9923 |
| `encoding` | 1 139 398 | 1 152 129 | 1 152 093 | 0.9890 | 0.9890 | 0.9997 |
| `url` | 7 922 | 11 021 | 11 643 | 0.7188 | 0.6804 | 1.0236 |
| `html/semantics/scripting-1` | 1 448 | 3 950 | 4 434 | 0.3666 | 0.3266 | 0.8696 |
| `html/webappapis` | 1 980 | 3 371 | 3 586 | 0.5874 | 0.5521 | 1.0237 |
| `css/css-syntax` | 284 | 347 | 440 | 0.8184 | 0.6455 | 0.9654 |
| `css/css-values` | 4 197 | 6 150 | 10 115 | 0.6824 | 0.4149 | 0.9553 |
| `css/css-variables` | 513 | 686 | 697 | 0.7478 | 0.7360 | 0.9329 |
| `css/selectors` | 2 511 | 6 188 | 5 651 | 0.4058 | 0.4443 | 0.7059 |
| `css/css-cascade` | 1 149 | 1 693 | 1 802 | 0.6787 | 0.6376 | 0.6627 |
| `css/cssom` | 2 989 | 4 377 | 4 354 | 0.6829 | 0.6865 | 0.8677 |
| `css/cssom-view` | 1 279 | 2 306 | 2 501 | 0.5546 | 0.5114 | 0.6470 |
| `css/CSS2` | 6 827 | 8 534 | 8 741 | 0.8000 | 0.7810 | 0.9578 |
| `css/css-display` | 475 | 570 | 657 | 0.8333 | 0.7230 | 0.7877 |
| `css/css-box` | 290 | 917 | 1 012 | 0.3162 | 0.2866 | 0.7383 |
| `css/css-sizing` | 1 809 | 5 636 | 6 794 | 0.3210 | 0.2663 | 0.8437 |
| `css/css-position` | 603 | 1 626 | 1 808 | 0.3708 | 0.3335 | 0.7983 |
| `css/css-flexbox` | 1 260 | 5 623 | 5 819 | 0.2241 | 0.2165 | 0.7412 |
| `css/css-grid` | 4 375 | 15 268 | 17 222 | 0.2865 | 0.2540 | 0.7323 |
| `css/css-tables` | 330 | 1 028 | 1 117 | 0.3210 | 0.2954 | 0.9426 |
| `css/css-text` | 3 270 | 5 366 | 6 615 | 0.6094 | 0.4943 | 0.8627 |
| `css/css-fonts` | 3 575 | 8 618 | 8 763 | 0.4148 | 0.4080 | 0.7175 |
| `css/css-backgrounds` | 2 597 | 6 637 | 6 711 | 0.3913 | 0.3870 | 0.7720 |
| `css/css-color` | 10 109 | 11 906 | 11 715 | 0.8491 | 0.8629 | 0.9882 |
| **Total** | **1 258 477** | **1 337 421** | **1 348 979** | **0.9410** | **0.9329** | **0.9869** |

`R(total)` es un cociente de sumas y `encoding` pesa el 90.5 % de las unidades de vidrio, así que para los otros 25 directorios cuentan sus `R(D)`. En test262, `vjs` pasa 91 956 de 92 012 escenarios y Boa 90 598, con las mismas 17 features en propuesta excluidas para los dos:

| Área | `vjs` | Boa 0.22.0 |
| --- | ---: | ---: |
| `test/language` | 43 776 / 43 802 | 43 437 / 43 802 |
| `test/built-ins` | 46 863 / 46 885 | 45 861 / 46 885 |
| `test/annexB` | 1 317 / 1 325 | 1 300 / 1 325 |
| **Total** | **91 956 / 92 012** | **90 598 / 92 012** |

Además, en la medición de K4:

- **Memoria:** cada corrida de directorio quedó bajo el límite de 10 GiB de `memory.peak`; el pico de vidrio fue 5 465 169 920 B (`encoding`) y el de las referencias 8 883 073 024 B (Chromium, `css/css-grid`).
- **Reftests:** de los 14 147 reftests de CSS, 9 305 dan `PASS`.
- **Primer cuadro:** bajo Xvfb, el primer cuadro de `tests/first-frame/page.html` en la ventana X11 de vidrio coincide al píxel con `tests/first-frame/expected.png`.
- **HTTPS:** las pruebas `https` cargan por el TLS 1.3 propio; en los directorios de documento, 13 de 25 terminan en `OK` o `PASS`.
- **Crashtests:** dan `PASS` 60 de 67 en los directorios de documento y 323 de 332 en CSS.
- **Dependencias:** los binarios `vidrio` y `vjs` solo enlazan bibliotecas permitidas.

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
