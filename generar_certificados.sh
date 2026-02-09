#!/usr/bin/env bash
set -euo pipefail

# ------------------------------------------------------------------
# Script para generar certificados TLS (CA + servidor)
# Uso: chmod +x generate_certs.sh && ./generate_certs.sh
# ------------------------------------------------------------------

OUT_DIR="shared/src/certs"
mkdir -p "${OUT_DIR}"

# Validez
DAYS_CA=3650     # 10 años
DAYS_CERT=365    # 1 año

echo "1) Generando par clave/CRT de la CA..."
openssl genrsa -out "${OUT_DIR}/ca.key" 4096
openssl req -x509 -new -nodes \
    -key "${OUT_DIR}/ca.key" \
    -sha256 \
    -days ${DAYS_CA} \
    -out "${OUT_DIR}/ca.pem" \
    -subj "/C=AR/ST=BuenosAires/L=BsAs/O=MiProyecto/OU=Dev/CN=MiCA"
echo "   → ca.key, ca.pem creados."

echo "2) Generando certificado de servidor con SAN para localhost y 127.0.0.1..."
openssl genrsa -out "${OUT_DIR}/server.key" 2048
openssl req -new \
    -key "${OUT_DIR}/server.key" \
    -out "${OUT_DIR}/server.csr" \
    -subj "/C=AR/ST=BsAs/L=BsAs/O=MiProyecto/OU=Microservice/CN=localhost"

# Firmamos el CSR incluyendo SAN (DNS:localhost, IP:127.0.0.1)
openssl x509 -req \
    -in "${OUT_DIR}/server.csr" \
    -CA "${OUT_DIR}/ca.pem" \
    -CAkey "${OUT_DIR}/ca.key" \
    -CAcreateserial \
    -out "${OUT_DIR}/server.crt" \
    -days ${DAYS_CERT} \
    -sha256 \
    -extfile <(printf "subjectAltName=DNS:localhost,IP:127.0.0.1")

# Limpiamos archivos temporales
rm -f "${OUT_DIR}/server.csr" "${OUT_DIR}/ca.srl"

echo "   → server.key, server.crt creados."
echo
echo "¡Listo! Certificados disponibles en: ${OUT_DIR}"
