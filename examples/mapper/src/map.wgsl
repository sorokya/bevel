// The mapper's map view. Everything is computed in whole pixels of a 16 × 16 tile, so the
// map stays crisp pixel art at every zoom and scale.

struct Params {
    // Scroll x, y and tile size in device pixels; device pixels per logical pixel.
    view: vec4<f32>,
    // Map width and height in tiles; the hovered tile, or -1.
    map: vec4<f32>,
    // Time in seconds, grid on (1) or off (0), zoom.
    misc: vec4<f32>,
    colors: array<vec4<f32>, 6>,
    details: array<vec4<f32>, 6>,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var tiles: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the target.
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

fn hash(x: u32, y: u32) -> u32 {
    var h = x * 374761393u + y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return h ^ (h >> 16u);
}

const WATER: u32 = 0u;
const SAND: u32 = 1u;
const GRASS: u32 = 2u;
const FOREST: u32 = 3u;
const ROCK: u32 = 4u;
const ROAD: u32 = 5u;

// Whether the tile pixel (x, y) of tile `id` at tile (tx, ty) is a detail mark.
fn detail(id: u32, x: u32, y: u32, tx: u32, ty: u32) -> bool {
    switch id {
        case WATER: {
            // Short waves that drift a pixel at a time.
            let shift = u32(params.misc.x * 4.0);
            let row = (y + tx * 5u) % 8u == 3u;
            return row && (x + shift + ty * 3u) % 8u < 3u;
        }
        case SAND: {
            return hash(tx * 16u + x, ty * 16u + y) % 23u == 0u;
        }
        case GRASS: {
            // Three tufts: a pixel with one above it.
            let a = (x == 3u && (y == 4u || y == 5u));
            let b = (x == 10u && (y == 9u || y == 10u));
            let c = (x == 6u && (y == 12u || y == 13u));
            return (a || b || c) && hash(tx, ty) % 3u != 0u;
        }
        case FOREST: {
            // Two round trees.
            let d1 = (i32(x) - 5) * (i32(x) - 5) + (i32(y) - 5) * (i32(y) - 5);
            let d2 = (i32(x) - 11) * (i32(x) - 11) + (i32(y) - 11) * (i32(y) - 11);
            return (d1 <= 10 && d1 >= 5) || (d2 <= 10 && d2 >= 5);
        }
        case ROCK: {
            return (x + y + hash(tx, ty)) % 7u == 0u && hash(tx * 16u + x, ty) % 2u == 0u;
        }
        case ROAD: {
            // A dashed center line.
            return (y == 7u || y == 8u) && x % 8u < 4u;
        }
        default: {
            return false;
        }
    }
}

@fragment
fn fs_main(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let scale = params.view.w;
    let tile = params.view.z;
    let world = floor(position.xy) + params.view.xy;
    let cell = floor(world / tile);
    if cell.x < 0.0 || cell.y < 0.0 || cell.x >= params.map.x || cell.y >= params.map.y {
        // Outside the map: the application workspace color.
        return vec4<f32>(0.5019608, 0.5019608, 0.5019608, 1.0);
    }
    let id = u32(textureLoad(tiles, vec2<i32>(cell), 0).r * 255.0 + 0.5);
    // Device pixels inside the tile, and the 16 × 16 tile pixel they show.
    let inside = world - cell * tile;
    let pixel = vec2<u32>(floor(inside / (scale * params.misc.z)));
    let tx = u32(cell.x);
    let ty = u32(cell.y);
    var color = params.colors[id];
    if detail(id, pixel.x, pixel.y, tx, ty) {
        color = params.details[id];
    }
    // The grid: one logical pixel along each tile's top and left edges, darkened.
    if params.misc.y > 0.5 && (inside.x < scale || inside.y < scale) {
        color = vec4<f32>(color.rgb * 0.6, 1.0);
    }
    // The hovered tile: a white ring inside a black one, one logical pixel each.
    if cell.x == params.map.z && cell.y == params.map.w {
        let edge = min(min(inside.x, inside.y), min(tile - 1.0 - inside.x, tile - 1.0 - inside.y));
        if edge < scale {
            color = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        } else if edge < 2.0 * scale {
            color = vec4<f32>(1.0, 1.0, 1.0, 1.0);
        }
    }
    return color;
}
