#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct Surface {
    tint: vec4<f32>,
    land_half: f32,
    clearing_center: vec2<f32>,
    road_join: vec2<f32>,
    south_gate_x: f32,
    clearing_remap: vec4<f32>,
    clearing_gap: f32,
    landmark_field_width: f32,
    landmark_positions: array<vec4<f32>, 8>,
    road_samples: array<vec4<f32>, 65>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> surface: Surface;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var woodland: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var woodland_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var detail: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var detail_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var gravel: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var gravel_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var landmarks: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var landmark_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var groves: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(10) var grove_sampler: sampler;

fn mirror(uv: vec2<f32>) -> vec2<f32> {
    return 1.0 - abs(fract(uv) * 2.0 - 1.0);
}

// Match the rounded corners and outward displacement used by the scenery footprints.
fn clearing_distance(point: vec2<f32>) -> f32 {
    let axis = abs(point);
    let near = min(axis.x, axis.y);
    let far = max(axis.x, axis.y);
    let fraction = near / max(far, 1.0);
    return far + 0.19 * near * fraction * fraction;
}

fn patch_seed(cell: vec2<f32>) -> vec2<f32> {
    // Adjacent patches need identical seeds for their shared corners.
    let bits = bitcast<vec2<u32>>(vec2<i32>(cell));
    let start = (bits.x * 1597334677u) ^ (bits.y * 3812015801u);
    var hash = vec2<u32>(start, start ^ 2246822519u);
    hash = (hash ^ (hash >> vec2<u32>(16u))) * 0x7feb352du;
    hash = (hash ^ (hash >> vec2<u32>(15u))) * 0x846ca68bu;
    return vec2<f32>((hash ^ (hash >> vec2<u32>(16u))) >> vec2<u32>(8u)) / 16777216.0;
}

fn patch_noise(point: vec2<f32>) -> f32 {
    let cell = floor(point);
    let offset = fract(point);
    let weight = offset * offset * (3.0 - 2.0 * offset);
    let lows = mix(patch_seed(cell).x, patch_seed(cell + vec2<f32>(1.0, 0.0)).x, weight.x);
    let highs = mix(patch_seed(cell + vec2<f32>(0.0, 1.0)).x, patch_seed(cell + 1.0).x, weight.x);
    return mix(lows, highs, weight.y);
}

fn woodland_patch(tile: texture_2d<f32>, filtering: sampler, offset: vec2<f32>, cell: vec2<f32>) -> vec3<f32> {
    let seed = patch_seed(cell);
    let jitter = 0.22 * (seed - 0.5);
    let facing = vec2<f32>(select(1.0, -1.0, seed.x > 0.5), 1.0);
    return textureSample(tile, filtering, 0.5 + offset * facing * 0.49 + jitter).rgb;
}

fn woodland_paint(point: vec2<f32>, width: f32, tile: texture_2d<f32>, filtering: sampler) -> vec3<f32> {
    // Blend overlapping regions of the painting before reaching its edges.
    let grid = point / (width * 0.49) + vec2<f32>(0.54, 0.21);
    let cell = floor(grid);
    let offset = fract(grid);
    let ripple = vec2<f32>(sin(point.y / 97.0), cos(point.x / 101.0)) * 0.06;
    let blend = smoothstep(vec2<f32>(0.35), vec2<f32>(0.65), offset + ripple);
    let east = vec2<f32>(1.0, 0.0);
    let south = vec2<f32>(0.0, 1.0);
    let a = woodland_patch(tile, filtering, offset, cell);
    let b = woodland_patch(tile, filtering, offset - east, cell + east);
    let c = woodland_patch(tile, filtering, offset - south, cell + south);
    let d = woodland_patch(tile, filtering, offset - 1.0, cell + 1.0);
    return mix(mix(a, b, blend.x), mix(c, d, blend.x), blend.y);
}

fn road_offsets(distance: f32) -> vec4<f32> {
    let sample_point = clamp(distance / surface.land_half, 0.0, 1.0) * 64.0;
    let index = min(u32(sample_point), 63u);
    return mix(surface.road_samples[index], surface.road_samples[index + 1u], sample_point - f32(index));
}

