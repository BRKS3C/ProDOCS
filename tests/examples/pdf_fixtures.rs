//! Genera los PDF sintéticos de `fixtures/documents/pdf`, con texto y dibujos inventados.
//!
//! `cargo run -p prodocs-tests --example pdf_fixtures`
//!
//! Con `-- grande <archivo>` no toca los fixtures: escribe ahí uno de 300 páginas (texto, y cada
//! cinco una imagen a toda página, como un escaneo), para medir en Android.
//!
//! Los tests describen lo que hay en estos archivos: si cambia el contenido, cambian los tests.

use std::path::Path;

/// El relleno con el que se completan las contraseñas (PDF 32000, algoritmo 2).
const PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];
const ID: [u8; 16] = *b"ProDOCS-fixtures";

/// Una página: su tamaño en puntos, cuánto va girada y lo que se dibuja en ella.
struct Page {
    width: u32,
    height: u32,
    rotate: u32,
    content: Vec<u8>,
}

/// Con qué se cifra: la contraseña para abrirlo (vacía si solo limita lo que se puede hacer) y la
/// del dueño.
struct Lock {
    user: &'static str,
    owner: &'static str,
}

/// Un texto en Helvetica, con las letras de Windows-1252.
fn text(x: u32, y: u32, size: u32, words: &str) -> Vec<u8> {
    let mut out = format!("BT /F1 {size} Tf {x} {y} Td (").into_bytes();
    out.extend(latin(words));
    out.extend_from_slice(b") Tj ET\n");
    out
}

/// Como `text`, pero a trozos: cada uno seguido de lo que se separa el siguiente, en milésimas
/// del tamaño de la letra (positivo acerca, negativo aleja).
fn pieces(x: u32, y: u32, size: u32, parts: &[(&str, i32)]) -> Vec<u8> {
    let mut out = format!("BT /F1 {size} Tf {x} {y} Td [").into_bytes();
    for (words, gap) in parts {
        out.push(b'(');
        out.extend(latin(words));
        out.extend(format!(") {gap} ").into_bytes());
    }
    out.extend_from_slice(b"] TJ ET\n");
    out
}

/// Texto escrito hacia arriba del papel: en una página girada 90 grados se lee de izquierda a
/// derecha.
fn sideways(x: u32, y: u32, size: u32, words: &str) -> Vec<u8> {
    let mut out = format!("BT /F1 {size} Tf 0 1 -1 0 {x} {y} Tm (").into_bytes();
    out.extend(latin(words));
    out.extend_from_slice(b") Tj ET\n");
    out
}

/// Texto que no se pinta, como el que deja el reconocimiento de letras sobre un escaneo.
fn hidden(x: u32, y: u32, size: u32, words: &str) -> Vec<u8> {
    let mut out = format!("BT /F1 {size} Tf 3 Tr {x} {y} Td (").into_bytes();
    out.extend(latin(words));
    out.extend_from_slice(b") Tj ET\n");
    out
}

fn latin(words: &str) -> impl Iterator<Item = u8> + '_ {
    words
        .chars()
        .map(|letter| u8::try_from(letter).expect("latino"))
}

/// Un rectángulo relleno. Las coordenadas de un PDF empiezan abajo a la izquierda.
fn fill(color: &str, x: u32, y: u32, width: u32, height: u32) -> Vec<u8> {
    format!("{color} rg {x} {y} {width} {height} re f\n").into_bytes()
}

/// Tres páginas distintas: A4 de pie, A4 tumbada y A4 girada. Cada una lleva un bloque de color
/// en un sitio conocido.
fn three_pages() -> Vec<Page> {
    let page = |width, height, rotate, parts: [Vec<u8>; 2]| Page {
        width,
        height,
        rotate,
        content: parts.concat(),
    };
    vec![
        // Rojo arriba a la izquierda.
        page(
            595,
            842,
            0,
            [
                fill("1 0 0", 0, 742, 100, 100),
                text(150, 780, 24, "Página uno: informe de ejemplo"),
            ],
        ),
        // Azul en el centro.
        page(
            842,
            595,
            0,
            [
                fill("0 0 1", 321, 197, 200, 200),
                text(60, 520, 24, "Página dos, tumbada"),
            ],
        ),
        // Verde en la esquina de abajo a la izquierda del papel: girada 90 grados, se ve arriba a
        // la izquierda.
        page(
            595,
            842,
            90,
            [
                fill("0 1 0", 0, 0, 100, 100),
                text(150, 400, 24, "Página tres, girada"),
            ],
        ),
    ]
}

