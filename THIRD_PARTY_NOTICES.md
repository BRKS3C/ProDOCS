# Avisos de terceros

Componentes de otros que van dentro del APK de ProDOCS. Antes de publicar se generará la lista
completa de crates de Rust con sus textos de licencia, y los avisos de las bibliotecas que Skia
lleva dentro (`PLANS.md`, "Antes de publicar").

## Slint 1.19.1

Copyright © SixtyFPS GmbH <info@slint.dev>

Se usa con la licencia **Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0**
(`LicenseRef-Slint-Royalty-free-2.0`):
<https://github.com/slint-ui/slint/blob/v1.19.1/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md>

La atribución que exige puede ir dentro de la app o en la página web pública de descarga. Por
decisión del usuario (2026-12-25) la app no la muestra: **antes de publicar** hay que ponerla en
la página de descarga (`PLANS.md`, "Antes de publicar").

## Skia (motor de dibujo que usa Slint en Android)

Copyright (c) 2011 Google Inc. All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Crates de Rust principales

| Crate | Licencia |
| --- | --- |
| `skia-safe`, `skia-bindings` | MIT |
| `android-activity` | MIT OR Apache-2.0 |
| `android_logger`, `log` | MIT OR Apache-2.0 |
| `jni`, `ndk` | MIT OR Apache-2.0 |

## Lectura de XLSX: zip 9.10.1, quick-xml 0.43.0 y flate2 1.1.11

Con licencia MIT (flate2 se puede usar también con Apache 2.0; se usa con la MIT).

- zip: Copyright (c) 2014 Mathijs van de Nes
- quick-xml: Copyright (c) 2016 Johann Tuffe
- flate2: Copyright (c) 2014-2026 Alex Crichton

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## zlib-rs 0.6.10 (descompresión)

(C) 2024 Trifecta Tech Foundation

```
This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.

2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.

3. This notice may not be removed or altered from any source distribution.
```
