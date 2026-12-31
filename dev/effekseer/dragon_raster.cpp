// Offline particle baker. All coordinates below are in projection pixels.
// Project the rising helix twice so an enemy can stand inside the vortex.
// Two independent wakes carry heat across frames, including the final burst.
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstdint>
#include <vector>

namespace {
using std::max;
using std::min;
using Field = std::vector<float>;
constexpr float tau = 6.2831853f;
float sat(float v) { return std::clamp(v, 0.f, 1.f); }
float ease(float v) { v = sat(v); return v * v * (3 - 2 * v); }
float lerp(float a, float b, float k) { return a + (b - a) * k; }
float hash(uint32_t h) {
    h ^= h >> 16; h *= 0x7feb352d; h ^= h >> 15; h *= 0x846ca68b; h ^= h >> 16;
    return (h >> 8) / 16777216.f;
}
float noise(float x, float y) {
    int ix = int(floorf(x)), iy = int(floorf(y));
    uint32_t i = ix + 16381u * iy;
    auto row = [&](unsigned p){ return lerp(hash(p), hash(p+1), ease(x-ix)); };
    return 2 * lerp(row(i), row(i+16381), ease(y-iy)) - 1;
}

struct Vec {
    float x, y;
    Vec operator+(Vec b) const { return {x+b.x,y+b.y}; }
    Vec operator-(Vec b) const { return {x-b.x,y-b.y}; }
    Vec operator*(float k) const { return {x*k,y*k}; }
    Vec perp() const { return {-y,x}; }
    float length() const { return sqrtf(x*x+y*y); }
    Vec unit() const { return *this * (1.f / max(.001f,length())); }
};
Vec polar(float a) { return {cosf(a),sinf(a)}; }
struct Point { Vec p; float z; };
struct RGBA { uint8_t r,g,b,a; };

struct Burner {
    int w, h;
    Field fresh, wake, source, spread, scratch, halo;

    Burner(int w, int h): w(w), h(h), fresh(w*h), wake(w*h), source(w*h),
        spread(w*h), scratch(w*h), halo(w*h) {}

    // Compact radial kernels. Max preserves the bright edges of overlapping
    // ribbons independently of their individual sampling rates.
    void dot(Vec p, float radius, float energy) {
        if (energy < .002f || radius < .2f) return;
        float q = 1 / (radius * radius);
        for (int y=max(0,int(p.y-radius)); y<min(h,int(p.y+radius+1)); ++y) {
            float yy = 1 - (y-p.y)*(y-p.y)*q;
            for (int x=max(0,int(p.x-radius)); x<min(w,int(p.x+radius+1)); ++x) {
                float a = max(0.f, yy - (x-p.x)*(x-p.x)*q);
                auto &f = fresh[y*w+x];
                f = max(f, energy * a*a);
            }
        }
    }
    template<class Path>
    void stream(Path at, float width, float tip, float power, float falloff, int count) {
        for (int i=0; i<=count; ++i) {
            float u = float(i)/count;
            dot(at(u), lerp(width,tip,u), power * (1 - falloff*u*u));
        }
    }
    float sample(const Field& s, Vec p) const {
        if(p.x<0 || p.y<0 || p.x>=w-1 || p.y>=h-1) return 0;
        int x=int(p.x), y=int(p.y), i=y*w+x;
        return lerp(lerp(s[i],s[i+1],p.x-x),lerp(s[i+w],s[i+w+1],p.x-x),p.y-y);
    }
    void blur(Field &s, int r) {
        // Separable running sums, transparent exterior.
        for (int d=0;d<2;d++) {
            int stride=d?w:1, n=d?h:w;
            for(int i=0; i<(d?w:h); ++i) {
                int row=d?i:i*w;
                float acc=0;
                for(int j=-r;j<n;++j) {
                    if(j+r<n) acc+=s[row+stride*(j+r)];
                    if(j>r) acc-=s[row+stride*(j-r-1)];
                    if(j>=0) scratch[row+stride*j]=acc/(2*r+1);
                }
            }
            s.swap(scratch);
        }
    }

