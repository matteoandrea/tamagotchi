#!/usr/bin/env python3
"""Exporta as cenas do artefato (art/source/ambientes.html) para o relógio.

Dois tipos de arquivo por bicho (formatos em art/README.md):
  <bicho>_bg.pack      TMGP: 125 quadros de FUNDO (sem o bichinho), RGB565 + zlib
  <bicho>_sprites.pack TMSP: o bichinho com transparência, em vários instantes do ciclo
                       de animação (respirar, piscar, orelha, rabo), por "rosto" distinto

Uso:  python3 art/export.py bg|sprites|all [fox|bunny ...] [--ss 3]

Como funciona: um harness HTML (o artefato + um script) monta uma folha de telas,
o Firefox headless tira o screenshot em alta resolução (ss x), o PIL reduz.
Transparência: cada sprite é renderizado sobre PRETO e sobre BRANCO.
  preto  = alfa * cor        (cor "premultiplicada", pronta para somar ao fundo)
  branco = alfa * cor + (1-alfa) * 255   =>   alfa = 255 - (branco - preto)
Reduzir já a imagem premultiplicada é o jeito certo (não cria halo nas bordas).
"""
import hashlib, json, os, shutil, signal, struct, subprocess, sys, tempfile, time, zlib
from pathlib import Path
from PIL import Image, ImageChops

ROOT = Path(__file__).resolve().parent
SRC = ROOT / "source" / "ambientes.html"
OUT = ROOT / "out"
W = H = 240
SCENE = {"fox": 0, "bunny": 0}          # qual versão do cenário de cada bicho

# região fixa (em pixels da tela 240x240) onde o bichinho se mexe
RX, RY, RW, RH = 40, 80, 160, 160
# ciclo de 3200 ms; instantes (ms) e quanto cada quadro fica na tela
PHASES = [0, 400, 800, 1200, 1600, 2000, 2400, 2800, 3000]
DURS = [400, 400, 400, 400, 400, 400, 400, 200, 200]
assert sum(DURS) == 3200 and len(PHASES) == len(DURS)

