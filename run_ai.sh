#!/bin/bash

# Cargar variables de entorno desde el .env
if [ -f .env ]; then
  export $(grep -v '^#' .env | xargs)
else
  echo "⚠️  Archivo .env no encontrado en la raíz del proyecto"
  exit 1
fi

# Ejecutar el binario auxiliar dentro del crate ai_client
cargo run -p ai_client --bin probar_gemini