    // Backtrack through the curl field, cooling the advected material. The
    // head receives less distortion so the open jaw remains readable.
    void develop(float t, bool rising, Vec head, float burst) {
        float time = t * (rising?63:46);
        for(int y=0;y<h;y++) for(int x=0;x<w;x++) {
            int i=y*w+x;
            Vec p{float(x),float(y)};
            Vec r = p-head;
            float protect = ease((r.length()-13)/22);
            float dx = x*.074f + time*.12f;
            float dy = y*.074f + time*.22f;
            float n = noise(dx,dy), m = noise(dy*.76f+48,dx*.92f);
            float f = noise(x*.218f-time*.40f, y*.221f+time*.67f);
            Vec wind = rising ? Vec{(y-149)*.021f,-2.5f-(x-208)*.016f}
                              : Vec{-4.45f,-1.86f};
            wind = wind + Vec{2.4f*n+f,2.95f*m+f} + r.unit()*(burst*3.1f);
            float old = sample(wake,p-wind)*((rising?.674f:.62f)+.106f*f+.093f*n);
            float fade = (1 - .77f*burst) * protect;
            Vec offset{n*2.8f + f, m*3.15f - f*.83f};
            float a = sample(fresh,p+offset*(.15f+fade));
            a *= max(.15f,1 + (.1f+.9f*protect)*(.34f*n + .26f*m + .24f*f));
            source[i] = a + old*(.14f+.86f*protect)/(1+1.1f*a);
        }
        wake = source;
        for(float &q:wake) q=min(q,1.23f);
        spread = wake;
        blur(spread,2); blur(spread,3);
        halo = spread;
        blur(halo,9); blur(halo,12);
        std::fill(fresh.begin(),fresh.end(),0.f);
    }
    RGBA pixel(int x, int y) const {
        int i=y*w+x;
        float fire = source[i], near = max(0.f,spread[i]), far = max(0.f,halo[i]);
        float heat = fire + .21f*near + .13f*far;
        // White core, lemon and amber, then a highly transparent vermilion edge.
        float a = sat(1-expf(-3.2f*fire-1.01f*near-.80f*far));
        a *= ease((min({x,y,w-x-1,h-y-1})-2)/21.f);
        if (a < .004f) return {};
        float g = .047f + .94f*ease(powf(max(0.f,heat*.847f),.66f));
        float b = .012f + .27f*ease(heat-.25f) + .70f*ease((heat-1.12f)*.87f);
        return {255,uint8_t(255*g),uint8_t(255*b),uint8_t(255*a+.5f)};
    }
};

struct Dragon {
    bool rising;
    int w,h;
    Burner back, front;
    float t, top, tail, detonate;
    Dragon(bool rise): rising(rise), w(rise?416:448), h(rise?320:352),
        back(w,h), front(w,h) {}
    // Integrate a train of bending joints from nape to tail. Advancing a
    // tangent wave along equal length bones keeps the body from stretching
    // every time a crest goes through the rib cage.
    static constexpr int joints = 128;
    std::array<Point,joints+1> bones;
    float stroke() const {
        // Wind up, then accelerate into the bite at frame 35.
        return 3.38f*t + .23f*ease((t-.32f)/.26f);
    }
    void swim() {
        Vec p{284,176};
        bones[0]={p,.76f};
        float k = sat(t*1.8f);
        float bank = .375f*cosf(k*tau*.5f);
        float pull = ease((t-.562f)/.219f);
        float length = 289 + 30*ease(t/.35f) - 108*pull;
        float beat = stroke();
        for(int i=1; i<=joints; ++i) {
            float d = (i-.5f)/joints;
            float a = tau*(1.23f*d - beat + .24f);
            float amplitude = (.57f+.48f*ease(d/.39f)+.15f*d)
                            * (.88f+.12f*ease(t/.18f)) * (1-.47f*pull);
            float sway = amplitude*sinf(a);
            float lean = bank*(1-.63f*pull) - .12f*d;
            float depth = .51f*cosf(a+.35f);
            // Project the steering plane. The tail turns out of plane
            // as the head banks, giving each bend a different silhouette.
            float theta = lean + sway;
            float step = length/joints;
            p.x -= step*cosf(theta)*cosf(depth);
            p.y += step*sinf(theta);
            bones[i] = {p,.73f+.30f*sinf(a+.72f)};
        }
    }