BOOT = r"""
<style>*{box-sizing:border-box}html,body{margin:0;background:#000}</style>
<script>
(function(){
const S=window.SPEC,ss=S.ss,sp=S.sp,NS='http://www.w3.org/2000/svg';
document.querySelector('.wrap').remove();
document.querySelectorAll('link,.controls').forEach(n=>n.remove());

// Regras de rosto = decisões de 2026-12-10 (DIAGRAMA-ESTADOS.md):
//  camadas se somam (⚡ pose, 🔥 efeitos, 💗 rosto); prioridade 💗 > 🔥 > ⚡ só em empate;
//  ⚡1 = paradinho dormindo, olhos fechados, sem olhar/boca "de fogo";
//  💗 baixo (1–2) manda no rosto (❓ ainda em aberto).
function faceRules(p){
  let o={};
  if(p.c===1)o={eyes:'sad',mouth:'sad',earDroop:.8};
  else if(p.c===2)o={mouth:'flat',earDroop:.4};
  else if(p.c===4)o={mouth:'open',blushOp:.85};
  else if(p.c===5)o={eyes:'heart',mouth:'open',blushOp:.95};
  if(p.f>=4&&p.c>=3&&p.e>=2)o={...o,eyes:'vamp',mouth:p.f===5?'bite':'smirk',blushOp:1};
  else if(p.f>=4)o={...o,blushOp:Math.max(o.blushOp||0,1)};
  if(p.e===1)o={...o,eyes:'closed',mouth:o.mouth==='bite'||o.mouth==='smirk'?'smile':o.mouth};
  else if(p.e===2&&!o.eyes)o.eyes='half';
  return o;
}

const sheet=document.createElement('div');
sheet.style.cssText=`position:absolute;left:0;top:0;width:${S.sheetPx}px;height:${S.sheetPx}px;background:#000`;
document.body.appendChild(sheet);
function tile(i,cols,vb,px,bg,html,data){
  const s=document.createElementNS(NS,'svg');
  s.setAttribute('viewBox',vb);s.setAttribute('width',px);s.setAttribute('height',px);
  s.style.cssText=`position:absolute;left:${(i%cols)*px}px;top:${Math.floor(i/cols)*px}px;display:block;background:${bg}`;
  Object.assign(s.dataset,data);s.innerHTML=html;sheet.appendChild(s);
}
const TF='translate(64 98) scale(.56)';   // onde o bicho fica na cena (igual ao artefato)

if(S.mode==='bg'){
  const fn=SCENES[sp][S.k].fn;let i=0;
  for(let f=1;f<=5;f++)for(let c=1;c<=5;c++){
    const sc=fn({e:S.e,f,c});
    tile(i++,5,'0 0 240 240',240*ss,'#000',`<defs>${sc.d}</defs>${sc.b}${sc.f}`,{t:1400,sleep:'0'});
  }
}else{
  S.tiles.forEach((T,i)=>tile(i,8,`${S.rx} ${S.ry} ${S.rw} ${S.rh}`,S.rw*ss,T.bg,
    charSVG(sp,faceRules({e:T.e,f:T.f,c:T.c}),TF),{t:T.t,sleep:T.sleep?'1':'0'}));
}

// Congela as animações CSS. Nos sprites, o ciclo vira 3200 ms (todos os períodos
// passam a dividir 3200, então o loop fecha sem salto) e, dormindo, só respira.
document.getAnimations().forEach(a=>{
  const el=a.effect.target,svg=el.closest('svg'),t=+svg.dataset.t,sleepy=svg.dataset.sleep==='1';
  a.pause();
  if(S.mode==='sprite'){
    const d=a.effect.getTiming().duration;
    a.effect.updateTiming({duration:d>=2400?3200:1600});
    const keep=!sleepy||el.classList.contains('br')||el.classList.contains('bob');
    a.currentTime=keep?t:0;
  }else a.currentTime=t;
});
})();
</script>
"""

def build_harness(dst: Path, spec: dict):
    html = SRC.read_text(encoding="utf-8").rstrip()
    dst.write_text(html + f"\n<script>window.SPEC={json.dumps(spec)};</script>\n" + BOOT + "\n</body></html>\n",
                   encoding="utf-8")

def shoot(harness: Path, png: Path, size: int, profile: Path):
    """Um Firefox NOVO por folha (perfil descartável). Espera o PNG estabilizar e encerra
    só o processo que NÓS abrimos (o Firefox às vezes não sai sozinho)."""
    shutil.rmtree(profile, ignore_errors=True); profile.mkdir(parents=True)
    cmd = ["firefox", "--headless", "--no-remote", "--profile", str(profile),
           "--screenshot", str(png), f"--window-size={size},{size}", f"file://{harness}"]
    if png.exists():
        png.unlink()
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    t0, last = time.time(), -1
    try:
        while time.time() - t0 < 300:
            if p.poll() is not None:
                break
            if png.exists():
                sz = png.stat().st_size
                if sz > 0 and sz == last:
                    break
                last = sz
            time.sleep(1.0)
    finally:
        if p.poll() is None:
            os.killpg(p.pid, signal.SIGTERM)
            try:
                p.wait(timeout=10)
            except subprocess.TimeoutExpired:
                os.killpg(p.pid, signal.SIGKILL)
    if not png.exists() or png.stat().st_size == 0:
        raise RuntimeError("firefox não gerou o screenshot")

# ---------- conversão de cor ----------
BAYER4 = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]]
_BAYER = {}
def bayer_img(size):
    if size not in _BAYER:
        im = Image.new("L", size); px = im.load()
        for y in range(size[1]):
            for x in range(size[0]):
                px[x, y] = BAYER4[y % 4][x % 4]
        _BAYER[size] = im
    return _BAYER[size]

