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
| K5 | Conformidad y pisos de éxito | Pendiente |

## Resultados

Los pisos de éxito son `R(total) ≥ R_servo(total)` en web-platform-tests, ningún directorio del alcance en cero, y `P ≥ P_boa` en test262. Desde K3 se cumple el piso de test262, y desde K4 ningún directorio del alcance está en cero. El piso de web-platform-tests todavía no se cumple: `R(total)` = **0.9410**, contra `R_servo(total)` = **0.9869**.

Medición de `vjs` en esta PC, con test262 `9ae074624e2d`, el mismo corredor, las mismas 17 features excluidas y los mismos 92 012 escenarios que Boa (`bench/results/test262/vjs/b57e0ba2479a5a38.json` y `bench/results/ratio.json`). El binario de `vjs` de K4 es el mismo de K3:

| Área | `vjs` (K3 y K4) | `vjs` (K2) | Boa 0.22.0 |
| --- | ---: | ---: | ---: |
| `test/language` | 43 776 / 43 802 | 43 738 / 43 802 | 43 437 / 43 802 |
| `test/built-ins` | 46 863 / 46 885 | 46 698 / 46 885 | 45 861 / 46 885 |
| `test/annexB` | 1 317 / 1 325 | 1 317 / 1 325 | 1 300 / 1 325 |
| **Total** | **91 956 / 92 012** | **91 753 / 92 012** | **90 598 / 92 012** |
| `P` | **0.9994** | **0.9972** | **0.9846** |

Ningún escenario que pasaba en K2 falla en K3, y ninguno falla por tiempo límite. Los binarios `vidrio` y `vjs` solo enlazan bibliotecas permitidas.

Medición de `vidrio` en K4, en esta PC, con web-platform-tests `77787fe5fe23` y el arnés oficial `./wpt run`, en los 26 directorios del alcance (`bench/results/wpt/vidrio/96580b5999f3f306-77787fe5fe23/` y `bench/results/ratio.json`):

| Directorio | vidrio | Firefox | `R(D)` vs Firefox | `R(D)` vs Chromium | Pico de `memory.peak` |
| --- | ---: | ---: | ---: | ---: | ---: |
| `html/syntax/parsing` | 7 413 | 7 867 | 0.9423 | 0.9121 | 1 411 297 280 B |
| `html/syntax/serializing-html-fragments` | 370 | 352 | 1.0511 | 0.9840 | 993 091 584 B |
| `dom` | 51 504 | 65 255 | 0.7893 | 0.7782 | 2 067 709 952 B |
| `encoding` | 1 139 398 | 1 152 129 | 0.9890 | 0.9890 | 5 465 169 920 B |
| `url` | 7 922 | 11 021 | 0.7188 | 0.6804 | 1 786 118 144 B |
| `html/semantics/scripting-1` | 1 448 | 3 950 | 0.3666 | 0.3266 | 1 078 484 992 B |
| `html/webappapis` | 1 980 | 3 371 | 0.5874 | 0.5521 | 1 549 623 296 B |
| `css/css-syntax` | 284 | 347 | 0.8184 | 0.6455 | 888 569 856 B |
| `css/css-values` | 4 197 | 6 150 | 0.6824 | 0.4149 | 1 065 549 824 B |
| `css/css-variables` | 513 | 686 | 0.7478 | 0.7360 | 957 181 952 B |
| `css/selectors` | 2 511 | 6 188 | 0.4058 | 0.4443 | 930 193 408 B |
| `css/css-cascade` | 1 149 | 1 693 | 0.6787 | 0.6376 | 1 028 882 432 B |
| `css/cssom` | 2 989 | 4 377 | 0.6829 | 0.6865 | 1 962 110 976 B |
| `css/cssom-view` | 1 279 | 2 306 | 0.5546 | 0.5114 | 1 868 726 272 B |
| `css/CSS2` | 6 827 | 8 534 | 0.8000 | 0.7810 | 1 050 943 488 B |
| `css/css-display` | 475 | 570 | 0.8333 | 0.7230 | 979 447 808 B |
| `css/css-box` | 290 | 917 | 0.3162 | 0.2866 | 993 857 536 B |
| `css/css-sizing` | 1 809 | 5 636 | 0.3210 | 0.2663 | 939 671 552 B |
| `css/css-position` | 603 | 1 626 | 0.3708 | 0.3335 | 1 032 949 760 B |
| `css/css-flexbox` | 1 260 | 5 623 | 0.2241 | 0.2165 | 1 089 413 120 B |
| `css/css-grid` | 4 375 | 15 268 | 0.2865 | 0.2540 | 1 199 681 536 B |
| `css/css-tables` | 330 | 1 028 | 0.3210 | 0.2954 | 1 030 107 136 B |
| `css/css-text` | 3 270 | 5 366 | 0.6094 | 0.4943 | 1 085 452 288 B |
| `css/css-fonts` | 3 575 | 8 618 | 0.4148 | 0.4080 | 1 059 569 664 B |
| `css/css-backgrounds` | 2 597 | 6 637 | 0.3913 | 0.3870 | 1 012 629 504 B |
| `css/css-color` | 10 109 | 11 906 | 0.8491 | 0.8629 | 1 103 781 888 B |
| **Total** | **1 258 477** | **1 337 421** | **0.9410** | **0.9329** | |

