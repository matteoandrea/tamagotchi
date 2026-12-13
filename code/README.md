# 🐾 code/ — como ver o amuleto rodando

```
tamagotchi/   núcleo: ⚡🔥💗, decaimento, carinho, mensagens (31 + 24 + 5 testes)
ui/           arte: leitor dos .pack, Scene animada, Canvas, glifos, tingimento (40 testes)
app/          lógica e telas: gestos, páginas, reações, mensagens, hora do dia, rede pura (77 testes)
simulator/    o mesmo Amulet no PC (janela SDL, mouse no lugar do dedo)
firmware/     o mesmo Amulet no T-Watch S3 (drivers + laço principal)
```

## No PC (emulador)
```bash
cd code/simulator
cargo run --release -- fox          # você vê a raposa (relógio da coelhinha). `bunny` = relógio da raposa
cargo run --release -- fox --eco    # o carinho que você manda "volta" 1,5 s depois
cargo run --release -- fox --fresh  # ignora o estado salvo
cargo run --release -- fox --hora 21 # começa às 21 h locais (para ver a noite)
```
| Mouse (botão esquerdo) | |
|---|---|
| toque | cafuné (corações) |
| toque duplo | beijo |
| segurar | abraço (corações enquanto segura) |
| arrastar p/ a esquerda | segunda tela **Eu** → **MENSAGEM** → **AJUDA** (o que cada toque faz) |
| arrastar p/ a direita | volta uma tela |
| na tela **MENSAGEM**: tocar numa frase | envia (uma a cada 2 s) |
| na tela **Eu**: arrastar ⚡ ou 🔥 **na vertical** | muda o seu status (publica 0,9 s depois de parar). Deslizar na horizontal, mesmo começando numa barra, só troca de tela |
| na tela **Eu**: encostar numa barra | leva a barra até ali |

| Teclado | |
|---|---|
| Espaço | tecla física (liga/desliga a tela) |
| E / F / C (+Shift) | muda ⚡ 🔥 💗 do bichinho do OUTRO |
| 1 / 2 / 3 | o outro me faz cafuné / abraço / beijo (acende a tela, vibra, aviso) |
| 4 / 5 / 6 | o outro me manda "Saudade" / "Te amo" / "Boa noite" (cartão grande por 7 s) |
| T (+Shift) | avança o tempo 1 h (8 h): o cenário muda com a hora e os status decaem |
| B | muda a bateria mostrada |
| Esc | sair |

A tela apaga sozinha em 25 s sem toque. Seu estado (⚡🔥💗 da tela **Eu**) fica salvo em
`/tmp/amuleto-sim-<bicho>.json` e é restaurado, já com o decaimento do tempo que passou.

Capturas sem janela (para conferir o visual): `cargo run --release --example snap -- /pasta fox`.

## No relógio
Precisa de `source ~/export-esp.sh` no terminal.
```bash
cd code/firmware
./flash-watch.sh /dev/ttyACM0 coelhinha   # compila, grava o firmware e a arte (a raposa) no relógio da coelhinha
./flash-watch.sh /dev/ttyACM1 raposa      # o outro relógio (mostra a coelhinha)
espflash monitor --port /dev/ttyACM0      # logs (toque, tecla, rede, quadros por segundo)
```
Com dois relógios na USB, sempre passe a porta (`ls /dev/serial/by-id/` mostra o MAC de cada um).
`./flash-assets.sh fox|bunny [porta]` regrava só a arte.

### Rede: para as mensagens e carinhos irem para o OUTRO relógio
1. Crie a conta no **HiveMQ Cloud** (cluster grátis), um usuário MQTT e anote o host (`xxxx.s1.eu.hivemq.cloud`).
2. `cp config.example.toml config.toml` e preencha Wi-Fi (2,4 GHz) e MQTT. Esse arquivo fica **fora do git**.
   Cada relógio pode ter o **seu** usuário/senha MQTT: grave um, troque o `config.toml`, grave o outro.
3. Rode `./flash-watch.sh` de novo para cada relógio. No log aparecem `Wi-Fi: conectado`, `MQTT: conectado` e
   `o outro está online`.

Tópicos (cada relógio publica nos seus e assina os do outro): `amuleto/<dono>/estado` (retido), `…/carinho`,
`…/mensagem` (QoS 1) e `…/online` (retido; o Last Will publica "offline"). Sem `config.toml` o relógio
funciona em **modo demonstração**: nada sai dele, o "outro" é simulado.

Na demonstração, segurar a tecla troca o estado do outro por uma lista (dormindo, fogo, apaixonada…).

### Se algo estiver estranho
| Sintoma | Causa provável |
|---|---|
| tela vermelha com "nao achei a arte" | rode `./flash-assets.sh fox` |
| toque espelhado/trocado | ajuste `SWAP_XY`/`MIRROR_X`/`MIRROR_Y` em `firmware/src/hw/touch.rs` (hoje: espelhado nos dois eixos) |
| `espflash` pede para escolher a porta / "not a terminal" | há dois relógios: passe `--port /dev/ttyACMx` (use `flash-watch.sh`) |
| `rede: sem config.toml` | normal sem rede; copie `config.example.toml` para `config.toml` |
| sem vibração | log `DRV2605 não respondeu`; confira o BLDO2 em `hw/pmu.rs` |
| `bateria: None%` | o AXP2101 não detectou bateria (status1 bit 3 = 0): confira o conector |
| tela apagou sozinha | é o timeout de 25 s; toque ou aperte a tecla |
| cenário com hora errada | o fuso vem do PC que compilou (`date +%z`) e a hora do RTC/compilação; o NTP corrige na fase de rede |
| tela mais escura de noite | é de propósito: o brilho acompanha a hora (35% de madrugada, 100% de dia) |
