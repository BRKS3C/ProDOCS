<p align="center"><img src="logo.svg" width="128" alt="Logo de ProDOCS"></p>

# ProDOCS

Una app para Android que abre y edita archivos en el propio móvil.

- **Privacidad**: los archivos no salen del dispositivo. Sin cuenta, sin anuncios y sin
  telemetría. Solo usa Internet para buscar versiones nuevas y descargarlas.
- **Búsqueda con enfoque**: al buscar, solo se ve la parte del documento que coincide.
- **Fidelidad al guardar**: lo que no tocas conserva sus bytes originales.
- **Nada deja de abrirse**: el texto desconocido se abre como texto y el resto, como vista
  hexadecimal.

## Qué hace hoy

| Archivo | Se puede |
| --- | --- |
| Excel (`.xlsx`) | Verlo, buscar con enfoque y editar celdas |
| Excel antiguo (`.xls`, de 1997 a 2003) | Verlo y buscar con enfoque (solo lectura) |
| CSV y TSV | Verlo como tabla, buscar con enfoque y editar celdas |
| PDF | Verlo página a página, ampliarlo y buscar con enfoque (solo lectura) |
| Word (`.docx`) | Leerlo con sus títulos, listas y tablas, y buscar con enfoque (solo lectura) |
| Markdown | Leerlo con formato, buscar por secciones y editar su texto |
| ZIP | Ver lo que lleva, buscar por nombre y abrir cada archivo (solo lectura) |
| Imágenes (PNG, JPEG, GIF, WebP y BMP) | Verlas y ampliarlas (solo lectura; de las animadas, el primer fotograma) |
| Texto | Verlo, buscar y editarlo |
| Cualquier otro | Verlo como hexadecimal |

Lo que abres queda en «Recientes», para volver a ello sin buscarlo otra vez.

**Buscar en todo el móvil**: escribe en la lupa del inicio un trozo del nombre o la extensión
(`.xlsx`) y toca el resultado. Android pide antes un permiso («Acceso a todos los archivos»); solo
se pide si tocas el botón, y sin él la app sigue como siempre.

## Instalación

Necesitas Android 8 o posterior en un móvil de 64 bits (casi todos los de los últimos años).

1. Descarga [**ProDOCS.apk**](https://github.com/BRKS3C/ProDOCS/releases/latest/download/ProDOCS.apk),
   la versión más reciente. Las anteriores y sus cambios están en la
   [página de versiones](https://github.com/BRKS3C/ProDOCS/releases).
2. Ábrelo en el móvil. La primera vez, Android te pedirá permiso para instalar apps desde el
   navegador o el gestor de archivos que uses.

Cuando hay una versión nueva, sale el botón **«Actualizar»** en el inicio: la app **nunca se
actualiza sola**, solo al tocarlo. La primera vez, Android te pide permiso para que ProDOCS
instale su versión nueva.

## Avisos de terceros

ProDOCS incluye componentes de otros autores. Sus avisos y licencias están en
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/v1.19.1/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
