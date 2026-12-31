"""Bake the two battle phoenixes from animated jets of flame.

Run python3 dev/effekseer/birds.py with NumPy, Pillow and a C++17 compiler.
There is no input artwork. The same curves feed the flame renderer and the
per-frame attachment points used by Effekseer in the game.
"""
import ctypes
import json
import math
import os
from pathlib import Path
import subprocess

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / '.dev/efk/beasts/birds'
OUTPUT = ROOT / '资源/三英'
W, H = 384, 320
KNOTS = 229
WORK.mkdir(exist_ok=True, parents=True)


# Sample each line emitter into an oversampled heat field. Bend the field by
# turbulent advection, then resolve narrow flames, their haloes and radiance
# at different scales before converting the result to straight alpha.
CPP = r"""
#include <algorithm>
#include <cmath>
#include <vector>
using namespace std;
using Field = vector<float>;
struct Knot { float x, y, radius, heat; };
static inline float mix(float a,float b,float t) { return a + (b-a)*t; }
static inline float sat(float x) { return clamp(x,0.f,1.f); }
static float hash2(int x, int y){
    unsigned u = x*9373u+y*115813u;
    u = (u^(u>>13))*1597334677u;
    return ((u>>8)&65535)/32768.f-1.f;
}
static float noise(float x,float y) {
    int i=floor(x), j=floor(y);
    x-=i; y-=j;
    x=x*x*(3-2*x);
    y=y*y*(3-2*y);
    return mix(mix(hash2(i,j),hash2(i+1,j),x),mix(hash2(i,j+1),hash2(i+1,j+1),x),y);
}
static float sample(const Field& f,int w,int h,float x,float y) {
    if(x<=0||x>=w-1||y<=0||y>=h-1)return 0;
    int i=(int)y*w+(int)x;
    return mix(mix(f[i],f[i+1],x-int(x)),mix(f[i+w],f[i+w+1],x-int(x)),y-int(y));
}
static Field blur(Field f,int w,int h,int d) {
    Field tmp(w*h);
    const float a=1.f/(d*2+1);
    for(int k=0;k<4;k++){
        for(int y=0;y<h;y++){
            float sum=0;
            for(int x=-d;x<w;x++){
                if(x+d<w)sum+=f[y*w+x+d];
                if(x>d)sum-=f[y*w+x-d-1];
                if(x>=0)tmp[x*h+y]=max(0.f,sum*a);
            }
        }
        swap(w,h); swap(f,tmp);
    }
    return f;
}
extern "C" void bake(const Knot* points, int count, int w, int h, int ss,
                     int index, int gold, const Knot* sparks, int n, unsigned char *out, const Knot* eye) {
    const float frame=index*(35.f/63.f);
    int sw=w*ss, sh=h*ss;
    Field f(sw*sh), sharp(w*h);
    for(int i=0;i<count;i++){
        const auto& p=points[i];
        if(p.heat<.0001f)continue;
        float r=max(.85f,p.radius*ss), x=p.x*ss, y=p.y*ss;
        int x0=max(0,int(x-r)), x1=min(sw-1,int(x+r)), y0=max(0,int(y-r)), y1=min(sh-1,int(y+r));
        for(int iy=y0;iy<=y1;iy++)for(int ix=x0;ix<=x1;ix++){
            float dx=ix+.5f-x, dy=iy+.5f-y;
            float t=max(0.f,1.f-(dx*dx+dy*dy)/(r*r));
            f[iy*sw+ix]+=t*t*p.heat;
        }
    }
    float end=sat((frame-27)/8.f);
    for(int y=0;y<h;y++)for(int x=0;x<w;x++){
        float a=x+(gold?0.f:frame*5.3f), b=y+frame*3.7f;
        float n=noise(a*.041f,b*.05f), k=noise(a*.1f,b*.15f);
        float j=noise(a*.21f+frame*.067f,b*.296f);
        float v=noise(a*.058f+67,b*.058f), u=noise(a*.15f,b*.188f+91);
        float s=.78f+end*2.6f;
        float dx=s*(n*2.9f+k*1.5f+j*.81f), dy=s*(v*2.4f+u*1.9f-k*.81f);
        float total=0;
        for(int iy=0;iy<ss;iy++)for(int ix=0;ix<ss;ix++)
            total+=sample(f,sw,sh,(x+dx)*ss+ix,(y+dy)*ss+iy);
        float crack=sat(1.72f + .52f*n+.38f*k+.28f*j-3.3f*end);
        sharp[y*w+x]=total*(1.f+.22f*k+.14f*j+.16f*n)*crack/(ss*ss);
    }
    // Ballistic embers retain their velocity after leaving the plumes. Splats
    // are added after turbulence so that subpixel trails are not torn apart.
    for(int k=0;k<n;k++){
        auto p=sparks[k];
        float d=p.radius;
        for(int y=max(0,int(p.y-d));y<=min(h-1,int(p.y+d));y++)
        for(int x=max(0,int(p.x-d));x<=min(w-1,int(p.x+d));x++){
            float dx=x-p.x,dy=y-p.y;
            float f=max(0.f,1.f-(dx*dx+dy*dy)/(d*d));
            sharp[y*w+x]+=f*f*p.heat;
        }
    }
    auto soft=blur(sharp,w,h,2), aura=blur(sharp,w,h,7), glow=blur(aura,w,h,18);
    for(int y=0;y<h;y++)for(int x=0;x<w;x++){
        int i=y*w+x;
        float scale=gold?.47f:.39f;
        float heat=scale*(sharp[i]+.17f*soft[i]+.053f*aura[i]);
        float bloom=.14f*soft[i]+.148f*aura[i]+.133f*glow[i];
        if(frame<30) {
            // A cool almond-shaped hollow in the blaze, with a luminous iris.
            // Use the head's moving local basis even when the bird banks.
            float dx=x-eye->x, dy=y-eye->y;
            float u=dx*eye->radius+dy*eye->heat;
            float v=dy*eye->radius-dx*eye->heat;
            if(gold)v=-v;
            float lid=v-u*.27f;
            float hollow=1.f-sat((lid*lid*.063f + u*u*.011f - .6f)*.88f);
            float glint=1.f-sat((lid*lid*.185f + u*u*.055f - .39f)*1.01f);
            float brow=expf(-.65f*(lid+5.f)*(lid+5.f)-.009f*(u+1)*(u+1));
            float w=.94f*sat((frame-1.f)/3.f)*sat((30.f-frame)/2.f);
            heat=mix(heat,.112f,hollow*w) + (7.1f*glint+2.5f*brow)*w;
            bloom*=1.f-.76f*hollow*w;
        }
        float red=1.f-expf(-heat*3.9f-bloom*1.36f);
        float green=1.f-expf(-powf(heat*(gold?1.43f:.62f),1.39f)-bloom*.47f);
        float blue=1.f-expf(-powf(heat*(gold?.46f:.25f),2.05f)-bloom*.029f);
        float pad=sat((min({x,w-1-x,y,h-1-y})-3)*.075f);
        unsigned char* pixel=out+4*i;
        if(red*pad<.004f)continue;
        pixel[0]=255;
        pixel[1]=round(sat(green/red)*255);
        pixel[2]=round(sat(blue/red)*255);
        pixel[3]=round(red*pad*255);
    }
}
"""


