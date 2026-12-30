// Dumps the original C++ simulation, so that the Rust port can be compared with it.
// Built by build.ps1. FIRING_ORDER_SRC is the path of the original firing-order.cpp, which is not in this repository.
//
//   ref golden                              component values as text (tests/golden.txt)
//   ref auto <n> <mic> <seconds> <out.f32>  the auto-driver, as --render does
//   ref hold <n> <mic> <out.f32>            a game driving the engine through hold()
#define FIRING_ORDER_NO_APP
#include FIRING_ORDER_SRC

static void bits(const char* name, double x) {
    uint64_t b; std::memcpy(&b, &x, 8);
    std::printf("%s %016llx\n", name, static_cast<unsigned long long>(b));
}

static void golden() {
    { Rng r; for (int i = 0; i < 64; ++i) std::printf("rng %016llx\n", static_cast<unsigned long long>(r.next())); }
    { Rng r; for (int i = 0; i < 64; ++i) bits("gauss", r.gauss()); }
    { Rng r; OnePole lo, hi; lo.set(1000); hi.set(35);
      for (int i = 0; i < 2000; ++i) { const double x = r.bi(), a = lo.lp(x), b = hi.hp(x); if (i % 50 == 0) { bits("onepole", a); bits("onepole", b); } } }
    { Rng r; Biquad band, low; band.bandpass(850, 2.2, SR); low.lowpass(620, 0.6, RATE);
      for (int i = 0; i < 2000; ++i) { const double x = r.bi(), a = band.run(x), b = low.run(x); if (i % 50 == 0) { bits("biquad", a); bits("biquad", b); } } }
    { Rng r; Delay d; d.init(100);
      for (int i = 0; i < 2000; ++i) { d.write(r.bi()); const double x = d.read(1 + 90 * r.uni()); if (i % 50 == 0) bits("delay", x); } }
    { Rng r; Pipe p; p.init(1.3, 0.0038, 546.25, 0.40, 8000, 0.97, 0.9);
      for (int i = 0; i < 6000; ++i) {
          p.arrive(0.9 + 0.1 * r.uni(), 0.8);
          p.send(0.5 * p.outB + 20000 * r.bi(), -0.8 * p.outF);
          if (i % 100 == 0) { bits("pipe", p.outF); bits("pipe", p.outB); bits("pipe", p.shF); }
      } }
    { Rng r;
      for (int i = 0; i < 300; ++i) {
          const double q = r.uni(), pc = 20000 + 4e6 * q * q, tc = 300 + 2000 * r.uni(), v = 5e-5 + 8e-4 * r.uni();
          const double pp = 5000 + 3e5 * r.uni(), tp = 300 + 600 * r.uni(), z = 1e4 + 3e5 * r.uni(), a = 1e-3 * r.uni();
          double u = 0; const double m = valveFlow(pc, tc, v, pp, tp, z, a, u);
          bits("valve", m); bits("valve", u);
      } }
}

static int save(const char* path, const std::vector<float>& all) {
    FILE* f = std::fopen(path, "wb"); if (!f) return 1;
    std::fwrite(all.data(), sizeof(float), all.size(), f); std::fclose(f); return 0;
}

static int autoRender(const EngineSpec& spec, int mic, double seconds, const char* path) {
    Engine e(spec); Studio st; AutoDriver d; st.mic = mic; st.volume = 0.9; e.start();
    const int block = 256; std::vector<float> buf(block * 2), all; const long total = static_cast<long>(seconds * RATE);
    for (long i = 0; i < total; i += block) {
        d.drive(e, block / static_cast<double>(RATE));
        const double left = static_cast<double>(total - i) / RATE;
        st.render(e, buf.data(), block, clampd(left / 0.6, 0, 1), clampd((left - block / (double)RATE) / 0.6, 0, 1));
        all.insert(all.end(), buf.begin(), buf.end());
    }
    return save(path, all);
}

static int holdRender(const EngineSpec& spec, int mic, const char* path) {
    Engine e(spec, true, 3); Studio st; st.mic = mic; e.warmStart();
    std::vector<float> buf(800 * 2), all;
    for (int u = 0; u < 330; ++u) {
        if (u < 240) {
            const double sweep = 0.5 - 0.5 * std::cos(2 * PI * u / 150);
            e.hold(spec.idle + (spec.redline - spec.idle) * 0.95 * sweep, u % 90 < 45 ? 0.9 : 0.1, u % 50 > 46, true, 1.0 / 60);
        }
        if (u == 60) e.click();
        if (u == 120) e.setFiring(0, false);
        if (u == 180) e.setFiring(0, true);
        if (u == 240) { e.release(); e.setThrottle(0); }
        if (u == 290) e.toggleIgnition();
        st.render(e, buf.data(), 800);
        all.insert(all.end(), buf.begin(), buf.end());
    }
    return save(path, all);
}

int main(int argc, char** argv) {
    const std::string cmd = argc > 1 ? argv[1] : "";
    if (cmd == "golden") { golden(); return 0; }
    const auto specs = makeEngines();
    const size_t n = argc > 2 ? static_cast<size_t>(std::atoi(argv[2])) : 0;
    if (n < 1 || n > specs.size()) return 2;
    if (cmd == "auto" && argc == 6) return autoRender(specs[n - 1], std::atoi(argv[3]), std::atof(argv[4]), argv[5]);
    if (cmd == "hold" && argc == 5) return holdRender(specs[n - 1], std::atoi(argv[3]), argv[4]);
    return 2;
}
