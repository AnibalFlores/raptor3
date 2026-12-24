//! Consulta a Discogs (https://www.discogs.com), la base de ediciones
//! discograficas: buena para el año original y el album de un tema. Es
//! opcional, porque su busqueda pide un token personal (gratuito).
//!
//! 1. Una busqueda por artista y tema, primero entre las obras ("master", que
//!    agrupan todas las ediciones de un disco) y, si no hay, entre las
//!    ediciones sueltas.
//! 2. La ficha de las mas antiguas, para confirmar que el tema figura en su
//!    lista (la busqueda es aproximada).
//!
//! De Discogs se toman el album, el año y el genero; no el titulo ni el
//! artista, que ahi suelen ir sin acentos y con mayusculas en cada palabra.
//! El token viaja en el encabezado, nunca en la direccion ni en los avisos.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::caratulas::{IDENTIFICACION, TIEMPO_MAXIMO_DE_LA_CONSULTA, comparable, mismo_artista, sin_parentesis};
use super::datos_de_internet::{TOLERANCIA_DE_DURACION, TemaBuscado, limpiar_album, parece_recopilatorio};
use super::pausa::{PausaDeFuente, servicio_caido};
use crate::dominio::DatosDescriptivos;

/// Donde cada usuario genera su token.
pub const PAGINA_DEL_TOKEN: &str = "https://www.discogs.com/settings/developers";
const API: &str = "https://api.discogs.com";
const RESULTADOS: &str = "15";
/// Discogs admite 60 consultas por minuto con token.
const PAUSA_ENTRE_CONSULTAS: Duration = Duration::from_millis(1_050);
/// Fichas que se leen como mucho por busqueda.
const FICHAS_POR_BUSQUEDA: usize = 3;

/// Si no responde o rechaza el token, no se lo consulta por un rato.
static PAUSA: PausaDeFuente = PausaDeFuente::nueva(Duration::from_secs(2 * 60));
/// Momento reservado para la ultima consulta.
static ULTIMA_CONSULTA: Mutex<Option<Instant>> = Mutex::new(None);

/// Un disco de la busqueda.
#[derive(Debug, PartialEq)]
struct Disco {
    id: u64,
    anio: Option<u16>,
    es_album: bool,
}

/// Album, año y genero del tema; None si no hay una coincidencia segura o el
/// tema no tiene artista. Bloquea mientras consulta.
pub(super) fn buscar_en_discogs(tema: &TemaBuscado, token: &str) -> Result<Option<DatosDescriptivos>, String> {
    let Some(artista) = tema.artista.as_deref() else {
        return Ok(None);
    };
    if PAUSA.activa() {
        return Err(tr!("Discogs no responde o rechazó el token: se saltea por unos minutos"));
    }
    let agente = agente();
    let titulo = sin_parentesis(&tema.titulo);
    for (tipo, fichas) in [("master", "masters"), ("release", "releases")] {
        let parametros = [("artist", artista), ("track", titulo.as_str()), ("type", tipo), ("per_page", RESULTADOS)];
        let busqueda = pedir(&agente, token, &format!("{API}/database/search"), &parametros)?;
        let datos = reunir(discos_de(&busqueda, artista), tema, |id| pedir(&agente, token, &format!("{API}/{fichas}/{id}"), &[]))?;
        if datos.is_some() {
            return Ok(datos);
        }
    }
    Ok(None)
}

/// Comprueba un token: devuelve el nombre de usuario al que pertenece.
pub fn verificar_token_de_discogs(token: &str) -> Result<String, String> {
    let respuesta = pedir(&agente(), token, &format!("{API}/oauth/identity"), &[])?;
    // Puede haber quedado en pausa por el token anterior.
    PAUSA.quitar();
    Ok(respuesta.get("username").and_then(Value::as_str).unwrap_or_default().to_string())
}

fn agente() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(TIEMPO_MAXIMO_DE_LA_CONSULTA)).user_agent(IDENTIFICACION).build().into()
}

/// Espera el turno de la proxima consulta, para no pasar el limite.
fn esperar_turno() {
    let ahora = Instant::now();
    let turno = {
        let mut ultima = ULTIMA_CONSULTA.lock().unwrap_or_else(PoisonError::into_inner);
        let turno = ultima.map_or(ahora, |ultima| (ultima + PAUSA_ENTRE_CONSULTAS).max(ahora));
        *ultima = Some(turno);
        turno
    };
    std::thread::sleep(turno - ahora);
}

