use cliente_ia::ClienteIA;
use ia_service::ServicioIa;
use std::sync::Arc;

fn main() {
    let cliente_ia = match ClienteIA::new(Some("AIzaSyB5jrDDkuUJtShLJ3xRjTaRJ_CdB0_Jdpo")) {
        Ok(cliente) => Arc::new(cliente),
        Err(e) => {
            eprintln!("Error al inicializar ClienteIA: {}", e);
            return;
        }
    };

    let servicio: ServicioIa = ServicioIa::new(cliente_ia);
    servicio.iniciar();
}
