#![cfg(unix)]
use nucleo::permisos::{acceso_total, Estado, PERMISOS};

/// Solo consulta: no puede hacer saltar ningún aviso.
#[test]
fn se_consultan_sin_pedirlos() {
    for e in PERMISOS.iter().map(|p| p.estado()).chain([acceso_total()]) {
        assert_ne!(e, Estado::Desconocido);
    }
}