def to_rgb565_be(img: Image.Image, dither: bool) -> bytes:
    """RGB888 -> RGB565 big-endian (o padrão de ImageRaw<Rgb565>). Dithering ordenado 4x4
    some o banding dos céus; nos sprites fica desligado (cor chapada, borda limpa)."""
    r, g, b = img.convert("RGB").split()
    def q(ch, step):
        if dither:
            s = ImageChops.add(ch, bayer_img(ch.size).point(lambda v: v * step // 16))
            return s.point(lambda v: min(255, (v // step) * step))
        return ch
    r, g, b = q(r, 8), q(g, 4), q(b, 8)
    rb, gb, bb = r.tobytes(), g.tobytes(), b.tobytes()
    out = bytearray(len(rb) * 2)
    for i in range(len(rb)):
        v = ((rb[i] >> 3) << 11) | ((gb[i] >> 2) << 5) | (bb[i] >> 3)
        out[2 * i] = v >> 8
        out[2 * i + 1] = v & 0xFF
    return bytes(out)

def write_table_pack(path: Path, header: bytes, blobs: list):
    off = len(header) + 8 * len(blobs)
    table = b""
    for bl in blobs:
        table += struct.pack("<II", off, len(bl)); off += len(bl)
    path.write_bytes(header + table + b"".join(blobs))
    return path.stat().st_size

# ---------- fundos ----------
def export_bg(sp, ss, work, profile):
    k = SCENE[sp]
    (OUT / f"{sp}_bg").mkdir(parents=True, exist_ok=True)
    frames = [None] * 125
    for e in range(1, 6):
        spec = dict(mode="bg", sp=sp, k=k, e=e, ss=ss, sheetPx=240 * ss * 5)
        h = work / "bg.html"; build_harness(h, spec)
        png = work / f"{sp}-bg-e{e}.png"
        print(f"[{sp} fundo] ⚡{e}: folha {spec['sheetPx']}px", flush=True)
        shoot(h, png, spec["sheetPx"], profile)
        sheet = Image.open(png).convert("RGB"); T = 240 * ss
        for f in range(1, 6):
            for c in range(1, 6):
                tile_img = sheet.crop(((c - 1) * T, (f - 1) * T, c * T, f * T)).resize((W, H), Image.LANCZOS)
                idx = (e - 1) * 25 + (f - 1) * 5 + (c - 1)
                tile_img.save(OUT / f"{sp}_bg" / f"{idx:03d}_e{e}f{f}c{c}.png")
                frames[idx] = to_rgb565_be(tile_img, dither=True)
    blobs = [zlib.compress(fr, 9) for fr in frames]
    size = write_table_pack(OUT / f"{sp}_bg.pack", b"TMGP" + struct.pack("<HHH", len(blobs), W, H), blobs)
    print(f"[{sp} fundo] {size/1e6:.2f} MB ({size//len(blobs)/1e3:.1f} KB/quadro)")
    return {"frames": len(blobs), "pack_bytes": size}

# ---------- sprites ----------
def render_tiles(sp, tiles, ss, work, profile):
    """tiles: lista de dicts (e,f,c,t,bg,sleep). Devolve as imagens reduzidas, na mesma ordem."""
    imgs = []
    per = 64
    for n in range(0, len(tiles), per):
        chunk = tiles[n:n + per]
        px = RW * ss
        spec = dict(mode="sprite", sp=sp, ss=ss, sheetPx=px * 8, rx=RX, ry=RY, rw=RW, rh=RH, tiles=chunk)
        h = work / "spr.html"; build_harness(h, spec)
        png = work / "spr.png"
        print(f"[{sp} sprites] folha {n // per + 1}/{(len(tiles) + per - 1) // per} ({len(chunk)} telas)", flush=True)
        shoot(h, png, spec["sheetPx"], profile)
        sheet = Image.open(png).convert("RGB")
        for i in range(len(chunk)):
            x, y = (i % 8) * px, (i // 8) * px
            imgs.append(sheet.crop((x, y, x + px, y + px)).resize((RW, RH), Image.LANCZOS))
    return imgs

def split_alpha(black, white):
    diff = ImageChops.subtract(white, black).convert("L")     # (1-alfa)*255
    return black, ImageChops.invert(diff)                       # cor premultiplicada, alfa

def export_sprites(sp, ss, work, profile):
    (OUT / f"{sp}_sprites").mkdir(parents=True, exist_ok=True)
    # 1) fase 0 de todos os 125 estados -> descobre quantos rostos distintos existem
    states = [(e, f, c) for e in range(1, 6) for f in range(1, 6) for c in range(1, 6)]
    tiles = []
    for (e, f, c) in states:
        for bg in ("#000", "#fff"):
            tiles.append(dict(e=e, f=f, c=c, t=0, bg=bg, sleep=(e == 1)))
    imgs = render_tiles(sp, tiles, ss, work, profile)
    face_of, reps, seen = [], [], {}
    for i, st in enumerate(states):
        color, alpha = split_alpha(imgs[2 * i], imgs[2 * i + 1])
        key = hashlib.sha1(color.tobytes() + alpha.tobytes()).hexdigest()
        if key not in seen:
            seen[key] = len(reps); reps.append(st)
        face_of.append(seen[key])
    print(f"[{sp} sprites] {len(reps)} rostos distintos em 125 estados", flush=True)
    # 2) todas as fases de cada rosto
    tiles = []
    for (e, f, c) in reps:
        for t in PHASES:
            for bg in ("#000", "#fff"):
                tiles.append(dict(e=e, f=f, c=c, t=t, bg=bg, sleep=(e == 1)))
    imgs = render_tiles(sp, tiles, ss, work, profile)
    blobs, n = [], 0
    for fi, st in enumerate(reps):
        for pi, t in enumerate(PHASES):
            color, alpha = split_alpha(imgs[n], imgs[n + 1]); n += 2
            Image.merge("RGBA", (*color.split(), alpha)).save(OUT / f"{sp}_sprites" / f"face{fi:02d}_p{pi}.png")
            raw = to_rgb565_be(color, dither=False) + alpha.tobytes()
            blobs.append(zlib.compress(raw, 9))
    header = (b"TMSP" + struct.pack("<7H", 125, len(reps), len(PHASES), RX, RY, RW, RH)
              + bytes(face_of) + struct.pack(f"<{len(DURS)}H", *DURS))
    size = write_table_pack(OUT / f"{sp}_sprites.pack", header, blobs)
    print(f"[{sp} sprites] {size/1e6:.2f} MB ({len(reps)} rostos x {len(PHASES)} fases)")
    return {"faces": len(reps), "phases": len(PHASES), "pack_bytes": size, "face_of_state": face_of}

def main():
    args = sys.argv[1:]
    ss = 3
    if "--ss" in args:
        i = args.index("--ss"); ss = int(args[i + 1]); del args[i:i + 2]
    mode = args[0] if args else "all"
    animals = args[1:] or ["fox", "bunny"]
    OUT.mkdir(exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="amuleto-")); profile = work / "ff"
    mf = OUT / "manifest.json"
    manifest = json.loads(mf.read_text()) if mf.exists() else {}
    try:
        for sp in animals:
            m = manifest.setdefault(sp, {})
            if mode in ("bg", "all"):
                m["bg"] = export_bg(sp, ss, work, profile)
            if mode in ("sprites", "all"):
                m["sprites"] = export_sprites(sp, ss, work, profile)
            mf.write_text(json.dumps(manifest, indent=1))
    finally:
        shutil.rmtree(work, ignore_errors=True)

if __name__ == "__main__":
    main()
