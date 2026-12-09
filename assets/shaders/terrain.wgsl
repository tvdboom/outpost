#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct Surface {
    tint: vec4<f32>,
    field_half: f32,
    land_half: f32,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> surface: Surface;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var field: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var field_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var wilderness: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var wilderness_sampler: sampler;

fn hash(cell: vec2<f32>) -> f32 {
    let value = fract(cell.xyx * 0.1031);
    let mixed = value + dot(value, value.yzx + 33.33);
    return fract((mixed.x + mixed.y) * mixed.z);
}

fn noise(position: vec2<f32>) -> f32 {
    let cell = floor(position);
    let fraction = fract(position);
    let weight = fraction * fraction * (3.0 - 2.0 * fraction);
    let low = mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), weight.x);
    let high = mix(hash(cell + vec2<f32>(0.0, 1.0)), hash(cell + vec2<f32>(1.0, 1.0)), weight.x);
    return mix(low, high, weight.y);
}

fn mirror(uv: vec2<f32>) -> vec2<f32> {
    return 1.0 - abs(fract(uv) * 2.0 - 1.0);
}

// Match the ends of the painted tracks and bend along the roads through the groves.
fn track_distance(position: vec2<f32>) -> f32 {
    let along = abs(position.yx);
    let exits = vec2<f32>(-24.0, 30.0) + vec2<f32>(20.0, -21.0) * sign(position.yx);
    let bend = sin(max(along - surface.field_half, vec2<f32>(0.0)) / 540.0);
    let wander = vec2<f32>(sin(position.y / 240.0), sin(position.x / 315.0)) * 23.0;
    let offset = mix(exits, wander, smoothstep(vec2<f32>(570.0), vec2<f32>(1060.0), along))
        + vec2<f32>(108.0, 85.0) * bend;
    let across = abs(position - offset);
    return min(across.x, across.y);
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let position = (mesh.uv - 0.5) * (2.0 * surface.land_half);
    let reach = max(abs(position.x), abs(position.y));
    let broad = noise(position / 300.0 + vec2<f32>(11.3, 5.7));
    let mottling = noise(position / 78.0 + vec2<f32>(2.6, 8.3));
    let drift = noise(position / 370.0 + vec2<f32>(6.6, 3.2));
    let ground_position = position + (vec2<f32>(broad, drift) - 0.5) * 108.0;

    // Sample the gravel and litter at comparable world scales across the map.
    let field_uv = position / (2.0 * surface.field_half) + 0.5;
    let painted = textureSample(field, field_sampler, field_uv);
    let gravel_uv = vec2<f32>(0.32, 0.34) + mirror(ground_position / 1140.0 + 0.33) * 0.25;
    let gravel = textureSample(field, field_sampler, gravel_uv).rgb;
    let forest_position = vec2<f32>(ground_position.x + 0.28 * ground_position.y,
        ground_position.y - 0.24 * ground_position.x);
    let scrub_position = vec2<f32>(dot(ground_position, vec2<f32>(0.55, -0.83)),
        dot(ground_position, vec2<f32>(0.83, 0.55)));
    let forest_uv = vec2<f32>(0.56, 0.62) + mirror(forest_position / 1370.0 + 0.17) * vec2<f32>(0.26, 0.21);
    let verge_uv = vec2<f32>(0.17, 0.46) + mirror(scrub_position / 1090.0 + 0.49) * vec2<f32>(0.20, 0.18);
    let forest_floor = textureSample(wilderness, wilderness_sampler, forest_uv).rgb;
    let scrub = textureSample(wilderness, wilderness_sampler, verge_uv).rgb;
    let litter = mix(scrub, forest_floor, mix(0.35, 0.72, drift));
    let woodland = mix(gravel * 0.78, litter * vec3<f32>(0.94, 0.94, 0.92), 0.68);
    let forest = smoothstep(410.0, 1030.0, length(position) + 230.0 * (broad - 0.5));
    let tracks = track_distance(position);
    let shoulder = smoothstep(58.0, 245.0, tracks + 145.0 * (broad - 0.5) + 60.0 * (mottling - 0.5));
    let cover = forest * shoulder * mix(0.60, 1.0, broad * 0.58 + mottling * 0.42);
    let paint = 1.0 - smoothstep(480.0, surface.field_half, reach);
    let soil = mix(gravel, painted.rgb, painted.a * paint);
    let ground = mix(soil, woodland, cover);

    let trail = 1.0 - smoothstep(20.0, 78.0, tracks + 24.0 * (mottling - 0.5));
    let ruts = 1.0 - smoothstep(2.0, 11.0, abs(tracks - 17.0));
    let wear = smoothstep(420.0, 780.0, reach) * mix(0.55, 1.0, broad);
    let color = ground * (1.0 - wear * (0.12 * trail + 0.12 * ruts));
    return vec4<f32>(color * surface.tint.rgb, 1.0);
}
