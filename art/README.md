# 🎨 art/ — fundos e bichinhos animados para o relógio

Gerado por `python3 art/export.py bg|sprites|all [fox|bunny] [--ss 3]` a partir de
`art/source/ambientes.html` (cópia do artefato https://claude.ai/artifact/PoCiSrEccWXKcc5E5r8AVC).
Precisa só de Firefox e PIL. As cópias usadas pelo código ficam em `code/ui/assets/`.

## O que existe (por bicho)
| Arquivo | Tamanho | Conteúdo |
|---|---|---|
| `<bicho>_bg.pack` (TMGP) | fox 5,9 MB · bunny 6,9 MB | 125 fundos 240×240, **sem** o bichinho |
| `<bicho>_sprites.pack` (TMSP) | fox 2,2 MB · bunny 1,7 MB | o bichinho com transparência: ~22 rostos × 9 fases |
| `out/<bicho>_bg/*.png`, `out/<bicho>_sprites/*.png` | | prévias para olhar no PC |

Cada amuleto mostra o bicho do **outro**: o firmware da coelhinha embute `fox_*`, o da raposa `bunny_*`
(8,1 e 8,6 MB). Os dois juntos não cabem com folga nos 16 MB de flash.

## Índice do estado
`idx = (e-1)*25 + (f-1)*5 + (c-1)` com e=⚡, f=🔥, c=💗, cada um de **1 a 5**.

## TMGP — fundos (inteiros little-endian)
```
"TMGP" | count u16 | width u16 | height u16 | count × { offset u32, len u32 } | dados
quadro = zlib( RGB565 big-endian, width*height*2 bytes )
```

## TMSP — sprites
```
"TMSP" | states u16 | faces u16 | phases u16 | x u16 | y u16 | w u16 | h u16
       | states × face_id u8          (qual rosto cada estado usa)
       | phases × duração_ms u16      (quanto cada fase fica na tela; soma = 3200)
       | faces·phases × { offset u32, len u32 }   (índice = face*phases + phase)
       | dados
sprite = zlib( cor w*h*2 bytes (RGB565 BE, PREMULTIPLICADA) ++ alfa w*h bytes )
```
Região do bichinho: x=40 y=80 w=160 h=160 (pixels da tela). Mistura com o fundo, canal a canal:
`saída = sprite + fundo × (255 − alfa) / 255`.

Como saiu a transparência: o sprite é renderizado sobre preto e sobre branco;
`preto = alfa·cor` (a cor premultiplicada) e `alfa = 255 − (branco − preto)`.
Reduzir a imagem já premultiplicada evita o halo nas bordas.

## Animação
Ciclo de 3200 ms, 9 fases (respirar, piscar, orelha, rabo; todos os períodos do artefato foram
ajustados para dividir 3200, então o loop fecha sem salto). **Com ⚡1 o bicho só respira**
(paradinho dormindo). O fundo é estático: chamas, pétalas e morcegos ficam congelados; o
movimento deles vem depois, por código (Zzz, corações subindo, etc.).

## Regras de rosto (decisões de 2026-12-10, ver `DIAGRAMA-ESTADOS.md`)
- Camadas se somam: ⚡ pose · 🔥 efeitos · 💗 rosto. Prioridade em empate: 💗 > 🔥 > ⚡.
- ⚡1 = paradinho dormindo, olhos fechados; 🔥 só vira bochecha corada e luz, nunca olhar/boca.
- ❓ 💗1–2 com 🔥4–5: o 💗 manda no rosto e o 🔥 só aparece no cenário e na bochecha.
  Para mudar, edite `faceRules` em `export.py` e rode de novo.