    // The rising helix matches Cast::coil and Cast::dragon_anchor.
    Point path(float q) const {
        if(!rising) {
            float index = sat(1-q)*joints;
            int i = min(joints-1,int(index));
            const Point &a=bones[i], &b=bones[i+1];
            return {a.p+(b.p-a.p)*(index-i),lerp(a.z,b.z,index-i)};
        }
        float e = ease(q/.215f);
        float a = tau*q;
        float z = -cosf(a)*e;
        float radius = (.30f+.70f*e)*(1.148f-.121f*q+.048f*sinf(10*t-4*q));
        float x = radius*sinf(a) + .239f*ease((q-1.67f)/.4f);
        float bank = .128f*sinf(a)*e*cosf(4*t-2*q);
        float y = .39f - .737f*q - .09f*e + .256f*z + bank - .051f*e*sinf(12*q-6.7f*t);
        return {{208.f + 94*x,232.f+94*y}, z};
    }
    float intensity(float q) const {
        float gap = top-q;
        float trailing = ease((q-tail)/(rising?.17f:.18f));
        float breakup = ease((.997f-t-.046f*noise(19*q,2.f))/.18f);
        return trailing*breakup*ease((gap+.01f)/.038f);
    }
    Burner& layer(float z) { return z < 0 ? back : front; }
    void spine() {
        const int n = rising?1920:620;
        for(int i=0;i<n;i++) {
            float q = top - float(i)*(rising?2.14f:1.f)/n;
            if(q<tail) break;
            float d = top-q, a = intensity(q);
            Point c = path(q);
            auto &s = layer(c.z);
            float spin = rising ? 28*q-t*15 : 28*q+t*49;
            float z = 1.f+.106f*c.z;
            float r = z*(10.f + 1.7f*cosf(spin) + 1.1f*sinf(q*51-24*t)) * (.57f+.43f*a);
            float heat = (.9f+.21f*c.z) * a;
            if(!rising) {
                r *= 1.05f-.58f*ease((d-.49f)/.54f);
                heat *= 1.02f-.24f*ease((d-.63f)/.35f);
            }
            Vec up = (path(q-.004f).p-path(q+.004f).p).unit().perp();
            s.dot(c.p,r*1.55f,.56f*heat);
            s.dot(c.p,r*.83f,(1.38f+.29f*sinf(39*q-9*t))*heat);
            for(int j=0;j<5;j++) {
                float phase = spin*.65f+j*1.257f;
                float lateral = .7f*sinf(phase)+.13f*cosf(q*62.f+j*4+t*19);
                float width = j>2 ? .16f : .35f;
                float power = .64f + .58f*cosf(phase);
                s.dot(c.p+up*(r*lateral), r*width, power*heat);
            }
            if (d>.06f && d<.27f) s.dot(c.p,r*.78f,heat*1.22f);
        }
        // Ragged fins and hair-thin streams. Move their roots with the
        // underlying material, and let each tip curl along the 3-D spine.
        int count=rising?164:63;
        for(int i=0;i<count;i++) {
            float q = (i+.83f*hash(13*i+7))/count*(rising?2.42f:1.32f)-.25f+t*.22f;
            if(q<tail || q>top-.02f) continue;
            auto c = path(q);
            auto &s = layer(c.z);
            float side = hash(i+980)>.37f?-1:1;
            float a = intensity(q), ph = t*16+hash(i+413)*tau;
            float l = (.76f+.32f*sinf(ph))*(.40f+hash(i+15))*(.48f+.52f*a);
            float len = (rising?.066f:.124f)*l;
            float rise = side*(9.f+20*l)*(1+.22f*c.z);
            if(!rising) rise*=.71f;
            float width = 2.35f+hash(i+90)*5.1f;
            auto shape = [&](float u) {
                auto pp = path(q-len*u);
                float bend = sinf(u*6.f - ph)*u;
                return pp.p + Vec{6*bend,side*3+rise*(u+.20f*bend)-4*u*u};
            };
            s.stream(shape,width,.52f,a*(.51f+.20f*c.z),.94f,54);
            if(i%3!=0)
                s.stream([&](float u){return shape(u)+Vec{2*u*u,side*(2+4*u)};},
                         2.2f,.34f,a*.89f,.77f,65);
        }
    }
    Vec brow, glance;
    float eyeSize, yawCos;
    bool eyeFront;
    // A second set of jets is aimed along the projectile. The horns and
    // cheek streamers trail the turning jaw at different rates. The bite,
    // counter-rotation of the whiskers and swing of the neck overlap.
    void strike() {
        const Vec c = path(1).p;
        float coil = ease((t-.10f)/.24f), lunge = ease((t-.37f)/.20f);
        float pitch = -.61f + .40f*coil + .66f*lunge - .43f*ease((t-.59f)/.13f);
        float turn = tau * (stroke()-.24f);
        float yaw = .40f - .16f*coil + .13f*lunge + .19f*cosf(turn);
        pitch += .21f*sinf(turn)*(1-ease((t-.45f)/.12f));
        float gape = .15f + .375f*ease((t-.236f)/.207f) - .316f*ease((t-.525f)/.086f);
        float power = ease((t-.027f)/.098f)*(1-ease((t-.56f)/.113f));
        float size = .75f + .39f*coil + .065f*lunge;
        Vec a = polar(pitch);
        auto at = [&](float x, float y, float z=0) {
            Vec p=a*x+a.perp()*y;
            return c+Vec{p.x*cosf(yaw)+z*sinf(yaw),p.y+.113f*(p.x*sinf(yaw)-z*cosf(yaw))}*size;
        };
        eyeFront=true;
        brow=at(14,-5);
        glance=a;
        eyeSize=size;
        yawCos=cosf(yaw);
        auto &s = front;
        // Trail the burning mane into the bend of the neck.
        for (int i=0;i<28;i++) {
            float w=i/27.f, d=(w-.5f)*2;
            float ph=hash(712+i)*tau+13*t;
            float len=49+38*hash(i+83)+9*sinf(ph);
            auto tuft = [&](float u) {
                float bend = ease(u)*lunge;
                float ruffle = (6*sinf(u*6-ph)+5*cosf(u*9+ph))*u;
                float h = d*(12+26*u)+ruffle-7*u*u;
                Vec root = at(6-u*len,h+u*u*(bend*57-8),7*sinf(ph));
                Vec follow = path(1-u*len/277).p + Vec{0,h};
                return root + (follow-root)*(.63f*ease(u));
            };
            s.stream(tuft,7-2*fabsf(d),.36f,power*(.50f+.19f*cosf(ph)),.88f,103);
            if(i%2==0) s.stream(tuft,2.1f,.46f,power*.97f,.72f,114);
        }
        for(float hand : {-1.f,1.f}) {
            auto horn = [&](float u) {
                return at(5-62*u,-11-(39+hand*9)*u+8*sinf(6.3f*u),hand*(9+21*u));
            };
            s.stream(horn,6,.65f,power*1.74f,.61f,80);
            for(int i=0;i<2;i++)s.stream([&](float u){
                return horn(.265f+.22f*i+.153f*u)+Vec{3*u,-(13-2*i)*u};
            },3.5f,.56f,power*1.53f,.57f,28);
            auto feeler = [&](float u){
                float swing = u*tau+hand*.87f-t*6;
                float y = 1 + 13*u + 22*sinf(1.33f*swing)*u + hand*21*u;
                return at(47+23*sinf(3.6f*u)-90*u*u, y, hand*(4+18*u));
            };
            s.stream(feeler,2.6f,.79f,power*1.62f,.60f,189);
        }
        // A separate heat source inside each jaw keeps the gape dark.
        s.dot(at(0,0),21,power*.81f);
        s.stream([&](float u){
            return at(3+53*u,-5-2.8f*cosf(u*6.28f));
        },12.3f,7.5f,power*.88f,.29f,88);
        s.stream([&](float u){
            return at(3+54*u,-10+6*sinf(u*3.2f)-4*cosf(u*5));
        },4.1f,2.1f,power*1.31f,.18f,82);
        s.dot(at(52,-11),7.f,power*1.34f);
        s.stream([&](float u){return at(53-8*u,-9-7*u);},
                 4.f,1.2f,power*1.36f,.44f,22);
        s.stream([&](float u){
            return at(3+45*u,6+45*u*gape+4*sinf(u*4.5f));
        },9.f,4.3f,power*1.27f,.09f,66);
        s.stream([&](float u){
            return at(10-22*u,8+8*sinf(u*2.87f)+u*12);
        },7.f,.4f,power*1.02f,.27f,56);
        s.stream([&](float u){
            return at(51-u*3,-5+14*u);
        },3.8f,.67f,power*2.f,.13f,27);
        for(int i=0;i<4;i++)s.stream([&](float u){
            return at(43-i*5-1.61f*u,1+u*(8-i*.93f));
        },2.2f,.52f,power*1.91f,.27f,11);
        s.stream([&](float u){
            return at(23-u*30,-5-10*u-u*u*10);
        },3.f,1.4f,power*1.96f,.35f,44);
        for(int i=0;i<3;i++)s.stream([&](float u){
            return at(22-u*(39+i*6),3+6*sinf(u*3.42f)-u*(9-i*7));
        },3.f,.58f,power*1.42f,.6f,71);
    }

