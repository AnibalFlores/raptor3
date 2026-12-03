//! Marcadores de bloque fijo en la lista: un inicio y un fin entre los que
//! Mezclar y el orden por BPM no cambian nada.
//!
//! Cada marcador es una fila de la lista que apunta a un archivo chico de la
//! carpeta de datos (asi la lista lo guarda y lo recupera como cualquier
//! otra pista). No suena: la reproduccion y las mezclas lo saltean, sin
//! avisar, y no se analiza ni entra al catalogo.
//!
//! Las tandas que encola la pauta usan un par propio ("Inicio de tanda" y
//! "Fin de tanda"): funcionan igual que un bloque fijo, pero se reconocen
//! para no guardarlas con la lista y quitarlas al salir del aire.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::Controlador;
use crate::dominio::{MarcadorDeBloque, Pista, bloque_de, posiciones_fijas};
use crate::persistencia::carpeta_del_usuario;

/// Como se muestran los marcadores en la lista.
pub(super) const TIPO_DEL_MARCADOR: &str = "Bloque fijo";
pub(super) fn ayuda_del_marcador() -> String {
    tr!("Mezclar y BPM no cambian lo que queda dentro")
}

const CONTENIDO: &str = "Marcador de bloque fijo de MCP Raptor Player: Mezclar y BPM no cambian lo que queda entre el inicio y el fin.\n";

pub(super) fn titulo_del_marcador(marcador: MarcadorDeBloque) -> String {
    match marcador {
        MarcadorDeBloque::Inicio => tr!("Inicio de bloque fijo"),
        MarcadorDeBloque::Fin => tr!("Fin de bloque fijo"),
    }
}

/// Carpeta de los marcadores dentro de la carpeta de datos.
const CARPETA_DE_MARCADORES: &str = "marcadores";

/// Los cuatro marcadores: (inicio o fin, si es de una tanda encolada).
const TODOS_LOS_MARCADORES: [(MarcadorDeBloque, bool); 4] = [
    (MarcadorDeBloque::Inicio, false),
    (MarcadorDeBloque::Fin, false),
    (MarcadorDeBloque::Inicio, true),
    (MarcadorDeBloque::Fin, true),
];

/// Nombre del archivo de cada marcador.
fn nombre_del_marcador(marcador: MarcadorDeBloque, de_tanda: bool) -> &'static str {
    match (marcador, de_tanda) {
        (MarcadorDeBloque::Inicio, false) => "Inicio de bloque fijo.marca",
        (MarcadorDeBloque::Fin, false) => "Fin de bloque fijo.marca",
        (MarcadorDeBloque::Inicio, true) => "Inicio de tanda.marca",
        (MarcadorDeBloque::Fin, true) => "Fin de tanda.marca",
    }
}

/// La pista de cada marcador: siempre el mismo archivo, en la carpeta de datos.
fn pista_del_marcador(marcador: MarcadorDeBloque, de_tanda: bool) -> &'static Pista {
    static PISTAS: [OnceLock<Pista>; 4] = [const { OnceLock::new() }; 4];
    let indice = TODOS_LOS_MARCADORES.iter().position(|par| *par == (marcador, de_tanda)).expect("marcador conocido");
    PISTAS[indice].get_or_init(|| Pista::new(carpeta_del_usuario().join(CARPETA_DE_MARCADORES).join(nombre_del_marcador(marcador, de_tanda))))
}

/// Si la ruta es la de un marcador guardado con otra carpeta de datos (otro
/// equipo, otro usuario u otra RAPTOR_CARPETA_DE_DATOS), la del marcador en
/// esta. Se reconoce por la carpeta y el nombre del archivo, con separadores
/// de Windows o de Linux.
pub(super) fn marcador_en_esta_carpeta(ruta: &Path) -> Option<PathBuf> {
    let (carpeta, nombre) = carpeta_y_nombre(ruta)?;
    if !carpeta.eq_ignore_ascii_case(CARPETA_DE_MARCADORES) {
        return None;
    }
    let (marcador, de_tanda) = TODOS_LOS_MARCADORES.into_iter().find(|(marcador, de_tanda)| nombre_del_marcador(*marcador, *de_tanda) == nombre)?;
    Some(pista_del_marcador(marcador, de_tanda).archivo().to_path_buf())
}

