# Qué mejora SIMD, y qué no

| [English](../simd.md) | [Español](simd.md) | [Português (Brasil)](../pt-BR/simd.md) | [Français](../fr/simd.md) | [Italiano](../it/simd.md) | [Polski](../pl/simd.md) | [Türkçe](../tr/simd.md) | [Deutsch](../de/simd.md) | [Русский](../ru/simd.md) | [日本語](../ja/simd.md) | [中文（简体）](../zh/simd.md) | [繁體中文](../zh-Hant/simd.md) | [한국어](../ko/simd.md) |

Language: Español


El árbol **no tiene intrínsecos SIMD escritos a mano**. Cada ganancia de una
compilación SIMD viene de dos lugares: el autovectorizador de LLVM convirtiendo
un bucle apretado en instrucciones vectoriales, y las primitivas vectorizadas de
la propia biblioteca estándar (la búsqueda de bytes tras `str::find`,
`memcpy`/`memmove`, las conversiones UTF). Una compilación SIMD las activa
subiendo la línea base de CPU; no añade un camino de código nuevo.

Eso es lo que hacen las compilaciones:

| Compilación | Los flags | Dónde |
|---|---|---|
| Trabajo `simd` de CI | `x86-64-v2` / `v3` / `v4`, `neoverse-n1`, `apple-m1` | `.github/workflows/ci.yml` |
| `ahk-git` del AUR | `-C target-cpu=native` (compilado en la máquina del usuario) | `packaging/aur-git/PKGBUILD` |
| `ahk-simd` de Nix | `x86-64-v3` / `neoverse-n1` / `apple-m1` (reproducible) | `flake.nix` |

El paquete `ahk` normal sigue siendo la línea base portable (`x86-64`, solo
SSE2); las compilaciones SIMD son opcionales y cambian portabilidad por
velocidad. `v2` añade SSE4.2/popcnt, `v3` añade AVX2/FMA/BMI2, `v4` añade
AVX-512; en ARM la línea base NEON ya está activada y las CPU nombradas añaden
las extensiones más anchas.

Las secciones de abajo nombran las funciones cuyo camino caliente es un bucle que
el vectorizador puede ensanchar, con el archivo que lo contiene. La ganancia es
una forma, no un benchmark: depende de los datos (el texto ASCII se vectoriza;
una cadena de caracteres astrales no, porque un `char` son cuatro bytes y el
bucle es sobre puntos de código, no sobre bytes).

