mod gestor_documentos;
mod servicio_control_persistencia;
use servicio_control_persistencia::ServicioControlPersistencia;

fn main() {
    let servicio: ServicioControlPersistencia = ServicioControlPersistencia::new();
    servicio.iniciar();
}