fn one_page() -> Vec<Page> {
    vec![Page {
        width: 595,
        height: 842,
        rotate: 0,
        content: [
            fill("1 0 0", 0, 742, 100, 100),
            text(60, 700, 18, "Documento protegido de ejemplo"),
        ]
        .concat(),
    }]
}

/// Un A4 de pie con lo que se dibuje en él.
fn sheet(content: Vec<u8>) -> Page {
    Page {
        width: 595,
        height: 842,
        rotate: 0,
        content,
    }
}

/// La imagen a toda página de un A4.
const SCANNED: &[u8] = b"q 595 0 0 842 0 0 cm /Scan Do Q\n";

/// Las filas de la tabla del informe.
const NAMES: [&str; 12] = [
    "Ana Ruiz",
    "Carlos Vera",
    "Diana Soto",
    "Elena Prado",
    "Fermín Lara",
    "Gloria Cano",
    "Hugo Mena",
    "Irene Vidal",
    "Julián Ríos",
    "Laura Nieto",
    "Mario Pazos",
    "Nuria Salas",
];

/// Para buscar: títulos, párrafos y una tabla; palabras partidas y dos columnas; una página
/// girada y un escaneo con su texto oculto. Las alturas son las del papel (desde abajo).
fn searchable() -> Vec<Page> {
    let mut report = [
        text(60, 780, 20, "Informe de turnos del mes"),
        text(60, 730, 14, "Recepción"),
        text(
            60,
            710,
            10,
            "El turno de noche empieza a las once y termina a las",
        ),
        text(
            60,
            697,
            10,
            "siete de la mañana. Lo cubre Estefanía Muñoz de lunes",
        ),
        text(60, 684, 10, "a viernes, con un descanso de media hora."),
        text(60, 640, 14, "Cocina"),
        text(
            60,
            620,
            10,
            "El almuerzo sale a las dos. Berta Gil prepara el menú",
        ),
        text(
            60,
            607,
            10,
            "y revisa la despensa cada mañana antes de abrir.",
        ),
        text(60, 594, 10, "El café se sirve hasta las once."),
    ]
    .concat();
    let row = |y: u32, cells: [&str; 4]| {
        [60, 220, 300, 380]
            .iter()
            .zip(cells)
            .flat_map(|(&x, cell)| text(x, y, 10, cell))
            .collect::<Vec<u8>>()
    };
    report.extend(row(520, ["Nombre", "Entrada", "Salida", "Horas"]));
    for (i, name) in (0..).zip(NAMES) {
        report.extend(row(506 - 14 * i, [name, "07:00", "15:00", "8"]));
    }
    let columns = [
        pieces(
            60,
            780,
            10,
            &[
                ("Cua", 20),
                ("drante", -300),
                ("de", -300),
                ("Estefanía", 0),
            ],
        ),
        text(60, 750, 10, "turno"),
        text(90, 750, 10, "especial"),
        text(60, 700, 10, "La reunión de equipo"),
        text(360, 700, 10, "Otra cosa distinta"),
        text(60, 687, 10, "empieza a las nueve"),
        text(360, 687, 10, "sin relación alguna"),
    ]
    .concat();
    vec![
        sheet(report),
        sheet(columns),
        Page {
            width: 595,
            height: 842,
            rotate: 90,
            content: sideways(100, 150, 12, "Nota girada: reunión el viernes"),
        },
        sheet(
            [
                SCANNED.to_vec(),
                hidden(60, 500, 10, "Texto oculto de un escaneo"),
            ]
            .concat(),
        ),
    ]
}

/// Dos páginas sin ninguna letra: un escaneo y unos colores.
fn textless() -> Vec<Page> {
    vec![
        sheet(SCANNED.to_vec()),
        sheet(fill("0 0 1", 100, 400, 200, 100)),
    ]
}