fn pedir(agente: &ureq::Agent, token: &str, direccion: &str, parametros: &[(&str, &str)]) -> Result<Value, String> {
    esperar_turno();
    let mut pedido = agente.get(direccion).header("Authorization", format!("Discogs token={token}"));
    for (clave, valor) in parametros {
        pedido = pedido.query(*clave, *valor);
    }
    let texto = pedido.call().and_then(|mut respuesta| respuesta.body_mut().read_to_string()).map_err(|error| {
        let rechazado = matches!(error, ureq::Error::StatusCode(401));
        if rechazado || servicio_caido(&error) {
            log::warn!("Discogs: {error}; se saltea por unos minutos");
            PAUSA.iniciar();
        }
        if rechazado {
            tr!("Discogs rechazó el token: revíselo o genere uno nuevo")
        } else {
            tr!("No se pudo consultar Discogs: {error}", error = error)
        }
    })?;
    serde_json::from_str(&texto).map_err(|error| tr!("Respuesta de Discogs ilegible: {error}", error = error))
}

/// Los discos del artista en una busqueda, sin los recopilatorios y del mas
/// antiguo al mas nuevo (sin año, al final).
fn discos_de(busqueda: &Value, artista: &str) -> Vec<Disco> {
    let resultados = busqueda.get("results").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut discos: Vec<Disco> = resultados
        .iter()
        .filter_map(|resultado| {
            // "Soda Stereo - Canción Animal"; los homonimos llevan un numero: "Genesis (2)".
            let (de, nombre) = resultado.get("title")?.as_str()?.split_once(" - ")?;
            let formatos = resultado.get("format").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            let es = |formato: &str| formatos.iter().any(|otro| otro.as_str() == Some(formato));
            if !mismo_artista(&sin_parentesis(de), artista) || es("Compilation") || parece_recopilatorio(nombre) {
                return None;
            }
            Some(Disco {
                id: resultado.get("id")?.as_u64()?,
                anio: resultado.get("year").and_then(Value::as_str).and_then(|anio| anio.parse().ok()).filter(|anio| crate::audio::anio_valido(*anio)),
                es_album: es("Album"),
            })
        })
        .collect();
    discos.sort_by_key(|disco| disco.anio.unwrap_or(u16::MAX));
    discos
}

/// Junta los datos de los discos que de verdad traen el tema: el año y el
/// genero del mas antiguo (puede ser el simple) y el nombre del primer album.
fn reunir(discos: Vec<Disco>, tema: &TemaBuscado, mut leer_ficha: impl FnMut(u64) -> Result<Value, String>) -> Result<Option<DatosDescriptivos>, String> {
    let mut datos = DatosDescriptivos::default();
    for disco in discos.into_iter().take(FICHAS_POR_BUSQUEDA) {
        let ficha = leer_ficha(disco.id)?;
        if !trae_el_tema(&ficha, tema) {
            continue;
        }
        datos.anio = datos.anio.or(disco.anio);
        datos.genero = datos.genero.or_else(|| Some(ficha.get("genres")?.as_array()?.first()?.as_str()?.to_string()));
        if disco.es_album {
            datos.album = ficha.get("title").and_then(Value::as_str).map(limpiar_album);
            break;
        }
    }
    Ok((datos != DatosDescriptivos::default()).then_some(datos))
}

/// Si la lista de temas del disco tiene uno con el mismo titulo y, si se
/// conocen las dos, duracion parecida.
fn trae_el_tema(ficha: &Value, tema: &TemaBuscado) -> bool {
    let buscado = comparable(&sin_parentesis(&tema.titulo));
    let pistas = ficha.get("tracklist").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    pistas.iter().any(|pista| {
        let mismo_titulo = pista.get("title").and_then(Value::as_str).is_some_and(|titulo| comparable(&sin_parentesis(titulo)) == buscado);
        let duracion = pista.get("duration").and_then(Value::as_str).and_then(segundos_de);
        mismo_titulo
            && match (duracion, tema.duracion) {
                (Some(una), Some(otra)) => (una - otra).abs() <= TOLERANCIA_DE_DURACION,
                _ => true,
            }
    })
}

