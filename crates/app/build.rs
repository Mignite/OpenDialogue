//! En Windows el exe de los tests unitarios de `rod-app` acaba en
//! `target/debug/build/rod-app/<hash>/out`, que es este `OUT_DIR`. El
//! build script de `rod-player` copia las DLLs a `target/debug` y `deps`,
//! pero no puede conocer este directorio: sin esta copia el proceso muere
//! con `STATUS_DLL_NOT_FOUND` antes de `main` (lo que en CI aparece como
//! «test failed» sin ninguna salida útil).

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if !cfg!(windows) {
        return;
    }
    let Ok(out_raw) = std::env::var("OUT_DIR") else {
        return;
    };
    let out = PathBuf::from(out_raw);
    let raiz = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());

    embeber_icono_windows(&raiz, &out);

    let mut fuentes = vec![raiz.join("../../third_party/mpv")];
    for variable in ["VCPKG_ROOT", "VCPKG_INSTALLATION_ROOT"] {
        if let Ok(valor) = std::env::var(variable) {
            fuentes.push(PathBuf::from(valor).join("installed/x64-windows/bin"));
        }
    }
    if let Ok(valor) = std::env::var("ASS_DIR") {
        fuentes.push(PathBuf::from(valor).join("bin"));
    }

    let mut destinos = vec![out.clone()];
    if let Some(perfil) = out
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
    {
        destinos.push(perfil.join("deps"));
        destinos.push(perfil.to_path_buf());
    }

    for fuente in fuentes {
        let Ok(entradas) = std::fs::read_dir(&fuente) else {
            continue;
        };
        for entrada in entradas.flatten() {
            let ruta = entrada.path();
            if ruta.extension().and_then(|e| e.to_str()) != Some("dll") {
                continue;
            }
            let nombre = match ruta.file_name() {
                Some(n) => n,
                None => continue,
            };
            for destino in &destinos {
                let _ = std::fs::copy(&ruta, destino.join(nombre));
            }
        }
    }
}

/// El icono del Explorador y de la barra de tareas se toma del recurso RT_ICON
/// del PE, no del `ViewportBuilder::with_icon` de egui (ese solo vale para la
/// ventana ya creada). Se compila con el `rc.exe` del Windows SDK que ya trae
/// el toolchain MSVC: no hace falta ninguna crate de build nueva. Sin SDK se
/// avisa y el build sigue, porque el icono de la ventana sigue funcionando.
fn embeber_icono_windows(raiz: &Path, out: &Path) {
    let assets = raiz.join("assets");
    let ico = assets.join("opendialogue.ico");
    let rc = assets.join("opendialogue.rc");
    for ruta in [&ico, &rc] {
        println!("cargo:rerun-if-changed={}", ruta.display());
        if !ruta.exists() {
            println!(
                "cargo:warning=falta {}; el exe no llevará icono de recurso",
                ruta.display()
            );
            return;
        }
    }
    let Some(rc_exe) = rc_exe_del_sdk() else {
        println!("cargo:warning=rc.exe del Windows SDK no encontrado; sin icono de recurso");
        return;
    };
    let recurso = out.join("opendialogue.res");
    let estado = Command::new(rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&recurso)
        .arg("opendialogue.rc")
        .current_dir(&assets)
        .status();
    match estado {
        Ok(estado) if estado.success() => {
            println!("cargo:rustc-link-arg={}", recurso.display());
        }
        Ok(estado) => println!("cargo:warning=rc.exe devolvió {estado}; sin icono de recurso"),
        Err(error) => println!("cargo:warning=no se pudo ejecutar rc.exe: {error}"),
    }
}

/// Busca `rc.exe` entre los Windows SDK instalados, de menor a mayor versión.
fn rc_exe_del_sdk() -> Option<PathBuf> {
    let programas =
        std::env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_owned());
    let bins = PathBuf::from(programas).join(r"Windows Kits\10\bin");
    let mut candidatos: Vec<PathBuf> = std::fs::read_dir(bins)
        .ok()?
        .flatten()
        .map(|entrada| entrada.path().join(r"x64\rc.exe"))
        .filter(|ruta| ruta.is_file())
        .collect();
    candidatos.sort();
    candidatos.pop()
}
