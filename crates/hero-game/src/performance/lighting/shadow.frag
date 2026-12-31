#version 100
precision highp float;
uniform sampler2D Texture;
uniform vec4 Soft, Bounds;
varying highp vec2 uv;
varying highp float height;
varying lowp vec4 tint;
float mask(vec2 at) {
    return texture2D(Texture, clamp(at, Bounds.xy, Bounds.zw)).a;
}
void main() {
    // 足下收紧，离地渐宽。内外两圈错开取样，淡化稀疏采样造成的重边。
    vec2 d = Soft.xy * (0.92 + 6.2 * max(0.0, height));
    vec2 a = d * vec2(0.43, 0.19);
    vec2 b = d * vec2(-0.19, 0.43);
    vec2 c = d * vec2(0.35, 0.94);
    vec2 e = d * vec2(-0.94, 0.35);
    float shade = mask(uv) * 0.20
        + (mask(uv+a) + mask(uv-a) + mask(uv+b) + mask(uv-b)) * 0.13
        + (mask(uv+c) + mask(uv-c) + mask(uv+e) + mask(uv-e)) * 0.07;
    float alpha = shade * tint.a * (1.0 - 0.45 * clamp(height, 0.0, 1.0));
    gl_FragColor = vec4(tint.rgb * alpha, alpha);
}
