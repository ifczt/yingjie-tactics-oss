// Effekseer 1.80.8 offline sprite renderer. Input coordinates: 100 units per tile,
// Y up. Z is a custom material channel (layer * 16 + brush + random phase).
#include <Effekseer.h>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <stdexcept>
#include <vector>
using namespace Effekseer;

struct Bake : SpriteRenderer {
    std::vector<uint8_t> bytes;
    void word(int n) {
        if (n < -32768 || n > 65535) throw std::overflow_error("out of range");
        bytes.push_back(n & 255);
        bytes.push_back((n >> 8) & 255);
    }
    void coord(float x) {
        if (!std::isfinite(x) || std::abs(x) >= 800) throw std::overflow_error("sprite > 8 tiles");
        word(std::lround(x * 40.96f)); // signed 4.12 in tiles
    }
    void Rendering(const NodeParameter&, const InstanceParameter& sprite, void*) override {
        auto m = sprite.SRTMatrix43;
        auto p = m.GetTranslation();
        auto col = sprite.Colors[0];
        float z = p.GetZ();
        if (!(z >= 0 && z < 128)) throw std::runtime_error("invalid layer");
        auto byte = [](float x) { return (uint8_t)std::lround(std::clamp(x,0.f,1.f)*255.f); };
        bytes.insert(bytes.end(), {uint8_t(z),byte(z-floorf(z)),byte(sprite.ParticleTimes[0]),
            col.R,col.G,col.B,col.A,byte(sprite.ParticleTimes[1])});
        coord(p.GetX()); coord(-p.GetY());
        coord(m.X.GetX() * .5f); coord(-m.Y.GetX() * .5f);
        coord(-m.X.GetY() * .5f); coord(m.Y.GetY() * .5f);
    }
};

int main(int argc, char** argv) {
    if (argc != 4) return 2;
    std::ifstream in(argv[1], std::ios::binary);
    std::vector<char> source((std::istreambuf_iterator<char>(in)), {});
    auto manager = Manager::Create(2048);
    auto bake = MakeRefPtr<Bake>();
    manager->SetSpriteRenderer(bake);
    auto effect = Effect::Create(manager,source.data(),int32_t(source.size()),1.f);
    if (!effect) return 3;
    auto h = manager->Play(effect,0,0,0);
    manager->SetRandomSeed(h,7319);
    // Frame offsets count sprites, followed by 20-byte sprite records.
    int n = std::stoi(argv[3]);
    bake->word(n);
    int base = 2*(n+2), peak = 0;
    bake->bytes.resize(base);
    for (int i=0;i<=n;i++) {
        int begin = (bake->bytes.size()-base)/20;
        if (begin>65535) return 4;
        bake->bytes[i*2+2] = begin & 255;
        bake->bytes[i*2+3] = begin >> 8;
        if (i==n) break;
        manager->Update(i ? 1.f : 0.f);
        manager->Draw();
        peak=std::max(peak,int((bake->bytes.size()-base)/20)-begin);
    }
    if (!peak) return 5;
    std::cout << argv[1] << "  frames=" << n << "  peak=" << peak << "  bytes=" << bake->bytes.size() << "\n";
    std::ofstream out(argv[2],std::ios::binary);
    out.write((const char*)bake->bytes.data(),bake->bytes.size());
    return out ? 0 : 6;
}