    void crown() {
        // A local yaw basis lets the horns separate as the dragon turns
        // towards the camera. The muzzle leads the spine into each curve.
        auto c = path(top);
        float finish = ease((t-.63f)/.14f);
        float yaw = tau*top;
        float facing = lerp(cosf(yaw),.93f,finish);
        float side = lerp(sinf(yaw),.36f,finish);
        float pitch = lerp(-.08f+.23f*sinf(yaw),-.31f,finish);
        float size = (.93f+.23f*finish)*(.72f+.28f*ease(t/.18f));
        float power = ease(t/.096f)*(1-ease((t-.785f)/.098f));
        float gape = .25f+.27f*finish;
        auto at = [&](float x,float y,float z) {
            Vec a = polar(pitch);
            Vec pitchXY = a*x + a.perp()*y;
            return c.p + Vec{pitchXY.x*facing + side*z, pitchXY.y + .18f*(side*pitchXY.x-facing*z)}*size;
        };
        brow = at(12,-3,0);
        glance = polar(pitch);
        eyeSize = size;
        yawCos = facing;
        eyeFront = c.z+1.13f*finish>=0;
        auto &s=layer(c.z+1.13f*finish);
        for(int hand:{-1,1}) {
            float k = float(hand);
            // Antler-like jets, thin forked tips and rippling cheek flames.
            auto horn = [&](float u) {
                return at(3-54*u,-8-33*u+4.6f*sinf(u*tau),k*(5+20*u));
            };
            s.stream(horn,5,.64f,1.87f*power,.67f,76);
            s.stream([&](float u){
                return horn(.48f+.31f*u) + Vec{0,-10*u};
            },3.1f,.46f,power,.53f,34);
            for(int i=0;i<11;i++) {
                float h=(i-5)*.2f, ph = hash(i+21*hand)*tau + 14*t;
                float n = 37+24*hash(i+73)+4*sinf(ph);
                auto mane = [&](float u){
                    float swish = (6*sinf(6*u-ph)+4*cosf(11*u+1.4f*ph))*u;
                    return at(7-n*u,h*(11+18*u)+swish-10*u*u,k*(8+16*u));
                };
                s.stream(mane,6.3f,.43f,power*(.71f+.20f*sinf(ph)),.93f,65);
            }
            // Muzzle, nostril, jaw and teeth. Separate the two jaws using
            // the roar clock instead of rotating the entire head.
            s.stream([&](float u){
                return at(4+38*u,-3+3*sinf(u*3.8f),k*(10-5*u));
            },11,6,1.08f*power,.08f,67);
            s.dot(at(39,-6,k*4),6*size,power*1.14f);
            s.stream([&](float u){
                return at(2+35*u,6+33*u*gape+3*sinf(u*3.9f),k*(9-6*u));
            },7.f,3.9f,1.31f*power,.11f,59);
            for(int i=0;i<4;i++) {
                s.stream([&](float u){
                    return at(36-4*i-u,1+u*(i==0?7.f:4.f),k*5);
                },1.85f,.72f,power*1.44f,.29f,11);
            }
            s.stream([&](float u){
                return at(18-17*u,-4-8*u*u,k*12);
            },3,4,power*2.32f,.44f,24);
            s.stream([&](float u){
                float b=4.4f*u + k*.84f;
                return at(40+11*sinf(b)-49*u*u,1+u*(18+18*sinf(b*2-t*13)), k*(6+44*u));
            },2.2f,.44f,power*1.15f,.72f,164);
        }
        s.dot(c.p,16*size,power*.91f);
    }

