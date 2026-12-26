# Avisos de terceros

Componentes de otros autores que van dentro del APK de ProDOCS, con sus avisos y licencias.

<!-- Este archivo lo escribe tools/third-party-notices.ps1: no editarlo a mano. -->

- [Slint](#slint)
- [Bibliotecas de Rust (crates)](#bibliotecas-de-rust-crates)
- [Biblioteca estándar de Rust](#biblioteca-estándar-de-rust)
- [Lo que dibuja los PDF](#letras-de-los-pdf)
- [Skia y lo que lleva dentro](#skia)
- [Android NDK: libc++ y cpu-features](#libc-del-android-ndk)

## Slint

La interfaz usa **Slint**, Copyright © SixtyFPS GmbH <info@slint.dev>, con la licencia
`LicenseRef-Slint-Royalty-free-2.0`. La atribución que pide está en la
[página de descarga](README.md).

````
{{slint-license}}
````

{{crates}}

## Biblioteca estándar de Rust

{{rust-std}}

## Letras de los PDF

Las que se usan cuando un PDF no trae las suyas (dentro de `hayro-font`), procedentes de PDFium:

````
{{foxit-license}}
````

## Tablas de caracteres de los PDF

Las tablas CMap de Adobe (dentro de `hayro-cmap`):

````
{{cmap-license}}
````

## Perfiles de color de los PDF

Dentro de `hayro-interpret`: un perfil CMYK de
[Compact-ICC-Profiles](https://github.com/saucecontrol/Compact-ICC-Profiles) y un perfil LAB
generado con LCMS2, los dos de dominio público (CC0 1.0).

## Skia

Motor de dibujo que usa Slint en Android (el de `skia-bindings` {{skia-version}}).

````
{{file:native/skia.txt}}
````

## skcms (dentro de Skia)

````
{{file:native/skcms.txt}}
````

## FreeType (dentro de Skia)

Portions of this software are copyright © The FreeType Project (www.freetype.org). All rights
reserved. Se usa con la FreeType License (FTL).

````
{{file:native/freetype-LICENSE.txt}}
````

````
{{file:native/freetype-FTL.txt}}
````

## libjpeg-turbo (dentro de Skia)

This software is based in part on the work of the Independent JPEG Group.

````
{{file:native/libjpeg-turbo-LICENSE.txt}}
````

````
{{file:native/libjpeg-turbo-README.ijg.txt}}
````

## libpng (dentro de Skia)

````
{{file:native/libpng.txt}}
````

## zlib (dentro de Skia)

La versión de Chromium, con sus partes aceleradas.

````
{{file:native/zlib.txt}}
````

## Expat (dentro de Skia)

````
{{file:native/expat.txt}}
````

## Wuffs (dentro de Skia)

````
{{file:native/wuffs.txt}}
````

## Vulkan Memory Allocator (dentro de Skia)

````
{{file:native/vulkanmemoryallocator.txt}}
````

## cpu-features (Android NDK, lo usa Skia)

````
{{file:native/cpu-features.txt}}
````

## libc++ (del Android NDK)

La biblioteca estándar de C++ de LLVM (y `compiler-rt`), enlazada dentro de la app.

````
{{file:native/libcxx.txt}}
````
