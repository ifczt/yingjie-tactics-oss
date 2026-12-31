#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
uniform mat4 Model, Projection;
varying lowp vec4 tint;
varying highp vec2 uv, point;
void main() {
    vec4 p = Model * vec4(position, 1.0);
    gl_Position = Projection * p;
    point = p.xy;
    tint = color0 / 255.0;
    uv = texcoord;
}