    // Sweep a cool pocket below the brow, then place the pupil inside it.
    void eye() {
        if (fabsf(yawCos)<.52f) return;
        float visible = ease((fabsf(yawCos)-.52f)/.28f) * ease(t/.096f)
                        * (1-ease((t-(rising?.77f:.551f))/.087f));
        auto& plane = (eyeFront?front:back).source;
        Vec p = brow, a = glance;
        float facing = yawCos, size = eyeSize;
        for(int y=int(p.y)-14;y<=int(p.y)+14;y++)for(int x=int(p.x)-14;x<=int(p.x)+14;x++) {
            if(x<0||y<0||x>=w||y>=h)continue;
            float dx=(x-p.x)/size,dy=(y-p.y)/size;
            float u = (dx*facing*a.x+dy*a.y), v = dy*a.x-dx*facing*a.y-.31f*u;
            float edge = u*u/74 + v*v/20;
            if(!rising){ v += .16f*u+.043f*u*u; edge = u*u/98+v*v/24; }
            float glint = u*u/24+v*v/4;
            auto &q=plane[y*w+x];
            q = lerp(q,min(q,.046f+.25f*edge*edge)+ease(1-glint)*2.7f,visible*ease(1.7f-edge));
        }
    }

    void sparks() {
        Point tip = path(top);
        if(!rising) tip.p=tip.p+Vec{38.f,18.f}*(1-ease((t-.554f)/.12f));
        float peak = rising?.785f:.581f;
        float f = sat((t-peak+.044f)/(1-peak+.044f));
        float flash = ease(f/.20f)*(1-ease((f-.20f)/.36f));
        front.dot(tip.p,33*flash,2.3f*flash);
        for(int i=0;i<224;i++) {
            float age=f-hash(i+492)*.24f;
            if(age<=0)continue;
            Vec axis = polar(tau*hash(516+i));
            if(rising && axis.y<0) axis.y*=.48f;
            float r = (1-powf(1-age,2.25f))*(19+75*hash(i+404));
            Vec curve = axis.perp()*(age*age*(.4f-hash(i+888))*59);
            Vec fall{0, 48*age*age};
            float power = powf(1-age,1.52f)*(1+hash(i));
            front.stream([&](float u){
                return tip.p+axis*(r*(.63f+.37f*u))+curve*u+fall;
            },2.9f*hash(198+i),.62f,power,.25f,34);
        }
        for(int i=0;i<(rising?270:145);i++) {
            float q = hash(98+i)*(rising?2.12f:1.f);
            if(q>=top)continue;
            auto c = path(q);
            float age = fmodf(hash(i+662)+t*2.85f,1.f);
            Vec v = polar(hash(i+177)*tau)*(.46f+hash(688+i));
            Vec p = c.p + (v + Vec{0,-.38f}) * (8+age*29);
            float a = sinf(age*3.14159f)*intensity(q);
            layer(c.z).stream([&](float u){return p+v*(4*u);},
                             .45f,1.f+hash(i),a*1.3f,0,7);
        }
    }
    void frame(float time) {
        t=time;
        float f = sat(t/.81f);
        top = rising ? 2.108f*(1-powf(1-f,1.38f)) : 1;
        tail = rising ? .033f*t + 2.01f*ease((t-.663f)/.371f)
                      : 1-.997f*ease((t+.019f)/.286f)+.97f*ease((t-.572f)/.234f);
        detonate = ease((t-(rising?.779f:.57f))/.084f);
        if (!rising) swim();
        spine();
        if (rising) crown(); else strike();
        sparks();
        auto p=path(top).p;
        if(rising) back.develop(t,true,p,detonate);
        front.develop(t,rising,p,detonate);
        eye();
    }
};
} // namespace