fn road_distance(point: vec2<f32>) -> f32 {
    let along_y = road_offsets(abs(point.y));
    let along_x = road_offsets(abs(point.x));
    let x = select(along_y.y, along_y.x, point.y >= 0.0);
    let y = select(along_x.w, along_x.z, point.x >= 0.0);
    return min(abs(point.x - x), abs(point.y - y));
}

fn landmark_alignment(position: vec2<f32>) -> vec3<f32> {
    var closest = vec2<f32>(0.0);
    var strength = 0.0;
    for (var index = 0u; index < 8u; index += 1u) {
        let landmark = surface.landmark_positions[index];
        let distance = length(position - landmark.xy);
        let influence = 1.0 - smoothstep(126.0, 192.0, distance);
        if influence > strength {
            strength = influence;
            closest = landmark.zw - landmark.xy;
        }
    }
    // The clearing still widens around the wrecks, but the original details
    // move as solid objects inside their immediate surroundings.
    return vec3<f32>(closest, strength);
}

fn landmark_row(x: vec3<f32>, y: f32, weights: vec3<f32>) -> vec3<f32> {
    return weights.x * textureSampleLevel(landmarks, landmark_sampler, vec2<f32>(x.x, y), 0.0).rgb
        + weights.y * textureSampleLevel(landmarks, landmark_sampler, vec2<f32>(x.y, y), 0.0).rgb
        + weights.z * textureSampleLevel(landmarks, landmark_sampler, vec2<f32>(x.z, y), 0.0).rgb;
}