/// "3:29" o "1:02:10" en segundos; None si esta vacia o no se entiende.
fn segundos_de(duracion: &str) -> Option<f64> {
    duracion.trim().split(':').try_fold(0u32, |total, parte| total.checked_mul(60)?.checked_add(parte.parse().ok()?)).map(f64::from)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const BUSQUEDA: &str = r#"{"results": [
        {"id": 5, "title": "Soda Stereo - Canción Animal", "year": "1990", "format": ["Vinyl", "LP", "Album"]},
        {"id": 4, "title": "Soda Stereo - De Musica Ligera", "year": "1989", "format": ["Vinyl", "7\"", "Single"]},
        {"id": 3, "title": "Soda Stereo - Grandes Éxitos", "year": "1988", "format": ["CD"]},
        {"id": 2, "title": "Soda Stereo - Zona", "year": "1987", "format": ["CD", "Compilation"]},
        {"id": 1, "title": "Various - Rock", "year": "1986", "format": ["CD", "Album"]},
        {"id": 6, "title": "Soda Stereo (2) - Sin Fecha", "format": ["CD", "Album"]}
    ]}"#;

    fn tema(duracion: Option<f64>) -> TemaBuscado {
        TemaBuscado { titulo: "De música ligera".into(), artista: Some("Soda Stereo".into()), duracion }
    }

    fn ficha(titulo: &str, pista: &str, duracion: &str) -> Value {
        serde_json::json!({"title": titulo, "genres": ["Rock", "Latin"], "tracklist": [{"title": "Otra", "duration": ""}, {"title": pista, "duration": duracion}]})
    }

    #[test]
    fn ordena_los_discos_del_artista_sin_los_recopilatorios() {
        let discos = discos_de(&serde_json::from_str(BUSQUEDA).unwrap(), "soda stereo");
        assert_eq!(
            discos,
            [
                Disco { id: 4, anio: Some(1989), es_album: false },
                Disco { id: 5, anio: Some(1990), es_album: true },
                Disco { id: 6, anio: None, es_album: true },
            ]
        );
        assert!(discos_de(&serde_json::json!({}), "x").is_empty());
    }

    #[test]
    fn toma_el_anio_del_simple_y_el_nombre_del_album() {
        let discos = discos_de(&serde_json::from_str(BUSQUEDA).unwrap(), "Soda Stereo");
        let mut leidas = Vec::new();
        let datos = reunir(discos, &tema(Some(211.0)), |id| {
            leidas.push(id);
            Ok(if id == 4 { ficha("De Musica Ligera", "De Musica Ligera", "") } else { ficha("Canción Animal (Remastered)", "De Música Ligera", "3:29") })
        })
        .unwrap()
        .unwrap();
        assert_eq!((datos.album.as_deref(), datos.anio, datos.genero.as_deref()), (Some("Canción Animal"), Some(1989), Some("Rock")));
        assert_eq!((datos.titulo, datos.artista), (None, None));
        assert_eq!(leidas, [4, 5], "con el album no lee mas fichas");
    }

    #[test]
    fn descarta_los_discos_que_no_traen_el_tema() {
        let discos = || discos_de(&serde_json::from_str(BUSQUEDA).unwrap(), "Soda Stereo");
        assert_eq!(reunir(discos(), &tema(None), |_| Ok(ficha("X", "Música ligera", "3:29"))).unwrap(), None);
        assert_eq!(reunir(discos(), &tema(Some(300.0)), |_| Ok(ficha("X", "De Música Ligera", "3:29"))).unwrap(), None, "otra duracion");
        assert!(reunir(discos(), &tema(None), |_| Err("sin conexion".into())).is_err());
    }

    #[test]
    fn lee_las_duraciones() {
        assert_eq!(segundos_de("3:29"), Some(209.0));
        assert_eq!(segundos_de("1:02:10"), Some(3730.0));
        assert_eq!(segundos_de(""), None);
        assert_eq!(segundos_de("aprox. 3"), None);
    }

    /// Consulta real sin una cuenta: Discogs rechaza un token inventado. Se
    /// corre a mano con `cargo test token_inventado -- --ignored`.
    #[test]
    #[ignore = "necesita internet"]
    fn discogs_rechaza_un_token_inventado() {
        let error = verificar_token_de_discogs("inventado").unwrap_err();
        assert!(!error.contains("inventado"), "{error}");
        assert!(PAUSA.activa());
        PAUSA.quitar();
    }

    /// Consulta real: `RAPTOR_TOKEN_DE_DISCOGS=... cargo test discogs_real -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita internet y un token"]
    fn consulta_a_discogs_real() {
        let token = std::env::var("RAPTOR_TOKEN_DE_DISCOGS").expect("RAPTOR_TOKEN_DE_DISCOGS");
        let datos = buscar_en_discogs(&tema(None), &token).unwrap().unwrap();
        println!("{datos:?}");
        assert_eq!(datos.anio, Some(1990));
    }
}
