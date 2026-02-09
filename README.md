# Taller de Programacion Rustlers

## Integrantes

Sebastian Olaran

Alejandro Binker

Avendaño Franz

Cristian Lin

## Como usar

### Docker

Para buildear las imagenes del nodo y los microservicios:

```bash
docker compose build
```

Para construir la network de contenedores:

```bash
docker compose up -d
```

Para detener la ejecucion de los contenedores:

```bash
docker compose stop
```

Para reanudar la ejecucion de los contenedores:

```bash
docker compose start
```

Para destruir la network de contenedores:

```bash
docker compose down
```

### Ejecucion sin Docker

Usá el comando `cargo run --bin redis_node -- redis-node/config/redis1.conf` donde redis-node... es el path a la ruta de config para ejecutar un nodo.

Usá el script `cluster-init.sh` para levantar el cluster con todos los nodos. Con el script `kill_puertos.sh` podés terminar los procesos.

Para ejecutar el cliente, `cargo run --bin front`

Para ejecutar el microservicio, `cargo run --bin control-persistence-service`

## Como testear

```bash
cargo test
```

# Informe

https://www.overleaf.com/project/684f3ea270b14c3bcace0366

# Consigna

https://taller-1-fiuba-rust.github.io/proyecto/25C1/proyecto.html
