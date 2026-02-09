#!/bin/bash

# Verifica si se pasó un número de nodo
if [ -z "$1" ]; then
    echo "Uso: $0 <número_de_nodo>"
    exit 1
fi

NODO_NUM="$1"
BIN="redis_node"
CONFIG_DIR="redis-node/config"
CONFIG_PATH="$CONFIG_DIR/redis${NODO_NUM}.conf"

# Verifica si cargo está instalado
if ! command -v cargo &> /dev/null; then
    echo "❌ Error: cargo no está instalado"
    exit 1
fi

# Verifica si el archivo de configuración existe
if [ ! -f "$CONFIG_PATH" ]; then
    echo "⚠️  Archivo de configuración no encontrado: $CONFIG_PATH"
    exit 1
fi

echo "🔄 Reincorporando nodo $NODO_NUM con config: $CONFIG_PATH"
cargo run --bin "$BIN" -- "$CONFIG_PATH" --reincorporado
