//! Dialogos del sistema (preguntas, avisos y elegir archivos o carpetas) que
//! no frenan el programa.
//!
//! Un dialogo modal comun corre su propio bucle de mensajes dentro del de la
//! interfaz: mientras esta abierto no corre el ciclo del reproductor (el
//! paso a la pista siguiente, las mezclas, las tandas, el reloj) ni se
//! atiende el MCP, y la ventana no se redibuja. Si queda tapado por otra
//! ventana, el programa parece colgado. Por eso todos se muestran con la
//! version asincronica de rfd, que en Windows y en Linux (GTK) los abre en
//! otro hilo, y la interfaz espera la respuesta sin dejar de funcionar.

use std::future::Future;

/// Corre en el hilo de la interfaz un flujo que espera dialogos, sin frenar
/// el bucle de eventos.
pub(super) fn sin_bloquear(flujo: impl Future<Output = ()> + 'static) {
    if let Err(error) = slint::spawn_local(flujo) {
        log::error!("No se pudo mostrar un dialogo: {error}");
    }
}

/// Las rutas que eligio el usuario en un dialogo de archivos.
pub(super) fn rutas(elegidos: Option<Vec<rfd::FileHandle>>) -> Option<Vec<std::path::PathBuf>> {
    elegidos.map(|elegidos| elegidos.into_iter().map(|elegido| elegido.path().to_path_buf()).collect())
}

/// La ruta que eligio el usuario en un dialogo de archivos o carpetas.
pub(super) fn ruta(elegido: Option<rfd::FileHandle>) -> Option<std::path::PathBuf> {
    elegido.map(|elegido| elegido.path().to_path_buf())
}

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    AnunciantesDeLaEmisora, BuscadorDelCatalogo, DialogoEnVentana, EditorDePista, MantenimientoDelCatalogo, OrdenesDePublicidad,
    PautaDeTandas, VentanaPrincipal,
};

/// Ventanas que muestran sus preguntas y avisos en una tarjeta propia (la
/// `TarjetaDeDialogo` de Slint), en lugar de un dialogo del sistema.
pub(super) trait ConDialogo: ComponentHandle + 'static {
    fn dialogo(&self) -> DialogoEnVentana<'_>;
}

macro_rules! con_dialogo {
    ($($ventana:ty),* $(,)?) => {
        $(impl ConDialogo for $ventana {
            fn dialogo(&self) -> DialogoEnVentana<'_> {
                self.global::<DialogoEnVentana>()
            }
        })*
    };
}

con_dialogo!(
    VentanaPrincipal,
    EditorDePista,
    BuscadorDelCatalogo,
    MantenimientoDelCatalogo,
    OrdenesDePublicidad,
    PautaDeTandas,
    AnunciantesDeLaEmisora,
);

/// Que tan importante es: cambia el color del borde de la tarjeta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Nivel {
    Informacion,
    Advertencia,
    Error,
}

/// Los botones que ofrece la pregunta (el primero es el principal).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Botones {
    Aceptar,
    AceptarCancelar,
    SiNo,
    SiNoCancelar,
}

/// Lo que respondio el usuario. Aceptar cuenta como `Si`; Escape, como el
/// boton que no hace nada (No en Si/No, Cancelar en los demas).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Respuesta {
    Si,
    No,
    Cancelar,
}

impl Botones {
    fn textos(self) -> Vec<String> {
        match self {
            Botones::Aceptar => vec![tr!("Aceptar")],
            Botones::AceptarCancelar => vec![tr!("Aceptar"), tr!("Cancelar")],
            Botones::SiNo => vec![tr!("Sí"), tr!("No")],
            Botones::SiNoCancelar => vec![tr!("Sí"), tr!("No"), tr!("Cancelar")],
        }
    }

    /// La respuesta segun el boton elegido (-1: Escape).
    fn respuesta(self, boton: i32) -> Respuesta {
        match (self, boton) {
            (_, 0) => Respuesta::Si,
            (Botones::Aceptar, _) => Respuesta::Si,
            (Botones::SiNo, _) => Respuesta::No,
            (Botones::SiNoCancelar, 1) => Respuesta::No,
            _ => Respuesta::Cancelar,
        }
    }
}

/// Una pregunta o aviso para mostrar en la tarjeta de una ventana.
pub(super) struct Pregunta<V: ConDialogo> {
    ventana: slint::Weak<V>,
    nivel: Nivel,
    titulo: String,
    texto: String,
    botones: Botones,
}

impl<V: ConDialogo> Pregunta<V> {
    pub(super) fn new(ventana: &slint::Weak<V>, nivel: Nivel, titulo: impl AsRef<str>, texto: impl AsRef<str>, botones: Botones) -> Self {
        Self { ventana: ventana.clone(), nivel, titulo: titulo.as_ref().to_string(), texto: texto.as_ref().to_string(), botones }
    }

    /// Muestra la tarjeta y espera la respuesta, sin frenar el programa. Si
    /// la ventana ya no existe, responde como Escape. Una pregunta que ya
    /// estaba abierta en la misma ventana se da por cancelada.
    pub(super) async fn show(self) -> Respuesta {
        let Some(ventana) = self.ventana.upgrade() else {
            return self.botones.respuesta(-1);
        };
        let espera = Rc::new(RefCell::new(Espera::default()));
        let dialogo = ventana.dialogo();
        if dialogo.get_abierto() {
            dialogo.invoke_respondido(-1);
        }
        let botones = self.botones;
        let para_la_respuesta = espera.clone();
        let debil = self.ventana.clone();
        dialogo.on_respondido(move |boton| {
            if let Some(ventana) = debil.upgrade() {
                ventana.dialogo().set_abierto(false);
            }
            let mut espera = para_la_respuesta.borrow_mut();
            espera.respuesta.get_or_insert(botones.respuesta(boton));
            if let Some(despertar) = espera.despertar.take() {
                despertar.wake();
            }
        });
        dialogo.set_titulo(self.titulo.into());
        dialogo.set_texto(self.texto.into());
        dialogo.set_nivel(match self.nivel {
            Nivel::Informacion => 0,
            Nivel::Advertencia => 1,
            Nivel::Error => 2,
        });
        let textos: Vec<SharedString> = botones.textos().into_iter().map(Into::into).collect();
        dialogo.set_botones(ModelRc::new(VecModel::from(textos)));
        dialogo.set_abierto(true);
        // La ventana pasa al frente, para que la pregunta se vea.
        let _ = ventana.show();
        drop(ventana);
        HastaResponder(espera).await
    }
}

#[derive(Default)]
struct Espera {
    respuesta: Option<Respuesta>,
    despertar: Option<Waker>,
}

/// Se completa cuando la tarjeta recibe la respuesta.
struct HastaResponder(Rc<RefCell<Espera>>);

impl Future for HastaResponder {
    type Output = Respuesta;

    fn poll(self: Pin<&mut Self>, contexto: &mut Context<'_>) -> Poll<Respuesta> {
        let mut espera = self.0.borrow_mut();
        match espera.respuesta {
            Some(respuesta) => Poll::Ready(respuesta),
            None => {
                espera.despertar = Some(contexto.waker().clone());
                Poll::Pending
            }
        }
    }
}
