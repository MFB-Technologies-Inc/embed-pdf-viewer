# CU-C8 (2026-12-18): the job environment every CU-C8 script sources, copied to /tmp/cu-c8-env.sh in the container.
export PDF_RUNTIME_LIB_DIR=/workspaces/embed-pdf-viewer/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=/workspaces/embed-pdf-viewer/packages/engine/runtime/build/libpdfium/linux-arm64/lib
cd /workspaces/embed-pdf-viewer
