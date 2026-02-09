#!/bin/bash

# Rango de puertos
INICIO=7878
FIN=7886

echo "🔍 Buscando procesos en puertos $INICIO a $FIN..."

for PUERTO in $(seq $INICIO $FIN); do
    PIDS=$(sudo lsof -t -i :"$PUERTO")

    if [ -n "$PIDS" ]; then
        echo "⚠️  Terminando procesos en puerto $PUERTO (PIDs: $PIDS)..."
        echo "$PIDS" | xargs sudo kill -9
    else
        echo "✅ Puerto $PUERTO libre."
    fi
done

echo "🧹 Limpieza terminada."
