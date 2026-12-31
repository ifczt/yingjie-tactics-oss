#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying mediump vec2 uv;
varying mediump vec4 props;
varying lowp vec4 ink;
varying highp vec2 screen;
void main() {
    gl_Position = Projection * Model * vec4(position, 1.0);
    screen = gl_Position.xy * 0.5 + 0.5;
    uv = texcoord;
    props = normal;
    // The distortion quad passes its radius in world units.
    if (normal.w < 0.0) {
        props.zw = abs(vec2(Projection[0].x, Projection[1].y)) * normal.z * vec2(3.,1.68);
    }
    ink = color0 / 255.0;
}