int main(int argc, char** argv) {
    if (argc!=3) return 1;
    bool rise=std::atoi(argv[1]), proof=std::atoi(argv[2]);
    Dragon dragon(rise);
    int n=8, cols=proof?3:n;
    int w=dragon.w, h=dragon.h, count=w*h*cols*cols;
    std::vector<RGBA> sheet(count*(rise&&!proof?2:1));
    std::array<int,9> keys=rise ? std::array<int,9>{6,12,19,25,33,39,47,51,57}
                               : std::array<int,9>{12,16,19,22,24,27,30,33,36};
    for(int f=0,k=0;f<n*n;f++) {
        dragon.frame(float(f)/(n*n-1));
        if(proof && (k==9 || keys[k]!=f)) continue;
        for(int y=0; y<h; ++y) for(int x=0;x<w;++x) {
            int id = ((k/cols)*h+y)*w*cols + (k%cols)*w+x;
            auto a = dragon.front.pixel(x,y);
            auto b = rise?dragon.back.pixel(x,y):RGBA{};
            if(proof) {
                auto mix = [&](int i,int j,int base) {
                    return uint8_t(lerp(lerp(base,j,b.a/255.f),i,a.a/255.f));
                };
                sheet[id]={mix(a.r,b.r,17),mix(a.g,b.g,36),mix(a.b,b.b,40),255};
            } else {
                if(rise) sheet[id]=b;
                sheet[id+(rise?count:0)]=a;
            }
        }
        ++k;
    }
    return std::fwrite(sheet.data(),sizeof(RGBA),sheet.size(),stdout)==sheet.size()?0:2;
}
