#!/bin/bash

# Verifica si cargo está instalado
if ! command -v cargo &> /dev/null; then
    echo "Error: cargo no está instalado"
    exit 1
fi

BIN="redis_node"
CONFIG_DIR="redis-node/config"
NODOS=9

# Levantar 9 instancias en paralelo
for i in $(seq 1 $NODOS); do
    CONFIG_PATH="$CONFIG_DIR/redis$i.conf"

    if [ ! -f "$CONFIG_PATH" ]; then
        echo "⚠️  Archivo de configuración no encontrado: $CONFIG_PATH"
        continue
    fi

    echo "Levantando nodo $i con config: $CONFIG_PATH"
    cargo run --bin $BIN -- "$CONFIG_PATH" &
done

wait
