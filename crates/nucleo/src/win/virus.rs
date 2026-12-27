//! Qué antivirus protege el equipo. El análisis lo hace Microsoft Defender.
use crate::apps::{abrir, de_pruebas, powershell};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

/// `None` es que no se sabe, no que esté apagado.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Defensa {
    pub activo: Option<bool>,
    pub tiempo_real: Option<bool>,
    pub nombre: Option<String>,
    /// Último análisis, en segundos desde 1970. Solo lo dice Microsoft Defender.
    pub ultima: Option<i64>,
    /// Cuándo se pusieron al día sus datos de virus.
    pub actualizado: Option<i64>,
}

const DEFENDER: &str = "Microsoft Defender";

/// Texto fijo. Si una de las dos preguntas falla, la otra sigue valiendo.
/// Sin ese `else`, una fecha que falta llegaría como `{}` y no se entendería nada de la respuesta.
const PREGUNTA: &str = "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; \
[Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; \
function f($t) { if ($t) { ([DateTimeOffset]$t).ToUnixTimeSeconds() } else { $null } }; $d=$null; $o=@(); \
try { $s=Get-MpComputerStatus; $d=@{ activo=[bool]$s.AntivirusEnabled; tiempo_real=[bool]$s.RealTimeProtectionEnabled; \
rapido=(f $s.QuickScanEndTime); completo=(f $s.FullScanEndTime); actualizado=(f $s.AntivirusSignatureLastUpdated) } } catch {}; \
try { $o=@(Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct | ForEach-Object { @{ nombre=[string]$_.displayName; estado=[long]$_.productState } }) } catch {}; \
ConvertTo-Json -Compress -Depth 4 -InputObject @{ defender=$d; todos=$o }";

#[derive(Deserialize)]
struct Respuesta {
    defender: Option<Defender>,
    todos: Vec<Producto>,
}
#[derive(Deserialize)]
struct Defender {
    activo: bool,
    tiempo_real: bool,
    rapido: Option<i64>,
    completo: Option<i64>,
    actualizado: Option<i64>,
}
#[derive(Deserialize)]
struct Producto {
    nombre: String,
    estado: i64,
}

impl Producto {
    /// Esa cifra del estado vale 1 cuando está protegiendo; 0, 2 y 3 son apagado, en pausa y caducado.
    fn activo(&self) -> bool {
        self.estado & 0xF000 == 0x1000
    }

    fn es_defender(&self) -> bool {
        self.nombre.to_lowercase().contains("defender")
    }
}

pub fn estado() -> Defensa {
    if de_pruebas() {
        return Defensa::default();
    }
    powershell(PREGUNTA, None, Duration::from_secs(30)).map(|t| entender(&t)).unwrap_or_default()
}

fn entender(json: &str) -> Defensa {
    let Ok(r) = serde_json::from_str::<Respuesta>(json) else { return Defensa::default() };
    // Con otro antivirus en marcha, Defender se aparta: cuenta el que protege.
    if let Some(p) = r.todos.iter().find(|p| p.activo() && !p.es_defender()) {
        return Defensa { activo: Some(true), tiempo_real: Some(true), nombre: Some(p.nombre.clone()), ..Default::default() };
    }
    let fecha = |f: Option<i64>| f.filter(|s| *s > 0);
    if let Some(d) = r.defender {
        return Defensa {
            activo: Some(d.activo),
            tiempo_real: Some(d.activo && d.tiempo_real),
            nombre: Some(DEFENDER.into()),
            ultima: fecha(d.rapido).max(fecha(d.completo)),
            actualizado: fecha(d.actualizado),
        };
    }
    match r.todos.iter().find(|p| p.activo()).or(r.todos.first()) {
        Some(p) => Defensa {
            activo: Some(p.activo()),
            tiempo_real: Some(p.activo()),
            nombre: Some(if p.es_defender() { DEFENDER.into() } else { p.nombre.clone() }),
            ..Default::default()
        },
        None => Defensa::default(),
    }
}

/// Pide a Microsoft Defender un análisis rápido, espera a que acabe y devuelve cuántas amenazas ha visto.
/// Lo que encuentra lo aparta él, como siempre.
/// Si Windows no confirma que ha terminado, es un fallo: nunca se da por limpio lo que no se ha mirado.
pub fn analizar(limite: Duration) -> Result<u32, String> {
    const ORDEN: &str = "$ErrorActionPreference='Stop'; $ProgressPreference='SilentlyContinue'; $i=(Get-Date).AddSeconds(-1); \
Start-MpScan -ScanType QuickScan; if (-not ((Get-MpComputerStatus).QuickScanEndTime -ge $i)) { exit 1 }; @(Get-MpThreatDetection | Where-Object { $_.InitialDetectionTime -ge $i }).Count";
    if de_pruebas() {
        return Err("En las pruebas no se analiza el equipo.".into());
    }
    powershell(ORDEN, None, limite)
        .and_then(|t| t.trim().parse().ok())
        .ok_or_else(|| "Microsoft Defender no ha podido hacer el análisis desde aquí. Puedes hacerlo en Seguridad de Windows.".into())
}

/// Abre Seguridad de Windows en la parte de virus.
pub fn abrir_seguridad() -> Result<(), String> {
    if de_pruebas() {
        return Err("En las pruebas no se abre Seguridad de Windows.".into());
    }
    abrir(Path::new("windowsdefender://threat"), "")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn defender_encendido() {
        let d = entender(r#"{"defender":{"activo":true,"tiempo_real":true,"rapido":200,"completo":null,"actualizado":300},"todos":[{"nombre":"Windows Defender","estado":397568}]}"#);
        assert_eq!(d, Defensa { activo: Some(true), tiempo_real: Some(true), nombre: Some(DEFENDER.into()), ultima: Some(200), actualizado: Some(300) });
    }

    #[test]
    fn manda_el_otro_antivirus_si_protege() {
        let con = |estado: i64| {
            entender(&format!(r#"{{"defender":{{"activo":false,"tiempo_real":false,"rapido":null,"completo":null,"actualizado":null}},"todos":[{{"nombre":"Otro","estado":{estado}}}]}}"#))
        };
        let d = con(0x41000);
        assert_eq!((d.activo, d.nombre.as_deref()), (Some(true), Some("Otro")));
        let d = con(0x40000);
        assert_eq!((d.activo, d.nombre.as_deref()), (Some(false), Some(DEFENDER)));
    }

    #[test]
    fn si_no_responde_no_se_sabe() {
        for t in ["", "algo", r#"{"defender":null,"todos":[]}"#] {
            assert_eq!(entender(t), Defensa::default(), "{t}");
        }
    }
}
