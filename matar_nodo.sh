#!/bin/bash

CONFIG="redis-node/config/redis.conf"
NODE_ID=$1

if [ -z "$NODE_ID" ]; then
    echo "❌ Debes pasar el ID del nodo. Ej: ./matar_node_port.sh 1"
    exit 1
fi

NODE_PORT=""
ENCONTRADO=0

while IFS= read -r line; do
    if [[ $line =~ \[node$NODE_ID\] ]]; then
        ENCONTRADO=1
        continue
    fi

    if [[ $line =~ ^\[node[0-9]+\] ]]; then
        ENCONTRADO=0
    fi

    if [[ $ENCONTRADO -eq 1 && $line =~ ^node_port= ]]; then
        NODE_PORT=${line#node_port=}
        break
    fi
done < "$CONFIG"

if [ -z "$NODE_PORT" ]; then
    echo "❌ No se encontró node_port para el nodo $NODE_ID"
    exit 1
fi

PIDS=$(sudo lsof -t -i :"$NODE_PORT")
if [ -n "$PIDS" ]; then
    echo "⚠️  Terminando proceso en node_port $NODE_PORT (PIDs: $PIDS)..."
    echo "$PIDS" | xargs sudo kill -9
    echo "✅ node_port $NODE_PORT terminado."
else
    echo "✅ node_port $NODE_PORT libre."
fi