def renderer():
    src, binary = WORK/'flames.cpp', WORK/'flames.so'
    if not binary.is_file() or not src.is_file() or src.read_text() != CPP:
        src.write_text(CPP)
        subprocess.run([os.environ.get('CXX', 'c++'), '-std=c++17', '-O3',
                        '-shared', '-fPIC', src, '-o', binary], check=True)
    lib = ctypes.CDLL(str(binary))
    lib.bake.restype = None
    return lib


def smooth(t):
    v = min(max(0., t), 1.)
    return v*v*(3-2*v)


def pt(x, y):
    return np.array([x, y])


class Phoenix:
    def __init__(self, gold, frame):
        self.gold, self.frame = gold, frame*(35/63)
        self.rng = np.random.default_rng(974 if gold else 568)
        self.chest = pt(192,145) if gold else pt(212,156)
        self.scale = (.11+.89*smooth((frame+.4)/12.) if gold else
                      .21+.79*smooth((frame+.6)/9.))
        self.streams = []
        self.marks = {'chest': self.chest.tolist()}
        self.eye = np.zeros(4, np.float32)
        self.index = frame

    def mark(self, name, xy):
        self.marks[name] = (self.chest + xy*self.scale).round(3).tolist()

    def flame(self, path, width, power, waviness=1., count=6, taper=1.):
        # A jet is a broad plume of hot gas and several finer, faster strands.
        # The shock travels towards the tip. Noise is tied to material time,
        # preserving the motion of small curls as the wings turn.
        base = np.array(path)
        starts = self.rng.uniform(-1., 1., (count, 1))
        starts[0] = 0.
        phase = self.rng.uniform(0., math.tau, (count, 1))
        speed = self.rng.uniform(.37, .77, (count, 1))
        u = np.linspace(0., 1., KNOTS)[None, :]
        v = u*(1. + .08*np.sin(phase-self.frame*.4) + starts*.083)
        v[0] = u
        osc = 13*v+phase-self.frame*speed
        control = np.stack(((1-v)**3, 3*(1-v)**2*v, 3*(1-v)*v*v, v**3), -1)
        p = (control @ base) * self.scale
        direction = np.gradient(p, axis=1)
        dist = np.linalg.norm(direction, axis=-1)
        side = direction[..., ::-1]*[-1., 1.]/np.maximum(.001, dist[..., None])
        curl = (.38*np.sin(osc)+.23*np.sin(osc*2.28+phase)+.64*np.cos(.48*osc))
        offset = (starts*(width*.52 + 7*v)+curl*(1.3 + 4.*v)*waviness)
        offset[0] *= .34
        p += self.chest + side*(offset*np.sqrt(self.scale))[..., None]
        radius = width*(.52+1.6*np.sqrt(u))*(1.-.93*u)**taper
        size = self.rng.uniform(.075, .42, (count, 1))
        size[0] = 1.
        radius = .66 + radius*size*(.55+.45*self.scale)*(1+.24*np.cos(osc))
        heat = power*(1.-.965*u)**.91*(1.+.46*np.sin(osc+2.1))
        heat[1:] *= self.rng.uniform(.19, .7, (count-1, 1))
        heat *= dist/radius
        self.streams.append(np.dstack([p, radius, heat]).reshape(-1, 4))

    def eject(self):
        # Sample the hot ends of the jets only at birth. Each point can peel
        # off and drift independently as the wing folds or the head turns.
        rng = np.random.default_rng(9216 + self.index)
        count = 23 + int(76*smooth((self.frame-26)/4))
        start = .44*(1.-smooth((self.frame-25)/4))
        paths = np.stack([s[:KNOTS, :2] for s in self.streams])
        position = paths[rng.integers(0, len(paths), count),
                         rng.integers(int(start*KNOTS), KNOTS-10, count)]
        direction = position-self.chest
        direction /= np.maximum(1., np.linalg.norm(direction,axis=1,keepdims=True))
        drift = direction*rng.uniform(.8,4.7,(count,1))+rng.normal(0,1.9,(count,2))
        drift += [0.,-.4] if self.gold else [-2.65,-.21]
        radius = .91+1.28*rng.random(count)**3
        power = rng.uniform(.32,2.99 if self.gold else 4.29,count)
        lifetime = rng.uniform(3,10,count)
        return position,drift,radius,power,lifetime

    def embers(self, births):
        sparks = []
        for age,(start,velocity,radius,power,life) in enumerate(reversed(births[-10:])):
            age *= .79
            u = np.clip(age/life, 0., 1.)
            bright = power*np.sin(np.pi*(u**.74))*(1-smooth((self.frame-32)/4))
            for delay in [0., .17, .34, .51, .68]:
                dt = age-delay
                pos = start + (dt-.027*dt*dt)*velocity + pt(0, .121*dt*dt)
                sparks.append(np.column_stack((pos,radius*(1.-delay*.46),bright*(1.-delay)**2)))
        field = np.ascontiguousarray(np.concatenate(sparks), np.float32)
        # At the apex of the dive and during the healing beat, extinguish
        # individual embers early as they drift towards the skill title.
        if self.gold:
            limit = 50.
        else:
            limit = 66.*smooth((self.index-13)/6)*(1.-smooth((self.index-28)/6))
        u = np.clip((field[:, 1]-limit)/15., 0., 1.)
        field[:,3] *= u*u*(3.-2.*u)
        return field

    def fire(self, lib, ss, births):
        self.emit()
        births.append(self.eject())
        sparks = self.embers(births)
        # A compact white flare precedes the readable silhouette.
        flash = 1.-smooth(self.frame/5.)
        if flash > 0:
            self.streams.append(np.array([[*self.chest, 26+15*flash, 12*flash]],np.float32))
        points = np.ascontiguousarray(np.concatenate(self.streams), np.float32)
        rgba = np.zeros((H,W,4), np.uint8)
        lib.bake(ctypes.c_void_p(points.ctypes.data), len(points), W, H, ss, self.index,
                 int(self.gold), ctypes.c_void_p(sparks.ctypes.data), len(sparks),
                 ctypes.c_void_p(rgba.ctypes.data), ctypes.c_void_p(self.eye.ctypes.data))
        return rgba


