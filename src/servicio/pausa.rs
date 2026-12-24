//! Pausa de una fuente de internet que no responde: despues de una falla no
//! se la vuelve a consultar por un rato, para no esperar su tiempo maximo con
//! cada tema de una lista larga.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

pub(super) struct PausaDeFuente {
    duracion: Duration,
    hasta: Mutex<Option<Instant>>,
}

impl PausaDeFuente {
    pub(super) const fn nueva(duracion: Duration) -> Self {
        Self { duracion, hasta: Mutex::new(None) }
    }

    pub(super) fn activa(&self) -> bool {
        self.activa_en(Instant::now())
    }

    pub(super) fn iniciar(&self) {
        self.iniciar_en(Instant::now());
    }

    /// Vuelve a consultar la fuente ya mismo.
    pub(super) fn quitar(&self) {
        *self.hasta.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn activa_en(&self, ahora: Instant) -> bool {
        self.hasta.lock().unwrap_or_else(PoisonError::into_inner).is_some_and(|hasta| ahora < hasta)
    }

    fn iniciar_en(&self, ahora: Instant) {
        *self.hasta.lock().unwrap_or_else(PoisonError::into_inner) = Some(ahora + self.duracion);
    }
}

/// Si el error dice que el servicio esta caido o saturado (no contesta a
/// tiempo, 429 o 5xx). Sin conexion a internet la consulta falla enseguida y
/// no hace falta pausar nada.
pub(super) fn servicio_caido(error: &ureq::Error) -> bool {
    matches!(error, ureq::Error::Timeout(_) | ureq::Error::StatusCode(429 | 500..=599))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_pausa_vence_sola_y_se_puede_quitar() {
        let pausa = PausaDeFuente::nueva(Duration::from_secs(300));
        let ahora = Instant::now();
        assert!(!pausa.activa_en(ahora));
        pausa.iniciar_en(ahora);
        assert!(pausa.activa_en(ahora + Duration::from_secs(299)));
        assert!(!pausa.activa_en(ahora + Duration::from_secs(300)));
        pausa.quitar();
        assert!(!pausa.activa_en(ahora));
    }

    #[test]
    fn solo_pausa_si_el_servicio_esta_caido() {
        for estado in [429, 500, 503, 504] {
            assert!(servicio_caido(&ureq::Error::StatusCode(estado)), "{estado}");
        }
        for estado in [400, 401, 404] {
            assert!(!servicio_caido(&ureq::Error::StatusCode(estado)), "{estado}");
        }
        assert!(!servicio_caido(&ureq::Error::HostNotFound));
    }
}