/// Ultima carpeta y nombre de archivo de una ruta, separada con / o con \
/// (una lista guardada en Windows puede abrirse en Linux y al reves).
pub(super) fn carpeta_y_nombre(ruta: &Path) -> Option<(String, String)> {
    let texto = ruta.to_string_lossy();
    let mut partes = texto.rsplit(['/', '\\']).filter(|parte| !parte.is_empty());
    let nombre = partes.next()?.to_string();
    let carpeta = partes.next()?.to_string();
    Some((carpeta, nombre))
}

/// El marcador al que apunta el archivo, si es uno.
pub(super) fn marcador_de(archivo: &Path) -> Option<MarcadorDeBloque> {
    // Descarte rapido por la extension: se pregunta por cada fila.
    if archivo.extension().is_none_or(|extension| extension != "marca") {
        return None;
    }
    let pista = Pista::new(archivo);
    TODOS_LOS_MARCADORES.into_iter().find(|(marcador, de_tanda)| *pista_del_marcador(*marcador, *de_tanda) == pista).map(|(marcador, _)| marcador)
}

pub(super) fn es_marcador(archivo: &Path) -> bool {
    marcador_de(archivo).is_some()
}

/// Si es el inicio o el fin de una tanda encolada por la pauta.
pub(super) fn es_marcador_de_tanda(archivo: &Path) -> bool {
    if archivo.extension().is_none_or(|extension| extension != "marca") {
        return false;
    }
    let pista = Pista::new(archivo);
    [MarcadorDeBloque::Inicio, MarcadorDeBloque::Fin].into_iter().any(|marcador| *pista_del_marcador(marcador, true) == pista)
}

/// Titulo de la fila de un marcador: de bloque fijo o de tanda.
pub(super) fn titulo_de_la_fila_del_marcador(archivo: &Path, marcador: MarcadorDeBloque) -> String {
    match (marcador, es_marcador_de_tanda(archivo)) {
        (MarcadorDeBloque::Inicio, true) => tr!("Inicio de tanda"),
        (MarcadorDeBloque::Fin, true) => tr!("Fin de tanda"),
        _ => titulo_del_marcador(marcador),
    }
}

/// Lo que se ve en la columna Artista de un marcador.
pub(super) fn ayuda_de_la_fila_del_marcador(archivo: &Path) -> String {
    if es_marcador_de_tanda(archivo) {
        tr!("Tanda de la pauta: no se guarda con la lista y se quita al salir del aire")
    } else {
        ayuda_del_marcador()
    }
}

/// Crea el archivo del marcador si falta (la lista solo recupera pistas
/// cuyo archivo existe).
fn asegurar_archivo(marcador: MarcadorDeBloque, de_tanda: bool) -> Result<PathBuf, String> {
    let archivo = pista_del_marcador(marcador, de_tanda).archivo().to_path_buf();
    if !archivo.is_file() {
        if let Some(carpeta) = archivo.parent() {
            std::fs::create_dir_all(carpeta).map_err(|error| tr!("No se pudo crear {}: {error}", carpeta.display(), error = error))?;
        }
        std::fs::write(&archivo, CONTENIDO).map_err(|error| tr!("No se pudo crear {}: {error}", archivo.display(), error = error))?;
    }
    Ok(archivo)
}

impl Controlador {
    /// Inserta un marcador en la posicion indicada (desde 0) o, con None, en
    /// el punto de insercion (despues de la seleccionada).
    pub fn insertar_marcador(&mut self, marcador: MarcadorDeBloque, posicion: Option<usize>) -> Result<String, String> {
        let archivo = asegurar_archivo(marcador, false)?;
        let posicion = posicion.unwrap_or_else(|| self.punto_de_insercion()).min(self.lista.tamano());
        self.insertar_pistas(vec![archivo], Some(posicion), true);
        let mensaje = tr!("{} en la posición {}: Mezclar y BPM no cambian lo que queda entre el inicio y el fin", titulo_del_marcador(marcador), posicion + 1);
        self.mostrar_estado(&mensaje);
        Ok(mensaje)
    }