/// Una imagen en grises de `width` × `height`, como la de un escaneo con renglones.
fn scanned_image(width: usize, height: usize) -> Vec<u8> {
    let pixels: Vec<u8> = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            if y % 40 < 6 && x > width / 12 && x < width - width / 12 {
                60
            } else {
                235 + ((x * 7 + y * 13) % 17) as u8
            }
        })
        .collect();
    let mut image = format!(
        "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} \
         /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n",
        pixels.len()
    )
    .into_bytes();
    image.extend(pixels);
    image.extend_from_slice(b"\nendstream");
    image
}

/// `scan` es una imagen que las páginas pueden dibujar con el nombre `Scan`.
fn build(pages: &[Page], lock: Option<&Lock>, scan: Option<Vec<u8>>) -> Vec<u8> {
    // 1 el catálogo, 2 el árbol de páginas, 3 la letra; después, cada página y su contenido; y al
    // final, si va cifrado, cómo.
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 4 + 2 * i))
        .collect();
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        format!(
            "<< /Type /Pages /Count {} /Kids [{}] >>",
            pages.len(),
            kids.join(" ")
        )
        .into_bytes(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    ];
    let keys = lock.map(Keys::new);
    // La imagen va detrás de las páginas y sus contenidos.
    let images = if scan.is_some() {
        format!(" /XObject << /Scan {} 0 R >>", 4 + 2 * pages.len())
    } else {
        String::new()
    };
    for (i, page) in pages.iter().enumerate() {
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Rotate {} \
                 /Resources << /Font << /F1 3 0 R >>{images} >> /Contents {} 0 R >>",
                page.width,
                page.height,
                page.rotate,
                5 + 2 * i
            )
            .into_bytes(),
        );
        let mut content = page.content.clone();
        if let Some(keys) = &keys {
            keys.encrypt(objects.len() + 1, &mut content);
        }
        let mut stream = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        stream.extend(content);
        stream.extend_from_slice(b"\nendstream");
        objects.push(stream);
    }
    objects.extend(scan);
    let mut extra = String::new();
    if let Some(keys) = &keys {
        objects.push(
            format!(
                "<< /Filter /Standard /V 1 /R 2 /O <{}> /U <{}> /P {} >>",
                hex(&keys.owner),
                hex(&keys.user),
                Keys::PERMISSIONS
            )
            .into_bytes(),
        );
        extra = format!(
            " /Encrypt {} 0 R /ID [<{}> <{}>]",
            objects.len(),
            hex(&ID),
            hex(&ID)
        );
    }

    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).into_bytes());
        out.extend_from_slice(object);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).into_bytes());
    for offset in offsets {
        out.extend(format!("{offset:010} 00000 n \n").into_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R{extra} >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .into_bytes(),
    );
    out
}

/// Cuántas páginas tiene el grande y el tamaño de su imagen (A4 a 150 puntos por pulgada).
const MANY: usize = 300;
const SCAN: (usize, usize) = (1240, 1754);

