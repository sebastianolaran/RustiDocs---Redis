use redis_node::iniciar_servidor;
use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("Uso: {} <ruta_config> [--reincorporado]", args[0]);
        return;
    }

    let ruta_archivo_config = &args[1];
    let modo_reincorporado = args.get(2).is_some_and(|arg| arg == "--reincorporado");

    match iniciar_servidor(ruta_archivo_config, modo_reincorporado) {
        Ok(()) => {}
        Err(e) => println!("Error al iniciar servidor: {e}"),
    }
}