    /// Encierra entre un inicio y un fin las pistas de `desde` a `hasta`
    /// (desde 0, inclusive).
    pub fn fijar_bloque(&mut self, desde: usize, hasta: usize) -> Result<String, String> {
        let tamano = self.lista.tamano();
        if desde > hasta || hasta >= tamano {
            return Err(tr!("Indique un tramo de la lista: desde y hasta entre 1 y {tamano}, desde no mayor que hasta.", tamano = tamano));
        }
        let (inicio, fin) = (asegurar_archivo(MarcadorDeBloque::Inicio, false)?, asegurar_archivo(MarcadorDeBloque::Fin, false)?);
        // Primero el fin, para que no se corra la posicion del inicio.
        self.insertar_pistas(vec![fin], Some(hasta + 1), true);
        self.insertar_pistas(vec![inicio], Some(desde), true);
        let mensaje = tr!("Bloque fijo de {} pista(s), de la posición {} a la {}: Mezclar y BPM no lo cambian", hasta - desde + 1, desde + 2, hasta + 2);
        self.mostrar_estado(&mensaje);
        Ok(mensaje)
    }

    /// Encierra entre un inicio y un fin de tanda los avisos que encolo la
    /// pauta, de `desde` a `hasta` (desde 0, inclusive).
    pub(super) fn encerrar_tanda(&mut self, desde: usize, hasta: usize) -> Result<(), String> {
        if desde > hasta || hasta >= self.lista.tamano() {
            return Err(tr!("Tramo de la tanda fuera de la lista").into());
        }
        let (inicio, fin) = (asegurar_archivo(MarcadorDeBloque::Inicio, true)?, asegurar_archivo(MarcadorDeBloque::Fin, true)?);
        self.insertar_pistas(vec![fin], Some(hasta + 1), true);
        self.insertar_pistas(vec![inicio], Some(desde), true);
        Ok(())
    }

    /// Las tandas encoladas por la pauta que estan en la lista: cada una de
    /// su inicio a su fin (inclusive).
    pub(super) fn bloques_de_tanda(&self) -> Vec<(usize, usize)> {
        let marcadores = self.marcadores_de_la_lista();
        self.lista
            .pistas()
            .iter()
            .enumerate()
            .filter(|(indice, pista)| marcadores[*indice] == Some(MarcadorDeBloque::Inicio) && es_marcador_de_tanda(pista.archivo()))
            .filter_map(|(indice, _)| bloque_de(&marcadores, indice))
            .collect()
    }

    /// Para cada posicion de la lista, si es parte de una tanda encolada.
    pub fn posiciones_en_tandas(&self) -> Vec<bool> {
        let mut en_tanda = vec![false; self.lista.tamano()];
        for (desde, hasta) in self.bloques_de_tanda() {
            for posicion in desde..=hasta {
                en_tanda[posicion] = true;
            }
        }
        en_tanda
    }

    /// Encierra la seleccion (de la primera a la ultima seleccionada) en un
    /// bloque fijo.
    pub fn fijar_seleccion_como_bloque(&mut self) -> Result<String, String> {
        let (Some(&desde), Some(&hasta)) = (self.seleccion.first(), self.seleccion.last()) else {
            return Err(tr!("Seleccione las pistas que forman el bloque fijo.").into());
        };
        self.fijar_bloque(desde, hasta)
    }

    /// Al recuperar o cargar una lista con marcadores: crea sus archivos si
    /// faltan, para que no se pierdan.
    pub(super) fn preparar_lista_con_marcadores(&self, rutas: &[PathBuf]) {
        for (marcador, de_tanda) in TODOS_LOS_MARCADORES {
            let pista = pista_del_marcador(marcador, de_tanda);
            if rutas.iter().any(|ruta| Pista::new(ruta) == *pista) {
                if let Err(error) = asegurar_archivo(marcador, de_tanda) {
                    log::warn!("{error}");
                }
            }
        }
    }

    pub(super) fn marcadores_de_la_lista(&self) -> Vec<Option<MarcadorDeBloque>> {
        self.lista.pistas().iter().map(|pista| marcador_de(pista.archivo())).collect()
    }

