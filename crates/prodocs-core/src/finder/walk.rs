//! El recorrido de las carpetas donde se busca.

use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

use super::Found;

/// Cuántos archivos van, como mucho, en cada tanda.
pub const BATCH: usize = 500;

/// Lo que se hace esperar a lo ya encontrado cuando no se llena una tanda.
const PAUSE: Duration = Duration::from_millis(100);

/// Una carpeta por recorrer.
struct Folder {
    path: Arc<Path>,
    /// Es uno de los almacenamientos: su carpeta `Android` es la del sistema.
    root: bool,
    /// Es esa carpeta `Android`.
    android: bool,
}

/// Recorre `roots` (los almacenamientos del teléfono) y entrega los archivos por tandas, según
/// los va encontrando. Se salta lo oculto, `Android/data` y `Android/obb`, y no entra por los
/// enlaces a carpetas, que pueden dar vueltas. Lo que no se deja leer se deja atrás. En cuanto
/// `cancel` es cierto, para y no entrega nada más.
pub fn walk(roots: &[PathBuf], cancel: &AtomicBool, mut deliver: impl FnMut(Vec<Found>)) {
    let cancelled = || cancel.load(Ordering::Relaxed);
    // Por niveles: lo que está más a mano sale primero.
    let mut pending: VecDeque<Folder> = roots
        .iter()
        .map(|root| Folder {
            path: root.as_path().into(),
            root: true,
            android: false,
        })
        .collect();
    let mut batch = Vec::new();
    let mut delivered = Instant::now();

    while let Some(folder) = pending.pop_front() {
        if cancelled() {
            return;
        }
        let Ok(entries) = fs::read_dir(&folder.path) else {
            continue;
        };
        for entry in entries.flatten() {
            if cancelled() {
                return;
            }
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                let private = folder.android
                    && (name.eq_ignore_ascii_case("data") || name.eq_ignore_ascii_case("obb"));
                if !private {
                    pending.push_back(Folder {
                        path: entry.path().into(),
                        root: false,
                        android: folder.root && name.eq_ignore_ascii_case("Android"),
                    });
                }
                continue;
            }
            // De un enlace cuenta a dónde lleva; si es a una carpeta, no se entra.
            let metadata = if kind.is_symlink() {
                fs::metadata(entry.path())
            } else {
                entry.metadata()
            };
            let Ok(metadata) = metadata else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let modified = metadata.modified().unwrap_or(UNIX_EPOCH);
            batch.push(Found::new(
                folder.path.clone(),
                name,
                metadata.len(),
                modified,
            ));
            if batch.len() >= BATCH {
                deliver(std::mem::take(&mut batch));
                delivered = Instant::now();
            }
        }
        if !batch.is_empty() && delivered.elapsed() >= PAUSE && !cancelled() {
            deliver(std::mem::take(&mut batch));
            delivered = Instant::now();
        }
    }
    if !batch.is_empty() && !cancelled() {
        deliver(batch);
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::path::Path;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    /// Crea el archivo y las carpetas que le falten.
    fn write(root: &Path, file: &str, content: &str) {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn tree(files: &[&str]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for file in files {
            write(root.path(), file, "x");
        }
        root
    }

    fn everything(roots: &[PathBuf]) -> Vec<Found> {
        let mut found = Vec::new();
        walk(roots, &AtomicBool::new(false), |batch| found.extend(batch));
        found
    }

    /// Los archivos encontrados bajo `root`, como rutas relativas con `/`, en orden.
    fn relative(root: &Path) -> Vec<String> {
        let mut paths: Vec<String> = everything(&[root.to_owned()])
            .iter()
            .map(|found| {
                let path = found.path();
                let path = path.strip_prefix(root).unwrap();
                path.to_string_lossy().replace('\\', "/")
            })
            .collect();
        paths.sort();
        paths
    }

    #[test]
    fn it_finds_the_files_of_every_folder_with_name_folder_size_and_date() {
        let first = tree(&[]);
        let second = tree(&["otra.txt"]);
        write(first.path(), "raíz.txt", "123");
        write(first.path(), "uno/dos/Peña.pdf", "12345");
        let date = UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        File::options()
            .write(true)
            .open(first.path().join("uno/dos/Peña.pdf"))
            .unwrap()
            .set_modified(date)
            .unwrap();

        let found = everything(&[first.path().to_owned(), second.path().to_owned()]);

        let mut names: Vec<&str> = found.iter().map(|file| file.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec!["Peña.pdf", "otra.txt", "raíz.txt"],
            "las carpetas no son resultados"
        );
        let file = found.iter().find(|file| file.name == "Peña.pdf").unwrap();
        assert_eq!(*file.folder, *first.path().join("uno").join("dos"));
        assert_eq!(file.size, 5);
        assert_eq!(file.modified, date);
        assert_eq!(fs::read_to_string(file.path()).unwrap(), "12345");
    }

    #[test]
    fn hidden_files_and_folders_are_skipped() {
        let root = tree(&[
            "visible.txt",
            ".oculto.txt",
            ".papelera/borrado.txt",
            "a/.miniaturas/1.jpg",
            "a/foto.jpg",
        ]);
        assert_eq!(relative(root.path()), vec!["a/foto.jpg", "visible.txt"]);
    }

    #[test]
    fn the_private_folders_of_other_apps_are_skipped() {
        let root = tree(&[
            "Android/data/app/privado.txt",
            "Android/obb/app/datos.obb",
            "Android/media/app/foto.jpg",
            "Android/nota.txt",
            "proyecto/Android/data/mio.txt",
            "data/mio.txt",
        ]);
        assert_eq!(
            relative(root.path()),
            vec![
                "Android/media/app/foto.jpg",
                "Android/nota.txt",
                "data/mio.txt",
                "proyecto/Android/data/mio.txt",
            ]
        );
    }

    /// Un enlace a una carpeta: en Windows, una unión, que no pide permisos.
    fn link_folder(target: &Path, link: &Path) {
        #[cfg(windows)]
        {
            let status = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .stdout(std::process::Stdio::null())
                .status()
                .unwrap();
            assert!(status.success());
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
    }

    #[test]
    fn a_link_that_goes_round_in_circles_is_not_followed() {
        let root = tree(&["a/uno.txt", "dos.txt"]);
        // Sin barras `/` en las rutas: `mklink` las toma por opciones.
        let a = root.path().join("a");
        link_folder(root.path(), &a.join("vuelta"));
        link_folder(&a, &a.join("a sí misma"));
        assert_eq!(relative(root.path()), vec!["a/uno.txt", "dos.txt"]);
    }

    /// Impide listar la carpeta (o lo vuelve a permitir), como las que el sistema no deja leer.
    fn set_locked(folder: &Path, locked: bool) {
        #[cfg(windows)]
        {
            let user = std::env::var("USERNAME").unwrap();
            let mut icacls = std::process::Command::new("icacls");
            icacls.arg(folder);
            if locked {
                icacls.args(["/deny", &format!("{user}:(RD)")]);
            } else {
                icacls.args(["/remove:d", &user]);
            }
            let status = icacls.stdout(std::process::Stdio::null()).status().unwrap();
            assert!(status.success());
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = if locked { 0o000 } else { 0o755 };
            fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
        }
    }

    /// Vuelve a dejar leer la carpeta aunque el test falle, para poder borrarla.
    struct Locked(PathBuf);

    impl Drop for Locked {
        fn drop(&mut self) {
            set_locked(&self.0, false);
        }
    }

    #[test]
    fn a_folder_that_cannot_be_read_does_not_cut_the_rest() {
        let root = tree(&["antes/1.txt", "cerrada/2.txt", "después/3.txt", "4.txt"]);
        let closed = root.path().join("cerrada");
        set_locked(&closed, true);
        let _guard = Locked(closed.clone());
        assert!(fs::read_dir(&closed).is_err(), "la carpeta sigue abierta");

        assert_eq!(
            relative(root.path()),
            vec!["4.txt", "antes/1.txt", "después/3.txt"]
        );
    }

    #[test]
    fn a_folder_that_does_not_exist_does_not_cut_the_rest() {
        let root = tree(&["1.txt"]);
        let missing = root.path().join("no está");
        let found = everything(&[missing, root.path().to_owned()]);
        assert_eq!(found.len(), 1);
    }

    fn many_files(count: usize) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        for n in 0..count {
            write(root.path(), &format!("{}/{n}.txt", n % 7), "");
        }
        root
    }

    #[test]
    fn it_delivers_in_batches() {
        let root = many_files(2 * BATCH + 1);
        let mut sizes = Vec::new();
        walk(
            &[root.path().to_owned()],
            &AtomicBool::new(false),
            |batch| {
                sizes.push(batch.len());
            },
        );
        assert!(sizes.len() >= 3, "{sizes:?}");
        assert!(
            sizes.iter().all(|&size| 0 < size && size <= BATCH),
            "{sizes:?}"
        );
        assert_eq!(sizes.iter().sum::<usize>(), 2 * BATCH + 1);
    }

    #[test]
    fn it_can_be_cancelled() {
        let root = many_files(2 * BATCH + 1);
        let cancel = AtomicBool::new(false);
        let mut deliveries = 0;
        walk(&[root.path().to_owned()], &cancel, |_| {
            deliveries += 1;
            cancel.store(true, Ordering::Relaxed);
        });
        assert_eq!(deliveries, 1);

        walk(&[root.path().to_owned()], &cancel, |_| {
            panic!("cancelado antes de empezar");
        });
    }
}
