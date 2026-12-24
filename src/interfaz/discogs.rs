//! Token personal de Discogs (menu Ventana): se verifica en un hilo y recien
//! entonces se guarda en las preferencias.

use slint::{CloseRequestResponse, ComponentHandle};

use super::{Controlador, abrir_enlace, con_controlador};
use crate::ConexionConDiscogs;
use crate::servicio::{PAGINA_DEL_TOKEN, verificar_token_de_discogs};

pub(super) fn nueva_ventana() -> Result<ConexionConDiscogs, String> {
    let ventana = ConexionConDiscogs::new().map_err(|error| tr!("No se pudo crear la ventana de Discogs: {error}", error = error))?;
    ventana.on_guardar(|| con_controlador(Controlador::verificar_token_de_discogs));
    ventana.on_quitar(|| con_controlador(Controlador::quitar_token_de_discogs));
    ventana.on_abrir_pagina(|| {
        if let Err(error) = abrir_enlace(PAGINA_DEL_TOKEN) {
            log::warn!("No se pudo abrir el navegador en {PAGINA_DEL_TOKEN}: {error}");
        }
    });
    ventana.on_cerrar(|| con_controlador(Controlador::cerrar_ventana_de_discogs));
    ventana.window().on_close_requested(|| {
        con_controlador(|c| c.ventana_de_discogs.set_token("".into()));
        CloseRequestResponse::HideWindow
    });
    Ok(ventana)
}

impl Controlador {
    pub(super) fn abrir_ventana_de_discogs(&mut self) {
        let ventana = self.ventana_de_discogs.clone_strong();
        if !ventana.get_verificando() {
            self.mostrar_si_hay_token_de_discogs();
        }
        if let Err(error) = self.mostrar_sobre_la_principal(ventana.window(), || ventana.show()) {
            self.mostrar_estado(&error);
            return;
        }
        ventana.invoke_enfocar();
    }

    fn mostrar_si_hay_token_de_discogs(&self) {
        let hay = self.repositorio_de_preferencias.token_de_discogs().is_some();
        self.ventana_de_discogs.set_hay_token(hay);
        let resumen = if hay { tr!("Hay un token guardado: Discogs está en uso.") } else { tr!("Sin token: Discogs no se consulta.") };
        self.ventana_de_discogs.set_resumen(resumen.into());
    }

    fn verificar_token_de_discogs(&mut self) {
        let ventana = &self.ventana_de_discogs;
        let token = ventana.get_token().trim().to_string();
        if token.is_empty() || ventana.get_verificando() {
            return;
        }
        ventana.set_verificando(true);
        ventana.set_resumen(tr!("Verificando...").into());
        let lanzado = std::thread::Builder::new().name("token-de-discogs".into()).spawn(move || {
            let resultado = verificar_token_de_discogs(&token);
            let _ = slint::invoke_from_event_loop(move || con_controlador(|c| c.recibir_token_de_discogs(token, resultado)));
        });
        if let Err(error) = lanzado {
            ventana.set_verificando(false);
            ventana.set_resumen(tr!("No se pudo consultar Discogs: {error}", error = error).into());
        }
    }

    fn recibir_token_de_discogs(&mut self, token: String, resultado: Result<String, String>) {
        self.ventana_de_discogs.set_verificando(false);
        match resultado {
            Ok(usuario) => {
                self.repositorio_de_preferencias.guardar_token_de_discogs(Some(token));
                self.ventana_de_discogs.set_token("".into());
                self.ventana_de_discogs.set_hay_token(true);
                self.ventana_de_discogs.set_resumen(tr!("Token válido y guardado (usuario {usuario}).", usuario = usuario).into());
            }
            Err(error) => self.ventana_de_discogs.set_resumen(tr!("No se guardó. {error}", error = error).into()),
        }
    }

    fn quitar_token_de_discogs(&mut self) {
        self.repositorio_de_preferencias.guardar_token_de_discogs(None);
        self.mostrar_si_hay_token_de_discogs();
    }

    fn cerrar_ventana_de_discogs(&mut self) {
        self.ventana_de_discogs.set_token("".into());
        let _ = self.ventana_de_discogs.hide();
    }
}