/// Un PDF largo para medir: páginas de texto y, cada cinco, una «escaneada».
fn large() -> Vec<u8> {
    let pages: Vec<Page> = (0..MANY)
        .map(|number| {
            let content = if number % 5 == 4 {
                SCANNED.to_vec()
            } else {
                let mut content = text(40, 800, 14, &format!("Página {} de ejemplo", number + 1));
                for line in 0..55 {
                    content.extend(text(
                        40,
                        780 - 13 * line,
                        10,
                        "turno horario semana lunes martes total cuadrante informe nota fecha",
                    ));
                }
                content
            };
            Page {
                width: 595,
                height: 842,
                rotate: 0,
                content,
            }
        })
        .collect();
    build(&pages, None, Some(scanned_image(SCAN.0, SCAN.1)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02X}")).collect()
}

/// El cifrado estándar de 40 bits (revisión 2), el más sencillo de los que admite un PDF.
struct Keys {
    file: [u8; 5],
    owner: [u8; 32],
    user: [u8; 32],
}

impl Keys {
    const PERMISSIONS: i32 = -44;

    fn new(lock: &Lock) -> Keys {
        let pad = |password: &str| {
            let mut full = [0; 32];
            for (to, from) in full
                .iter_mut()
                .zip(password.bytes().chain(PADDING.iter().copied()))
            {
                *to = from;
            }
            full
        };
        let user_password = pad(lock.user);
        let mut owner = user_password;
        rc4(&md5(&pad(lock.owner))[..5], &mut owner);
        let mut input = user_password.to_vec();
        input.extend(owner);
        input.extend(Self::PERMISSIONS.to_le_bytes());
        input.extend(ID);
        let file: [u8; 5] = md5(&input)[..5].try_into().expect("cinco bytes");
        let mut user = PADDING;
        rc4(&file, &mut user);
        Keys { file, owner, user }
    }

    /// Cifra el contenido del objeto `number`.
    fn encrypt(&self, number: usize, data: &mut [u8]) {
        let mut input = self.file.to_vec();
        input.extend(&u32::try_from(number).expect("pocos").to_le_bytes()[..3]);
        input.extend([0, 0]);
        rc4(&md5(&input)[..10], data);
    }
}

fn rc4(key: &[u8], data: &mut [u8]) {
    let mut state: [u8; 256] = std::array::from_fn(|i| i as u8);
    let mut j = 0_u8;
    for i in 0..256 {
        j = j.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
        state.swap(i, j.into());
    }
    let (mut i, mut j) = (0_u8, 0_u8);
    for byte in data {
        i = i.wrapping_add(1);
        j = j.wrapping_add(state[usize::from(i)]);
        state.swap(i.into(), j.into());
        let at = state[usize::from(i)].wrapping_add(state[usize::from(j)]);
        *byte ^= state[usize::from(at)];
    }
}

/// RFC 1321.
fn md5(data: &[u8]) -> [u8; 16] {
    const SHIFTS: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend((data.len() as u64 * 8).to_le_bytes());

    let mut hash: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in message.as_chunks::<64>().0 {
        let words: Vec<u32> = block
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        let [mut a, mut b, mut c, mut d] = hash;
        for i in 0..64 {
            let (mix, word) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let constant = (((i + 1) as f64).sin().abs() * 4_294_967_296.0) as u32;
            let sum = a
                .wrapping_add(mix)
                .wrapping_add(constant)
                .wrapping_add(words[word]);
            (a, d, c) = (d, c, b);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i / 16 * 4 + i % 4]));
        }
        for (total, part) in hash.iter_mut().zip([a, b, c, d]) {
            *total = total.wrapping_add(part);
        }
    }
    let mut out = [0; 16];
    for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(hash) {
        *bytes = word.to_le_bytes();
    }
    out
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, file] = arguments.as_slice()
        && mode == "grande"
    {
        let bytes = large();
        std::fs::write(file, &bytes).expect("se escribe");
        println!("{file}: {} bytes, {MANY} páginas", bytes.len());
        return;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/documents/pdf");
    std::fs::create_dir_all(&folder).expect("se crea la carpeta");
    let locked = Lock {
        user: "secreto",
        owner: "dueno",
    };
    let limited = Lock {
        user: "",
        owner: "dueno",
    };
    let whole = build(&three_pages(), None, None);
    // Cortado justo después del catálogo: tiene la cabecera de un PDF, pero ninguna página.
    let cut = whole
        .windows(7)
        .position(|window| window == b"endobj\n")
        .expect("un objeto")
        + 7;
    let files = [
        ("tres-paginas.pdf", whole.clone()),
        ("danado.pdf", whole[..cut].to_vec()),
        (
            "con-contrasena.pdf",
            build(&one_page(), Some(&locked), None),
        ),
        (
            "solo-restricciones.pdf",
            build(&one_page(), Some(&limited), None),
        ),
        (
            "busqueda.pdf",
            build(&searchable(), None, Some(scanned_image(62, 88))),
        ),
        (
            "sin-texto.pdf",
            build(&textless(), None, Some(scanned_image(62, 88))),
        ),
    ];
    for (name, bytes) in files {
        std::fs::write(folder.join(name), &bytes).expect("se escribe");
        println!("{name}: {} bytes", bytes.len());
    }
}
