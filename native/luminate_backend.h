#ifndef LUMINATE_BACKEND_H
#define LUMINATE_BACKEND_H

#include <stdint.h>
#include <stdbool.h>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#endif

#ifdef __cplusplus
extern "C" {
#endif

// 2D Vertex structure (24 bytes, 4-byte alignment).
// Binary-compatible with Luminate GpuVertex and ImGui ImDrawVert.
#pragma pack(push, 4)
typedef struct LuminateVertex {
    float pos[2];    // Screen coordinates (X, Y)
    float uv[2];     // Texture coordinates (U, V)
    uint32_t col;    // RGBA color (0xAABBGGRR)
} LuminateVertex;
#pragma pack(pop)

// Draw command for batched GPU execution
typedef struct LuminateDrawCmd {
    uint32_t elem_count;     // Number of indices to draw
    uint32_t idx_offset;      // Offset into index buffer
    uint32_t vtx_offset;      // Offset into vertex buffer
    float clip_rect[4];       // Scissor clipping rectangle: [x, y, width, height]
    uint64_t texture_id;      // Texture handle (0 = white/solid, 1 = font atlas, etc.)
} LuminateDrawCmd;

// High-level frame draw data passed from Rust
typedef struct LuminateDrawData {
    const LuminateVertex* vtx_buffer;
    uint32_t vtx_count;
    const uint32_t* idx_buffer;
    uint32_t idx_count;
    const LuminateDrawCmd* cmd_buffer;
    uint32_t cmd_count;
    float display_size[2];    // [width, height] of the render surface
} LuminateDrawData;

#ifdef __cplusplus
}
#endif

#endif // LUMINATE_BACKEND_H
