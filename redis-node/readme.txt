Para usarlo, tenes que correr en la terminal
cargo run --bin redis-node
Y te tendria que imprimir "Servidor escuchando en el puerto 7878..."

Y si queres probarlo como cliente, podes abrir otra terminal y usar el comando nc (netcat) y poner
nc localhost 7878
(en este caso es 7878 porque asi lo puse el main.rs tcpListener)
Y si escribis algo te deberia devolver
"Hola cliente" de respuesta a lo que escribas