- [Búsqueda y reemplazo de texto](#búsqueda-y-reemplazo-de-texto)
- [Recorrido de texto y mayúsculas](#recorrido-de-texto-y-mayúsculas)
- [Las codificaciones](#las-codificaciones)
- [Colecciones y movimientos de memoria](#colecciones-y-movimientos-de-memoria)
- [La pantalla](#la-pantalla)
- [Qué no mejora SIMD](#qué-no-mejora-simd)

---

## Búsqueda y reemplazo de texto

`InStr`, `StrReplace`, `StrSplit` (y el `find` de las extensiones `ks`) pasan
todos por `find_in_sense` (`crates/ahk/src/builtins.rs`). En el sentido sensible
a mayúsculas es `text.find(needle)` —la búsqueda de subcadena bidireccional de la
biblioteca estándar, cuya comparación interna de bytes es el recorrido estilo
`memchr` vectorizado de `core`—. Sobre una línea base SIMD ese recorrido lee 16 o
32 bytes a la vez en lugar de uno, así que un pajar largo con una aguja rara es
donde se ve la ganancia.

Los sentidos insensibles a mayúsculas pasan por `find_ignoring_case`, un bucle de
plegado y comparación sobre el texto. Es un bucle que el vectorizador puede
ensanchar para tramos ASCII, pero el plegado ramifica según la caja de cada
carácter, así que la ganancia es menor que la del camino sensible.

`StrReplace` repite la búsqueda sobre el resto del texto una vez por reemplazo,
así que hereda la ganancia de la búsqueda multiplicada por el número de aciertos.

## Recorrido de texto y mayúsculas

`StrLen`, `Trim`, `LTrim`/`RTrim`, `StrLower`/`StrUpper` y la división de
`StrSplit` son recorridos sobre los caracteres o los bytes de una cadena
(`crates/ahk/src/builtins.rs`). La prueba de espacio en blanco de `Trim` y el
plegado de mayúsculas ASCII son predicados de byte que el vectorizador ensancha;
el conteo de `StrLen` sobre una cadena UTF-8 es un bucle de decodificación que se
ensancha en tramos ASCII (un byte por carácter) y vuelve a escalar en secuencias
de varios bytes.

## Las codificaciones

Las conversiones UTF-8 ↔ UTF-16 (`crates/ahk/src/text16.rs`, y la codificación y
decodificación de la capa de archivos en `crates/ahk/src/files.rs`) son bucles
sobre unidades de código. El camino rápido ASCII —un tramo de unidades por debajo
de 0x80— es una copia con ensanchamiento o estrechamiento que el vectorizador
convierte en una instrucción de empaquetado o desempaquetado, así que leer y
escribir un archivo mayormente ASCII es donde paga una compilación SIMD. El
manejo de sustitutos de `text16.rs` (el área de uso privado que representa un
sustituto suelto) es una rama por unidad y sigue escalar.

## Colecciones y movimientos de memoria

`Array.Clone`, la rebanada de `Array`, `Join` y el crecimiento de las tablas
`Array`/`Map` mueven vectores de `Value` con `memcpy`/`memmove`, que son SIMD en
toda línea base que merezca el nombre. `Sort` (`crates/ahk/src/builtins.rs`) es
un ordenamiento por comparación: las comparaciones en sí son escalares, pero los
movimientos de los elementos y la extracción de la clave de orden (un texto o un
número por elemento) usan los movimientos vectorizados y los recorridos de texto
de arriba. El `Map` es un `BTreeMap`, así que sus búsquedas son árboles de
comparación, no un hash SIMD.

## La pantalla

`PixelSearch` y `PixelGetColor` leen el búfer de captura y comparan píxeles
(`crates/ahk/src/pictures.rs` y la pantalla del escritorio). Una búsqueda sobre
una región es una comparación píxel a píxel contra un color objetivo con una
variación: un bucle sobre el búfer que el vectorizador ensancha, así que una
región grande con una variación estrecha es el caso SIMD de la pantalla. La
captura en sí es de la máquina (`grim`, `XGetImage`, `BitBlt`), no del árbol, y
los flags no la cambian.

## Qué no mejora SIMD

Honestidad sobre el resto:

- **El intérprete.** El despacho de una sentencia, el análisis y la evaluación de
  una expresión son recorridos de árbol con ramas, no bucles paralelos de datos.
  Una compilación SIMD no hace más rápido un script de muchas sentencias
  pequeñas.
- **Las matemáticas escalares.** `Abs`, `Floor`, `Ceil`, `Round`, `Mod`, `Sqrt`,
  `Sin`, `Cos`, `Log`, `Exp` (`crates/ahk/src/math.rs`) actúan sobre un número a
  la vez; las trascendentales son llamadas a libm. No hay matemáticas de arreglos
  que vectorizar, así que la ganancia es nula a menos que un script se las dé en
  un bucle apretado que el vectorizador pueda ver.
- **Las búsquedas del `Map`.** Un `BTreeMap` es un árbol de comparación; no hay
  hash, no hay SIMD.
- **El número → texto de `Format`.** La extracción de dígitos de
  `format_integer`/`format_float` (`crates/ahk/src/builtins.rs`,
  `crates/ahk/src/float_text.rs`) es un bucle escalar corto por número; la
  anchura de un solo número es demasiado pequeña para vectorizar.
- **Todo lo cargado de astrales.** Un bucle sobre `char` es un bucle sobre puntos
  de código de cuatro bytes; los trucos de bytes del vectorizador se aplican al
  camino rápido ASCII, no a una cadena de emoji.

Así que la compilación SIMD es una ganancia para los scripts que mueven muchos
bytes —texto largo buscado o reemplazado, archivos mayormente ASCII leídos o
escritos, arreglos grandes copiados u ordenados, regiones de píxeles grandes— y
un no-op para los scripts que son sobre todo flujo de control y aritmética
escalar. El trabajo `simd` de CI compila y prueba las líneas base para que una
regresión en cualquiera de estos caminos se atrape; no afirma una aceleración que
el bucle no pueda dar.
