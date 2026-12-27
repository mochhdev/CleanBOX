//! iPhone por cable: leer la pantalla, decidir si se puede tocar y tocar.
pub mod almacen;
pub mod archivos;
pub mod limpieza;
pub mod pantalla;
pub mod telefono;

/// Hace un trabajo entero con el iPhone y espera a que acabe. Bloquea: se llama desde un hilo aparte.
pub fn correr<T>(f: impl std::future::Future<Output = T>) -> Result<T, String> {
    let r = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().map_err(|e| e.to_string())?;
    Ok(r.block_on(f))
}