Ningún directorio queda con `R(D) = 0`. Cada corrida quedó bajo el límite de 10 GiB. Además:

- **Reftests:** el ejecutor de reftests del arnés corre con vidrio. De los 14 147 reftests de CSS, 9 305 dan `PASS`. En `css/CSS2` dan `PASS` 5 180 de 6 243.
- **Primer cuadro:** bajo Xvfb, el primer cuadro de `tests/first-frame/page.html` en la ventana X11 de vidrio coincide al píxel con `tests/first-frame/expected.png`.
- **HTTPS:** las pruebas `https` cargan por el TLS 1.3 propio de vidrio. En los directorios de documento, 13 de 25 terminan en `OK` o `PASS`.
- **Crashtests:** dan `PASS` 60 de 67 en los directorios de documento y 323 de 332 en CSS.
- **`third_party/test262` de WPT:** vidrio pasa 49 714 subtests de 53 794 pruebas, con un pico de 3 201 298 432 B.

Medición de referencia de K1, en esta PC, con web-platform-tests `77787fe5fe23` y test262 `9ae074624e2d` (salida de `bench/ratio.py` en `bench/results/ratio.json`):

- **Piso de web-platform-tests:** `R_servo(total)` = **0.9869** (Servo 0.8.0 contra Firefox 159.0.1).
- **Piso de test262:** `P_boa` = **0.9846**. Boa 0.22.0 pasa 90 598 de 92 012 escenarios, excluidas las 17 features en propuesta.

Unidades PASS por directorio y `R_servo(D)`:

| Directorio | Firefox | Chromium | Servo | `R_servo(D)` |
| --- | ---: | ---: | ---: | ---: |
| `html/syntax/parsing` | 7867 | 8127 | 7850 | 0.9978 |
| `html/syntax/serializing-html-fragments` | 352 | 376 | 363 | 1.0312 |
| `dom` | 65255 | 66186 | 64752 | 0.9923 |
| `encoding` | 1152129 | 1152093 | 1151832 | 0.9997 |
| `url` | 11021 | 11643 | 11281 | 1.0236 |
| `html/semantics/scripting-1` | 3950 | 4434 | 3435 | 0.8696 |
| `html/webappapis` | 3371 | 3586 | 3451 | 1.0237 |
| `css/css-syntax` | 347 | 440 | 335 | 0.9654 |
| `css/css-values` | 6150 | 10115 | 5875 | 0.9553 |
| `css/css-variables` | 686 | 697 | 640 | 0.9329 |
| `css/selectors` | 6188 | 5651 | 4368 | 0.7059 |
| `css/css-cascade` | 1693 | 1802 | 1122 | 0.6627 |
| `css/cssom` | 4377 | 4354 | 3798 | 0.8677 |
| `css/cssom-view` | 2306 | 2501 | 1492 | 0.6470 |
| `css/CSS2` | 8534 | 8741 | 8174 | 0.9578 |
| `css/css-display` | 570 | 657 | 449 | 0.7877 |
| `css/css-box` | 917 | 1012 | 677 | 0.7383 |
| `css/css-sizing` | 5636 | 6794 | 4755 | 0.8437 |
| `css/css-position` | 1626 | 1808 | 1298 | 0.7983 |
| `css/css-flexbox` | 5623 | 5819 | 4168 | 0.7412 |
| `css/css-grid` | 15268 | 17222 | 11180 | 0.7323 |
| `css/css-tables` | 1028 | 1117 | 969 | 0.9426 |
| `css/css-text` | 5366 | 6615 | 4629 | 0.8627 |
| `css/css-fonts` | 8618 | 8763 | 6183 | 0.7175 |
| `css/css-backgrounds` | 6637 | 6711 | 5124 | 0.7720 |
| `css/css-color` | 11906 | 11715 | 11765 | 0.9882 |
| **Total** | **1337421** | **1348979** | **1319965** | **0.9869** |

Cada corrida de directorio quedó bajo el límite de memoria de 10 GiB. Los picos más altos de `memory.peak` fueron 8 883 073 024 B en Chromium (`css/css-grid`), 4 100 489 216 B en Firefox (`encoding`) y 3 447 492 608 B en Servo (`encoding`).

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