fn sample_landmark(uv: vec2<f32>) -> vec3<f32> {
    // Catmull-Rom reconstruction, pairing the two positive middle taps.
    let size = vec2<f32>(textureDimensions(landmarks));
    let pixel = uv * size;
    let center = floor(pixel - 0.5) + 0.5;
    let f = pixel - center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let middle = w1 + w2;
    let sample0 = (center - 1.0) / size;
    let sample_mid = (center + w2 / middle) / size;
    let sample3 = (center + 2.0) / size;
    let x = vec3<f32>(sample0.x, sample_mid.x, sample3.x);
    let weights = vec3<f32>(w0.x, middle.x, w3.x);
    return clamp(w0.y * landmark_row(x, sample0.y, weights)
        + middle.y * landmark_row(x, sample_mid.y, weights)
        + w3.y * landmark_row(x, sample3.y, weights), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let position = (mesh.uv - 0.5) * (2.0 * surface.land_half);
    let distance = clearing_distance(position);
    let remap = surface.clearing_remap;
    let push = surface.clearing_gap * (clamp((distance - remap.x) / (remap.y - remap.x), 0.0, 1.0)
        - clamp((distance - remap.z) / (remap.w - remap.z), 0.0, 1.0));
    let scale = 1.0 - push / max(distance, 1.0);
    let join = 1.0 - smoothstep(surface.road_join.x, surface.road_join.y, position.y);
    let south = smoothstep(450.0, 550.0, position.y);
    let verge = 1.0 - smoothstep(130.0, 325.0, abs(position.x));
    let art_position = (position - vec2<f32>(surface.south_gate_x * join * south * verge, 0.0)) * scale;
    let local = art_position - surface.clearing_center;

    let gravel_drift = vec2<f32>(sin(position.y / 240.0 + 0.4), sin(position.x / 290.0 - 0.7)) * 46.0;
    let gravel_uv = vec2<f32>(0.30) + mirror((position + gravel_drift) / 1540.0 + 0.23) * 0.40;
    let ground = textureSample(gravel, gravel_sampler, gravel_uv).rgb;
    let undergrowth = woodland_paint(position, 1080.0, woodland, woodland_sampler);
    let canopy = woodland_paint(position + vec2<f32>(431.0, -258.0), 720.0, groves, grove_sampler);
    let coverage = patch_noise(position / 510.0 + vec2<f32>(3.1, -1.7))
        + 0.34 * patch_noise(position / 185.0 + vec2<f32>(7.5, 9.3));
    let forest = mix(undergrowth, canopy, smoothstep(0.39, 0.86, coverage));
    let offset = road_distance(position);
    let rough_edge = 16.0 * (patch_noise(position / 34.0) - 0.5);
    let shoulder = 1.0 - smoothstep(23.0, 55.0, offset + rough_edge);
    let tread = 1.0 - smoothstep(3.0, 10.0, abs(offset - 12.0 - 0.25 * rough_edge));
    let road = ground * vec3<f32>(0.96, 0.90, 0.78) * (1.0 - 0.20 * tread);
    let landscape = mix(forest, road, shoulder * smoothstep(760.0, 880.0, distance));

    // Keep the original clearing and restore each landmark at its own position.
    let pixel_width = max(length(dpdx(position)), length(dpdy(position)));
    var alignment = vec3<f32>(0.0);
    if distance < 1370.0 {
        alignment = landmark_alignment(position);
    }
    let source = local / surface.landmark_field_width;
    let rim = max(abs(source.x), abs(source.y));
    let original_paint = textureSample(landmarks, landmark_sampler, source + 0.5).rgb;
    let ragged_edge = 0.063 * (patch_noise(position / 140.0 + vec2<f32>(0.7, 0.2)) - 0.5);
    let source_weight = 1.0 - smoothstep(0.398, 0.508, rim + ragged_edge);
    var painted = mix(landscape, original_paint, source_weight);
    let rigid_source = (position + alignment.xy - surface.clearing_center) / surface.landmark_field_width;
    let rigid_rim = max(abs(rigid_source.x), abs(rigid_source.y));
    let landmark_weight = alignment.z * (1.0 - smoothstep(0.490, 0.505, rigid_rim));
    if landmark_weight > 0.0 {
        var restored = textureSampleLevel(landmarks, landmark_sampler, rigid_source + 0.5, 0.0).rgb;
        if pixel_width < 1.6 {
            restored = sample_landmark(rigid_source + 0.5);
        }
        painted = mix(painted, restored, landmark_weight);
    }

    // Sample the neutral gravel in the middle of the high-resolution ground texture.
    let weathering = 1.0 + 0.055 * sin(position.x / 122.0 + position.y / 199.0)
        * cos(position.y / 138.0 - position.x / 231.0);
    let bridge_track = south * (1.0 - smoothstep(17.0, 53.0, abs(position.x - surface.south_gate_x * join)));
    let open_ground = weathering * ground
        * (vec3<f32>(0.85, 0.79, 0.69) + bridge_track * vec3<f32>(0.12, 0.10, 0.08));
    let bank = smoothstep(370.0, 440.0, distance);
    let irregular_edge = 14.0 * sin(position.x / 94.0 + 0.4) * cos(position.y / 123.0);
    let apron = bank * (1.0 - smoothstep(845.0, 930.0, distance + irregular_edge));
    let terrain = mix(painted, open_ground, apron);

    // Use the same fine ground detail throughout the woods and paths.
    let rotated = vec2<f32>(dot(position, vec2<f32>(0.86, 0.51)), dot(position, vec2<f32>(-0.51, 0.86)));
    let warp = vec2<f32>(sin(position.y / 252.0), cos(position.x / 191.0)) * 0.09;
    let detail_uv = rotated / 590.0 + warp;
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    let detail_color = textureSample(detail, detail_sampler, detail_uv).rgb;
    let fine = dot(detail_color, luma);
    let broad = 0.25 * dot(
        textureSample(detail, detail_sampler, detail_uv + vec2<f32>(0.028, 0.016)).rgb
        + textureSample(detail, detail_sampler, detail_uv - vec2<f32>(0.028, 0.016)).rgb
        + textureSample(detail, detail_sampler, detail_uv + vec2<f32>(0.013, -0.033)).rgb
        + textureSample(detail, detail_sampler, detail_uv - vec2<f32>(0.013, -0.033)).rgb, luma);
    let relief = clamp((fine + 0.042) / (broad + 0.042), 0.49, 1.65);
    let strength = (1.0 - apron) * (1.0 - landmark_weight) * (1.0 - smoothstep(0.85, 2.45, pixel_width));
    let color = terrain * mix(1.0, relief, strength * mix(0.35, 0.15, shoulder));
    return vec4<f32>(color * surface.tint.rgb, 1.0);
}