    /// Para cada posicion de la lista, si esta en un bloque fijo.
    pub(super) fn posiciones_en_bloques_fijos(&self) -> Vec<bool> {
        posiciones_fijas(&self.marcadores_de_la_lista())
    }

    /// Si la fila es un marcador, selecciona su bloque completo (con los dos
    /// marcadores) y devuelve true; si no, no hace nada.
    pub(super) fn seleccionar_bloque(&mut self, indice: usize) -> bool {
        if self.lista.pista_en(indice).is_none_or(|pista| !es_marcador(pista.archivo())) {
            return false;
        }
        let Some((desde, hasta)) = bloque_de(&self.marcadores_de_la_lista(), indice) else {
            return false;
        };
        self.seleccion = (desde..=hasta).collect();
        self.ancla_de_seleccion = Some(indice);
        self.refrescar_filas();
        let temas = self.temas_entre(desde, hasta);
        self.mostrar_estado(&format!(
            "Bloque fijo seleccionado: {temas} tema(s), de la posición {} a la {}. Quitar saca primero los marcadores; \
             pulsandolo otra vez se quitan los temas",
            desde + 1,
            hasta + 1
        ));
        true
    }

    /// Si encolar esa fila como siguiente la saca de un bloque fijo, el aviso
    /// para confirmarlo. No la saca si la que suena esta en el mismo bloque:
    /// entonces queda dentro, justo despues de ella.
    pub fn aviso_de_salida_de_bloque(&self, indice: usize) -> Option<String> {
        let pista = self.lista.pista_en(indice).filter(|pista| !es_marcador(pista.archivo()))?;
        // La que suena no se encola: lo informa encolar_como_siguiente.
        if self.lista.indice_actual() == Some(indice) {
            return None;
        }
        let marcadores = self.marcadores_de_la_lista();
        let (desde, hasta) = bloque_de(&marcadores, indice)?;
        let actual = self.lista.indice_actual();
        let suena_en_el_bloque = actual.is_some_and(|actual| {
            marcadores.get(actual).is_some_and(Option::is_none) && bloque_de(&marcadores, actual) == Some((desde, hasta))
        });
        if suena_en_el_bloque {
            return None;
        }
        let quedan = self.temas_entre(desde, hasta) - 1;
        Some(format!(
            "{} está dentro del bloque fijo de la posición {} a la {}.\n\n\
             Al encolarlo como siguiente sale del bloque: Mezclar y BPM ya no lo dejan fijo y el bloque queda con \
             {quedan} tema(s).\n\n¿Encolarlo igual?",
            super::etiqueta(&self.lista, pista),
            desde + 1,
            hasta + 1
        ))
    }

    /// Cuantos temas (filas que no son marcadores) hay entre esas posiciones.
    fn temas_entre(&self, desde: usize, hasta: usize) -> usize {
        (desde..=hasta)
            .filter(|&posicion| self.lista.pista_en(posicion).is_some_and(|pista| !es_marcador(pista.archivo())))
            .count()
    }

    /// Si entre las posiciones a quitar hay marcadores y temas, quita solo
    /// los marcadores (deshace el bloque) y deja seleccionados los temas,
    /// para que un segundo Quitar los saque. Devuelve true si lo hizo.
    pub(super) fn quitar_solo_los_marcadores(&mut self, posiciones: &[usize]) -> bool {
        let es_marca = |posicion: &usize| self.lista.pista_en(*posicion).is_some_and(|pista| es_marcador(pista.archivo()));
        let (marcadores, temas): (Vec<usize>, Vec<usize>) = posiciones.iter().copied().partition(es_marca);
        if marcadores.is_empty() || temas.is_empty() {
            return false;
        }
        self.quitar_posiciones(&marcadores);
        // Cada tema baja tantos lugares como marcadores habia antes que el.
        let corrida = |posicion: usize| posicion - marcadores.iter().filter(|&&marcador| marcador < posicion).count();
        self.seleccion = temas.iter().copied().map(corrida).collect();
        self.ancla_de_seleccion = self.seleccion.last().copied();
        self.refrescar_filas();
        self.mostrar_estado(&format!(
            "Se quitaron {} marcador(es) de bloque fijo; los {} tema(s) siguen en la lista y seleccionados: \
             pulse Quitar otra vez para quitarlos",
            marcadores.len(),
            temas.len()
        ));
        true
    }