def spline(t, track):
    # Monotone timing is important here. Let the articulated wrist turn
    # before the primary feathers, with continuous velocity at each key.
    times = np.array([k[0] for k in track])
    t = min(max(t, times[0]), times[-1])
    j = max(1, np.searchsorted(times, t))
    i, k, n = j-1, max(0,j-2), min(j+1,len(track)-1)
    values = np.array([k[1:] for k in track], dtype=float)
    span = times[j]-times[i]
    u = (t-times[i])/span
    a = span*(values[j]-values[k])/(times[j]-times[k])
    b = span*(values[n]-values[i])/(times[n]-times[i])
    return (values[i]*(1+2*u)*(1-u)**2 + values[j]*u*u*(3-2*u)
            + a*u*(1-u)**2 - b*u*u*(1-u))


class Golden(Phoenix):
    def __init__(self, frame):
        super().__init__(True, frame)

    def open_wing(self, sign):
        def beat(t):
            return (.025+.975*smooth((t-8)/16) - .94*smooth((t-24)/15)
                    +.91*smooth((t-39)/15))
        t = self.index
        shoulder = beat(t+2.3)
        for i in range(13):
            f = i/12
            up = beat(t-2.4*f)
            fan = math.sin(math.pi*f)
            x = (165-56*up)*(1+.104*fan-.62*f**1.58)+34*up*fan
            y = -36-86*up + (68+78*up)*f
            phase = t*.29-i*.93+sign*.7
            tip = pt(sign*(x+4*math.sin(phase)), y+4*math.cos(phase))
            if not i:
                self.mark('left' if sign<0 else 'right', tip)
            a = pt(sign*(8+15*f), -4+14*f)
            b = pt(sign*(43+8*f), -3-14*shoulder+29*f)
            c = pt(sign*(57+38*fan+31*(1-shoulder)), -31-56*shoulder+(54+49*shoulder)*f)
            # Bright inner primaries with staggered jets licking off the edge.
            tip *= 1. if not i%2 else .91
            self.flame([a,b,c,tip], 8.8-1.4*f, .94-.44*f, .84, 6)
            self.flame([a,b,c,tip*.98], 3.1, 1.41-.61*f, .47, 3,.68)
            self.flame([a,b*.93,c*.73,tip*.71], 9., .59, .83, 4)
        self.flame([(0,1),(sign*31,4),(sign*48,-18-29*shoulder),
                    (sign*(127-32*shoulder),-23-58*shoulder)], 16, 1.42, count=9)

    def train(self):
        # A short central jet splits into two hooked streams. Leave the space
        # below the breast clear for the units at the centre of the spell.
        t = self.index
        self.flame([(0,-7),(6,19),(-4,37),(0,53)], 12, 2.28, .64, 5)
        self.mark('tail', pt(0,53))
        for sign in (-1, 1):
            for i in range(5):
                f = i/4
                phase = .32*t-1.21*i+sign*.64
                tip = pt(sign*(33+73*f+8*math.cos(phase)),
                         93-38*f**1.7+6*math.sin(phase))
                a = pt(sign*7, 5)
                b = pt(sign*(7+3*f),27+8*f)
                c = pt(sign*(15+54*f+9*math.sin(phase+1.5)),46+35*(1.-f))
                self.flame([a,b,c,tip], 7., 1.18-.39*f, .86, 5)
                self.flame([a,b,c,tip], 3.1, 1.63-.63*f, .33, 3, .52)
                end = pt(sign*(69+29*f+7*math.sin(phase)), 75-17*f)
                self.flame([a, b, c+pt(sign*24, 28), end], 4.4, .76,.84,4)

    def visage(self):
        t = self.index
        lift = smooth((t-4)/19)
        angle = -.02-.28*lift+.066*math.sin(t*.23)
        head = pt(-3-7*lift, -45-19*lift+1.5*math.sin(.28*t))
        ray = pt(-math.cos(angle),math.sin(angle))
        down = pt(ray[1],-ray[0])
        def face(x,y):
            return head+x*ray+y*down

        self.eye[:] = [*(self.chest + self.scale*head), *ray/self.scale]
        beak = face(23,9)
        self.mark('beak',beak)
        self.flame([(0,25),(-4,6),(6,-10),(0,-32)], 19., 2.85, .77, 6)
        self.flame([(-4,11),(-11,-24),face(-22,13),face(-3,3)], 14.1, 2.37, .48, 6)
        self.flame([(6,5),(19,-25),face(-19,0),face(-5,-1)], 11., 1.27, .68, 4)
        self.flame([face(-13,4), face(-8,-8),face(4,-9),face(11,0)], 12.5, 2.9,.18,6)
        self.flame([face(-6,5),face(1,10),face(13,6),face(18,1)], 8, 2.45,.18,4)
        self.flame([face(3,-3),face(17,-6),face(27,-1),beak], 6, 3.5,.05,3,.61)
        self.flame([face(4,6),face(10,6),face(15,2),face(19,2)], 3.9, 2.15,.09,3)
        for i in range(5):
            f = i/4
            wave = t*.26-i
            tip = face(-29-29*f,-39+39*f+5*math.cos(wave))
            self.flame([face(-2,-4),face(-13,-29+16*f),
                        face(-26-12*f,-32+17*f+8*math.sin(wave)),tip],
                       5.9, 1.4-.4*f, .46, 4)

    def emit(self):
        self.open_wing(-1)
        self.open_wing(1)
        self.train()
        self.visage()


