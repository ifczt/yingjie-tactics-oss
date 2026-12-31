#version 100
precision highp float;
varying lowp vec4 tint;
varying highp vec2 uv, point;
uniform sampler2D Texture;
uniform vec4 World, Bounds;
uniform float Cover;
// xy 是带镜像方向的纹素步长，z 为脚下地面在画布上的纵坐标。
uniform vec3 Sprite;
uniform vec4 L0, L1, L2, L3;
uniform vec4 C0, C1, C2, C3;
const vec3 LUMA = vec3(0.25, 0.62, 0.13);

// 原画没有法线贴图。透明轮廓给出外缘朝向，明度差只描述较浅的甲片和衣褶。
// 只从当前图格取样，镜像、受伤染色和待机变灰都不会改变凹凸的方向。
float relief(vec2 at) {
    vec4 s = texture2D(Texture, clamp(at, Bounds.xy, Bounds.zw));
    return s.a * (0.94 + 0.52 * dot(s.rgb, LUMA));
}

float highlight(vec3 n, vec3 light) {
    vec3 halfDir = normalize(light + vec3(0.0, 0.0, 1.0));
    float h = max(0.0, dot(n, halfDir));
    float h4 = h * h * h * h;
    return h4 * h4 * h4 * h4;
}

// L.xy 为光心，L.z 为半径倒数，L.w 为功率。C.w 是相对半径的离地高度。
// 地面受光中心与光心的投影分离。光心采用有限宽度，以免刀尖经过像素中心时闪白。
vec3 localLight(vec4 l, vec4 c, vec3 n, float sprite, float value, float gloss) {
    if (l.w <= 0.0) return vec3(0.0);
    // 将手绘人物视为立在脚底的薄片。分开计算地面纵深与高度，避免把后排
    // 的脚边火星照到前排的头盔上。地面的高度衰减另算。
    float height = max(0.0, Sprite.z - point.y) * l.z * sprite;
    vec2 d = (l.xy - point) * l.z;
    d.y = (d.y + c.w - height) * 1.42;
    float vertical = (height - c.w) * sprite;
    float x = dot(d, d) + vertical * vertical;
    if (x >= 1.0) return vec3(0.0);
    float edge = 1.0 - x * x;
    float energy = l.w * edge * edge / (1.0 + 4.0 * x);
    float response;
    if (sprite > 0.5) {
        // 近光有一定面积。背光勾出轮廓，正面才有明显镜面反光。
        float front = smoothstep(-0.32, 0.10, d.y);
        vec3 dir = normalize(vec3(d.x, vertical, 0.14 + max(d.y, 0.0)));
        float diffuse = max(0.0, dot(n, dir)) * (0.18 + 0.82 * front);
        float rim = max(0.0, dot(n.xy, dir.xy)) + (1.0 - front) * dot(n.xy, n.xy);
        // 用明度保护墨线。刀面和甲片的高光集中在迎光面，暗部仅保留少量散射。
        float albedo = smoothstep(0.035, 0.46, value);
        response = 0.024 + (0.055 + 0.43 * value) * diffuse + (0.18 + 0.43 * albedo) * rim
                 + 0.76 * gloss * highlight(n, dir) * front;
    } else {
        // 高处的光投得更淡，湿地在入射点附近留一条窄反光。
        float wet = smoothstep(0.52, 1.0, Cover);
        vec2 spec = vec2(d.x, d.y + min(0.28, 0.72 * c.w));
        float sheen = wet * value / (1.0 + dot(spec * spec, vec2(68.0, 6.0)));
        response = (0.032 + 0.39 * value + 0.61 * sheen) / (1.0 + 4.5 * c.w * c.w);
    }
    return c.rgb * energy * response;
}

void main() {
    vec4 texel = texture2D(Texture, uv);
    vec4 base = texel * tint;
    if (base.a < 0.001) { gl_FragColor = vec4(0.0); return; }
    float sprite = step(0.000001, Sprite.y);
    vec2 tile = (point - World.xy) * World.z;
    vec2 wind = tile - vec2(0.27, 0.087) * World.w;
    float cloud = sin(dot(wind, vec2(0.42, -0.28)) + 0.72 * sin(wind.y * 0.71))
                + 0.58 * sin(dot(wind, vec2(0.91, 0.57)));
    float shadow = smoothstep(-0.72, 1.38, cloud);
    float sun = (1.0 - 0.85 * Cover) * (1.0 - 0.60 * shadow);
    float value = dot(base.rgb, LUMA);
    vec3 diffuse = mix(vec3(0.84, 0.89, 0.96), vec3(0.67, 0.765, 0.89), Cover);
    diffuse += sun * vec3(0.22, 0.14, 0.065);
    vec3 surface = mix(base.rgb, vec3(value), Cover * (0.19 - 0.12 * sprite));
    surface *= mix(diffuse, vec3(1.0), 0.37 * sprite);
    surface += vec3(0.015, 0.031, 0.051) * Cover * (1.0 - value);
    vec3 n = vec3(0.0, 0.0, 1.0);
    float gloss = 0.0;
    if (sprite > 0.5) {
        vec2 du = vec2(Sprite.x * 2.65, 0.0);
        vec2 dv = vec2(0.0, Sprite.y * 2.65);
        vec2 slope = vec2(relief(uv-du)-relief(uv+du), relief(uv-dv)-relief(uv+dv));
        n = normalize(vec3(slope, 0.74));
        // 亮且低饱和的刀面反光更集中，保留衣甲配色和暗色墨线。
        float chroma = max(max(texel.r, texel.g), texel.b) - min(min(texel.r, texel.g), texel.b);
        gloss = smoothstep(0.43, 0.89, value) * (1.0 - 0.91 * chroma);
        vec3 key = normalize(vec3(-0.61, -0.79, 0.66));
        float side = dot(n.xy, key.xy);
        // 同一图格内的脚底为 188/208，靠地处减少天光，背光下缘承接微弱暖反射。
        float row = (uv.y - Bounds.y) / (Bounds.w - Bounds.y);
        float low = smoothstep(0.56, 0.91, row);
        float sky = 1.0 - 0.75 * low;
        surface *= 1.0 + side * (0.056 + 0.107 * sun) - 0.105 * low * low;
        surface += max(0.0, side) * sky * (0.032 + 0.19 * sun) * vec3(1.0, 0.88, 0.68);
        surface += gloss * highlight(n, key) * sun * sky * vec3(0.17, 0.155, 0.13);
        surface += max(0.0, -n.y) * sky * Cover * vec3(0.032, 0.059, 0.083);
        surface += max(0.0, n.y) * value * low * sun * vec3(0.093, 0.071, 0.041);
    }
    vec3 fill = localLight(L0, C0, n, sprite, value, gloss) + localLight(L1, C1, n, sprite, value, gloss)
              + localLight(L2, C2, n, sprite, value, gloss) + localLight(L3, C3, n, sprite, value, gloss);
    // 多束光在压缩亮部之前累加，保留阴影和原画笔触。
    vec3 lit = surface + (1.0 - surface) * fill / (0.77 + fill);
    gl_FragColor = vec4(clamp(lit, 0.0, 1.0) * base.a, base.a);
}
