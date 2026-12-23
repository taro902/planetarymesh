# Guía de Usuario de PlanetaryMesh

## Propósito y Descripción General

PlanetaryMesh es un entorno de ejecución distribuido tolerante a fallos bizantinos y sin instalación que opera directamente dentro de navegadores web convencionales. Combina WebGPU, WebAssembly, WebRTC, WebTransport y Origin Private File System (OPFS) para ejecutar cargas numéricas y de inferencia neuronal verificables sin depender de nubes centralizadas ni confiar en nodos remotos.

El proyecto no incluye rastreadores ni cookies de perfilado y se publica bajo autoría estrictamente anónima por Anonymous Author (Independent Systems Contributor).

## Requisitos del Navegador

- Un navegador actualizado basado en Chromium (Chrome, Edge, Brave), Firefox o Safari con soporte para WebGPU, WebAssembly SIMD y Atomics, SharedArrayBuffer bajo aislamiento de origen cruzado (cabeceras COOP/COEP/CORP) y OPFS.
- Conexión doméstica o móvil estándar (fibra, cable, Wi-Fi o 5G) sin necesidad de abrir puertos en el enrutador.

## Inicio Rápido sin Instalación

1. Abra la aplicación web de PlanetaryMesh mediante HTTPS en un contexto aislado de origen cruzado.
2. En los primeros 20,0 milisegundos, el entorno realiza una calibración automática de 5 épocas para medir la granularidad del temporizador, el ancho de banda de memoria y la capacidad de cómputo WebGPU.
3. Tras unirse a la red entre pares, el navegador recibe microtareas verificadas ajustadas a su perfil calibrado y a los límites de seguridad configurados localmente.
4. En modo trabajador sin interfaz el coste visual es de 0 bytes. La cabina científica WebGPU se carga de forma diferida solo cuando se solicita.

## Uso de la Cabina Científica WebGPU

La cabina científica se carga bajo un techo de 48 KiB en Brotli-11, emplea exactamente 300 microsegundos de GPU por fotograma (1,80 por ciento a 60 Hz) y baja a 0 microsegundos cuando la pestaña queda oculta.

- Teclas 1 a 5: alternan entre las cinco lentes de instrumentación (Resumen del Clúster, Quórum DAG-BFT y FROST, Sparse MoE de 64 expertos y tubería sin burbujas, MPC-RSS e IVC recursivo, y Almacenamiento OPFS con VRAM).
- Tecla P: transiciona suavemente entre Globo 3D y proyección plana Equal-Earth 2D.
- Tecla R: restablece la órbita y el zoom de la cámara.
- Barra espaciadora: pausa o reanuda al instante todo el cómputo local.
- Selector de idioma superior: cambia en vivo entre indonesio, inglés, chino simplificado, japonés, español y alemán.

## Controles Locales de Seguridad del Dispositivo

El panel derecho ofrece límites locales estrictos aplicados en tiempo real sobre su equipo:

- Límite de VRAM GPU (128 MiB a 4.096 MiB, predeterminado 512 MiB): tope estricto en el asignador TLSF de memoria gráfica.
- Límite Térmico y de Ciclo de Trabajo (20 por ciento a 85 por ciento, predeterminado 60 por ciento): regula la carga para evitar sobrecalentamiento en portátiles y teléfonos.
- Límite de Ancho de Banda (1 Mbps a 100 Mbps, predeterminado 15 Mbps): acota el tráfico WebRTC y WebTransport.
- Cuota de Disco OPFS (64 MiB a 2.048 MiB, predeterminado 256 MiB): limita el espacio ocupado por fragmentos LRC(8,4,2).
- Botón de Pausa: detiene el cómputo GPU local al 0 por ciento de forma inmediata sin cerrar la pestaña.

## Privacidad e Integridad Criptográfica

- La inferencia confidencial protege las entradas del usuario y los pesos del modelo mediante compartición de secretos replicada entre 3 partes (RSS) con autenticación activa SPDZ, evitando fugas ante el compromiso de cualquier navegador individual.
- Cada resultado devuelto se verifica algebraicamente; cualquier alteración provoca el rechazo inmediato y la penalización de reputación a cero.
- La operación anónima prohíbe cuentas obligatorias, telemetría comercial o identificadores personales.

## Solución de Problemas

- WebGPU no disponible: actualice el navegador y active la aceleración por hardware. La cabina continúa mostrando las lecturas numéricas del SharedArrayBuffer en modo texto.
- SharedArrayBuffer bloqueado: compruebe que el servidor envía las cabeceras Cross-Origin-Opener-Policy same-origin y Cross-Origin-Embedder-Policy require-corp.
- Crecimiento inicial de reputación: un nodo nuevo parte de 0,05 y supera el umbral de confianza de 0,70 tras 77 épocas honestas (6,42 horas).
- Limpieza automática de OPFS en Safari: si el navegador elimina páginas almacenadas, la reparación local LRC(8,4,2) reconstruye automáticamente los fragmentos perdidos desde pares vecinos.