class Vermilion(Phoenix):
    # Projected wrist, long primary, trailing primary and fan depth. On each
    # downbeat the elbow tucks, then drives the wrist past the breast. On the
    # return stroke the folded palm cuts back behind the shoulder. The far
    # wing is foreshortened as it crosses behind the bird on the dive.
    NEAR = [
        (  0, -25,  31, -87,  62, -105,  12, -21,  14),
        (  4, -66, -46, -157, -29, -111,  29, -28,  -9),
        (  8, -35, -88, -103, -131, -149, -17, -39, -17),
        ( 10, -37, -79, -118, -120, -157,  -5, -31, -16),
        ( 13, -62,  -9, -150, -17, -134,  25, -23,  -5),
        ( 16,  -4,  61, -28, 113, -134,  36, -10,  17),
        ( 18,   4,  73,  17, 137, -112,  78, -18,  19),
        ( 21, -40,  30, -105,  95, -136,  44, -24,   6),
        ( 24, -65, -49, -164, -39, -149,  12, -14, -15),
        ( 27, -35, -84, -114, -123, -154, -11, -36, -17),
        ( 29, -44, -76, -132, -113, -163,  -5, -26, -14),
        ( 32, -66,  -3, -161, -25, -151,  22, -17,  -3),
        ( 35, -13,  64, -39, 118, -133,  26, -10,  12),
        ( 37,  -4,  75,   4, 137, -119,  77, -16,  19),
        ( 40, -31,  21, -103,  75, -127,  23, -16,  14),
        ( 43, -63, -45, -171, -33, -139,  18, -16, -10),
        ( 47, -35, -86, -111, -132, -148, -27, -32, -19),
        ( 49, -48, -71, -126, -110, -144, -18, -22, -17),
        ( 54,  -4,  60, -59, 105, -137,  34, -27,  13),
        ( 61, -46, -54, -135, -77, -126,  12, -21, -11)]
    FAR = [
        (  0, -12,  -4, -76, -12, -46,  28, -13,   5),
        (  4, -28, -55, -17, -104, -85, -46, -11, -10),
        (  8,   4, -75,  17, -135, -63, -93,  -2, -12),
        ( 11, -22, -55, -31, -114, -91, -67,  -8,  -9),
        ( 14, -14, -21, -22, -57, -74, -26,  -9, -13),
        ( 18,  22,  28,  74,  82,   6,  78,   3,  10),
        ( 22, -11, -29, -12, -70, -54, -27,  -6,  -8),
        ( 27,  21, -57,  57, -115, -32, -77,  -7, -18),
        ( 30,  15, -53,  53, -108, -36, -68,  -8, -12),
        ( 33, -12, -20, -11, -54, -67, -31,  -8, -14),
        ( 37,  18,  29,  64,  90,   5,  77,  -1,   9),
        ( 42,  -5, -44,   5, -82, -51, -42,  -2, -13),
        ( 47,  11, -67,  31, -126, -44, -89,  -4, -12),
        ( 54, -25,  13, -87, -17, -52,  44, -11,   1),
        ( 61,   1, -52,  12, -107, -52, -72,  -2, -10)]

    def __init__(self, frame):
        super().__init__(False, frame)

    def wing(self, near, track):
        t = self.index
        base = spline(t, track)
        # Warm front feathers cross the belly before the tips catch up.
        # Separate their motion from the inflowing heat at the shoulder.
        press = smooth((base[1]+57.)/116.)
        strength = 1. if near else .54-.09*press
        for i in range(10):
            f = i/9
            phase = .235*t-i*1.79
            pose = spline(t-.92-.91*f, track)
            wrist = base[:2]+pt(-28*f, (14-18*press)*f if near else -3*f)
            tip = pose[2:4]*(1-f)+pose[4:6]*f + pose[6:]*math.sin(math.pi*f)
            tip += pt(5*math.cos(phase), 3*math.sin(phase))
            if not i:
                self.mark('left' if near else 'right', tip)
            a = (pt(-14+18*press-34*f, -10+18*press+8*f) if near else
                 pt(8-30*f,-7-5*f))
            b = wrist*.91 + (pt(7+8*press,-11+17*press) if near else pt(12,4))
            c = wrist*.37 + tip*.63 + (pt(7+press,-10+15*press) if near else pt(10,-2))
            reach = [1.04, .93, 1., .91, .98, .93, .98, .92, 1., .98][i]
            # Divide the emitters into a hotter shaft and a wider licking vane.
            self.flame([a,b,c,tip*reach], 8.8-2*f, strength*(1.1-.41*f), .88, 6)
            self.flame([a,b,c,tip*reach*.93], 4.6, strength*1.46, .34, 3)
            # Flickering secondary coverts nest behind each shoulder.
            self.flame([a,a*.39+b*.61,b*.76+tip*.24,tip*.72], 14,
                       strength*.36, 1.2, 4)
        self.flame([(-14,1), base[:2]*.31, base[:2]*.81, base[2:4]*.74],
                   16., 1.58*strength, .61, 7)

    def plumage(self):
        t = self.index
        # The train is swept into an S curve as the bird changes direction.
        curve = [(0,33),(9,73),(13,48),(18,1),(23,62),(28,70),
                 (33,8),(38,-38),(44,-11),(49,51),(57,-9),(63,56)]
        height = spline(t,curve)[0]
        root = spline(t+5,curve)[0]
        for i in range(-3,4):
            f = i/3
            wave = .227*t-2.23*f
            tip = pt(-189+43*abs(f)**1.9+4*math.cos(wave),
                     height+56*f+7*math.sin(wave))
            if i==0:
                self.mark('tail', tip)
            a = pt(-25-20*abs(f),8*f)
            b = pt(-103,root*.34+f*21-17*math.cos(wave+.92))
            c = pt(-118+11*f, height*1.06+83*f+17*math.sin(wave+2.4))
            self.flame([a,b,c,tip], 7., 1.39-.49*abs(f), .72, 6,.74)
            self.flame([a,b,c,tip], 3.6, 1.98, .37, 3,.43)
            self.flame([a,b+pt(1,6),c+pt(7,9),tip+pt(-6,13)], 4.8, .54, 1.2, 4)

    def visage(self):
        # The eye leads the turn into the dive. Two oppositely curving
        # plumes give the throat and nape distinct silhouettes.
        t = self.index
        x,y,angle = spline(t, [
            (0,44,-29,-.25),(10,55,-48,-.37),(19,65,-39,-.19),
            (23,72,-24,-.08),(30,81,11,.27),(37,79,30,.49),
            (41,82,23,.35),(47,76,-15,.0),(54,61,-44,-.36),(63,58,-50,-.47)])
        head = pt(x,y)
        ray = pt(math.cos(angle), math.sin(angle))
        down = pt(-ray[1],ray[0])
        def face(x,y):
            return head + x*ray + y*down
        self.eye[:] = [*(self.chest + self.scale*head), *ray/self.scale]
        beak = face(29,10)
        self.mark('beak',beak)
        self.flame([(-53,5),(-36,20),(24,13),face(-6,4)], 31, 1.88, .7, 9)
        self.flame([(-24,-8),(25,29),face(-46,-16),face(6,3)], 19, 1.98, .5, 7,.59)
        self.flame([(7,1),(38,34),face(-28,11),face(4,4)], 16, 1.88, .47, 5)
        self.flame([face(-20,3),face(-14,-12),face(3,-10),face(14,0)], 17, 2.46,.22,6)
        self.flame([face(-10,5),face(0,11),face(18,7),face(19,1)], 10, 1.91,.22,4)
        # Hooked beak with the lower mandible drawn back from the tip.
        self.flame([face(6,-4),face(19,-6),face(33,-4),beak], 7.9, 3.54,.08,3,.57)
        self.flame([face(7,6),face(14,7),face(18,2),face(24,3)], 3.9, 2.53,.07,3)
        for i in range(6):
            f = i/5
            wave = .32*t-i
            tip = face(-42-21*f,-44+45*f+7*math.sin(wave))
            self.flame([face(2,-4),face(-18,-28+11*f),
                        face(-25-21*f,-16-27*math.cos(.84+f*1.22)),tip],
                       6.7, 2.12-.74*f, .76, 5,.71)

    def emit(self):
        self.wing(False, self.FAR)
        self.plumage()
        self.wing(True, self.NEAR)
        self.visage()


def export(lib, gold):
    label = 'gold' if gold else 'red'
    anchors = []
    births = []
    grid = 8
    atlas = np.zeros((grid*H, grid*W, 4), np.uint8)
    for i in range(grid*grid):
        phoenix = Golden(i) if gold else Vermilion(i)
        rgba = phoenix.fire(lib, 2, births)
        anchors.append(phoenix.marks)
        assert not np.any(rgba[:2, :, 3]) and not np.any(rgba[-2:, :, 3])
        assert not np.any(rgba[:, :2, 3]) and not np.any(rgba[:, -2:, 3])
        row, col = divmod(i, grid)
        atlas[row*H:(row+1)*H,col*W:(col+1)*W] = rgba
    (WORK/f'{label}.json').write_text(json.dumps(anchors, indent=1))
    Image.fromarray(atlas).save(OUTPUT/f'phoenix_{label}.png')
    print(label, anchors[24 if gold else 37], flush=True)


if __name__ == '__main__':
    lib = renderer()
    for gold in [True, False]:
        export(lib, gold)