    /// Las posiciones que se pueden reordenar (las que no estan en un bloque
    /// fijo) y cuantos temas quedaron afuera (sin contar los marcadores).
    pub(super) fn sin_bloques_fijos(&self, posiciones: &[usize]) -> (Vec<usize>, usize) {
        let fijas = self.posiciones_en_bloques_fijos();
        let fija = |posicion: usize| fijas.get(posicion).copied().unwrap_or(false);
        let libres: Vec<usize> = posiciones.iter().copied().filter(|&posicion| !fija(posicion)).collect();
        let temas_fijos = posiciones
            .iter()
            .filter(|&&posicion| fija(posicion))
            .filter(|&&posicion| self.lista.pista_en(posicion).is_some_and(|pista| !es_marcador(pista.archivo())))
            .count();
        (libres, temas_fijos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_marcadores_se_reconocen_por_su_archivo() {
        let inicio = pista_del_marcador(MarcadorDeBloque::Inicio, false).archivo().to_path_buf();
        let fin = pista_del_marcador(MarcadorDeBloque::Fin, false).archivo().to_path_buf();
        assert_eq!(marcador_de(&inicio), Some(MarcadorDeBloque::Inicio));
        assert_eq!(marcador_de(&fin), Some(MarcadorDeBloque::Fin));
        assert!(!es_marcador_de_tanda(&inicio));
        // Los de tanda son marcadores de bloque como los otros, y se distinguen.
        let inicio_de_tanda = pista_del_marcador(MarcadorDeBloque::Inicio, true).archivo().to_path_buf();
        let fin_de_tanda = pista_del_marcador(MarcadorDeBloque::Fin, true).archivo().to_path_buf();
        assert_eq!(marcador_de(&inicio_de_tanda), Some(MarcadorDeBloque::Inicio));
        assert_eq!(marcador_de(&fin_de_tanda), Some(MarcadorDeBloque::Fin));
        assert!(es_marcador_de_tanda(&inicio_de_tanda) && es_marcador_de_tanda(&fin_de_tanda));
        assert!(!es_marcador_de_tanda(&PathBuf::from("D:/musica/tema.mp3")));
        assert_eq!(marcador_de(&PathBuf::from("D:/musica/Inicio de bloque fijo.marca")), None);
        assert_eq!(marcador_de(&PathBuf::from("D:/musica/tema.mp3")), None);
    }

    #[test]
    fn un_marcador_de_otra_carpeta_de_datos_pasa_a_la_de_este_equipo() {
        let inicio = pista_del_marcador(MarcadorDeBloque::Inicio, false).archivo().to_path_buf();
        let fin = pista_del_marcador(MarcadorDeBloque::Fin, false).archivo().to_path_buf();
        let de_tanda = PathBuf::from("/home/radio/.mcp-raptor-player/marcadores/Inicio de tanda.marca");
        assert_eq!(marcador_en_esta_carpeta(&de_tanda), Some(pista_del_marcador(MarcadorDeBloque::Inicio, true).archivo().to_path_buf()));
        let de_windows = PathBuf::from(r"C:\Users\otro\.mcp-raptor-player\marcadores\Inicio de bloque fijo.marca");
        let de_linux = PathBuf::from("/home/radio/.mcp-raptor-player/marcadores/Fin de bloque fijo.marca");
        assert_eq!(marcador_en_esta_carpeta(&de_windows), Some(inicio.clone()));
        assert_eq!(marcador_en_esta_carpeta(&de_linux), Some(fin));
        assert_eq!(marcador_en_esta_carpeta(&inicio), Some(inicio));
        // Solo con la carpeta y el nombre exactos de un marcador.
        assert_eq!(marcador_en_esta_carpeta(&PathBuf::from("D:/musica/Inicio de bloque fijo.marca")), None);
        assert_eq!(marcador_en_esta_carpeta(&PathBuf::from("D:/marcadores/tema.mp3")), None);
        assert_eq!(marcador_en_esta_carpeta(&PathBuf::from("tema.mp3")), None);
    }
}
