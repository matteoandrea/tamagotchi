# 🛠️ Plano: amuleto completo rodando no T-Watch S3

> Criado em 2026-12-10. Parte do que existe hoje: núcleo `tamagotchi` (estado, decaimento, mensagens, 31+24 testes),
> `ui` (leitor de `.pack`, `Scene` animada, 29 testes), `simulator` (animação no PC) e `firmware` que já
> acende a tela (ST7789, pinos 12/13/18/38/45, cores invertidas) e desenha o "sol".
> Legenda: ✅ feito · 🟡 suposição a verificar no aparelho · ❓ decisão sua.

## ✅ Status em 2026-12-13 (leia primeiro)
**M1 · Bichinho local está pronto e rodando no emulador e no relógio** (decisão do aluno: o Professor escreve tudo).

| Fase | Estado |
|---|---|
| B · Scene no relógio | ✅ PSRAM OPI 8 MB, partições `bg`/`sprites` mapeadas (mmap), SPI 40 MHz com DMA. Medido: redesenho da região ~37 ms, troca de estado ~40 ms, fundo cheio ~70 ms |
| C · I2C, toque, tecla, energia, vibração | ✅ código escrito e rodando (scan, AXP2101, FT6336, DRV2605). 🟡 **falta você conferir no relógio**: orientação do toque, vibração, tecla (longa = demo). Bateria: `None` (o AXP2101 não detectou bateria neste aparelho) |
| D · `app` (gestos, páginas, prioridades) | ✅ 46 testes; simulador usa o mesmo `Amulet` |
| E · overlays e segunda tela | ✅ corações, Zzz, aviso "recebi", barras ⚡🔥 arrastáveis, 💗 só leitura. Falta: prévia do meu bicho, transição deslizante |
| F · persistência | 🟡 estado salvo em NVS com debounce e restaurado com o tempo decorrido (`restore_*`). **Falta o RTC** (PCF8563 em 0x51 existe) para o tempo valer entre reinícios, e NTP |
| A · arte extra (reações dedicadas, ícones) | ⬜ não feito: as reações v1 usam o rosto de 💗5 + partículas |
| **Extra · hora do dia** | ✅ cenário tingido por hora (amanhecer quente, entardecer laranja, noite azul) e brilho da tela que baixa à noite. Hora = RTC (acertado uma vez com a hora da compilação) + fuso do PC. 🟡 a arte base já tem lua: dia/noite de verdade pedem fundos novos (fase A) |
| **Extra · mensagens** | ✅ 3ª tela com 6 frases prontas (Saudade, Te amo, Bom dia, Boa noite, Pensando em você, Me liga!), cartão grande ao receber. Formato `TextMessage` versionado no núcleo. Tópico MQTT a criar na fase G: `…/mensagem` (QoS 1) |
| G · Wi-Fi/NTP/MQTT | 🟡 **escrito, falta testar com credenciais.** `app::net` (tópicos, mensagens, descarte de repetidas: 13 testes no PC) e `firmware/src/net.rs` (Wi-Fi, SNTP, MQTT/TLS com sessão persistente, Last Will, fila offline) compilam. Falta você criar `firmware/config.toml` (Wi-Fi + conta HiveMQ) |
| **Extra · tela de ajuda** | ✅ 4ª página: o que cada toque faz |
| **Extra · ajustes** | ✅ 5ª página (deslizar da ajuda): **Wi-Fi** (busca, teclado, esquecer rede), **Tela e hora** (tempo de tela 10/25/60 s, brilho auto/25/50/100, cenário pela hora ou sempre dia, fuso UTC-12…+14), **Avisos** (vibração tudo/só receber/desligada, horário de silêncio, testar), **Informações** (bateria, rede, broker, memória), **Avançado** (recomeçar bichinho, restaurar ajustes, reiniciar; todos pedem 2º toque). `Settings` versionado em NVS; o fuso deixou de ser global. 🟡 falta testar no relógio: busca/conexão Wi-Fi e o teclado |
| H · sono profundo | ⬜ depende da G |
| I · polimento · J · prova final | ⬜ |

Decisões fechadas nesta sessão: ❓1 (quem escreve) = **o Professor escreve tudo**; gestos: toque = cafuné, duplo = beijo, segurar = abraço;
tecla curta = liga/desliga a tela; tela apaga em 25 s; estado do outro por enquanto vem de uma lista de demonstração (tecla longa).

## 0. Resultado final (o que "pronto" quer dizer)
1. O relógio mostra o bichinho do outro **animado**, no cenário certo, conforme ⚡🔥💗 que chegam pela internet.
2. **Toque** faz carinho (vibra no outro lado, anima aqui); toque duplo = beijo; segurar = abraço.
3. **Segunda tela** (swipe): barras de ⚡ e 🔥 que você ajusta com o dedo; 💗 só para ver. O que você ajusta é publicado.
4. O estado **decai sozinho**, sobrevive ao sono e a reinício, e funciona sem Wi-Fi (carinhos ficam em fila).
5. MQTT com TLS (estado retido, carinho QoS 1 com sessão persistente, Last Will), NTP, **sono profundo** (Modo C) com consumo medido.
6. Mesmos requisitos obrigatórios do `CAPSTONE.md`.

## 1. Arquitetura (decide como trabalhar)

```
 firmware (cola de hardware)            simulator (cola do PC)
   I2C · toque · botão · PMU              mouse · teclado · janela SDL
   Wi-Fi · MQTT · NVS · sono              (broker falso opcional)
            \                              /
             ───────────  app  ───────────      ← NOVO: máquina de estados, 100% pura (sem hardware)
             Event ─▶ estado ─▶ Action          gesto (toque/duplo/segurar/swipe), páginas, prioridades
               │                  │
        tamagotchi (núcleo)     ui (Scene, overlays, páginas)
        message (serde)         pack/sprites/composição
```

Regra de ouro: **tudo que dá para testar no PC fica em `app`/`ui`/`tamagotchi`**. O `firmware` só traduz
hardware em `Event` e `Action` em hardware. Assim 80% do trabalho roda no simulador antes de gravar no relógio.

Contrato (esboço, a refinar na fase 3):
- `Event`: `Tap{x,y}`, `Press`/`Release{x,y}` (cru, o `app` reconhece o gesto), `Button(short|long)`, `Tick(now)`,
  `PeerState(StateMessage)`, `PetReceived(PetMessage)`, `ScreenTimeout`, `Wake(reason)`.
- `Action`: `Redraw`, `Vibrate(effect)`, `SendPet(PetMessage)`, `PublishState`, `SaveState`, `Sleep(deep|screen_off)`, `SetBacklight(level)`.

## 2. Fases (cada uma termina com algo que você vê ou mede)

### Fase A — Arte que falta (PC, ~4 h)
O que o plano pede e o artefato ainda não deu. Estende `art/export.py`.
- [ ] **Reações** por bicho: `cafuné` (olhos fechando de prazer + ♥), `abraço` (aninhado), `beijo`, `tonto`. Sprites de 9 fases, independentes de ⚡🔥💗. (~0,5 MB)
- [ ] **Ícones** ⚡ 🔥 💗 em 32×32 e 48×48 (RGBA) para HUD e para a segunda tela.
- [ ] **Fundo da segunda tela** (pode ser o mesmo estilo adesivo rosa, com renda preta) 240×240.
- [ ] Partículas ficam **no código** (corações subindo, Zzz, brilhos): não vira imagem.
- Pronto quando: `art/out/*_reactions.pack` e `icons.pack` carregam no simulador. ❓ Quais reações entram na v1.

### Fase B — Relógio vivo: a `Scene` no hardware (~4 h)
Objetivo: o quadro 62 animado no relógio, sem toque ainda.
- [ ] `sdkconfig.defaults`: **PSRAM** ligada (`CONFIG_SPIRAM=y`; modo quad/octal 🟡 conferir na wiki, errado = boot em loop) e `SPIRAM_USE_MALLOC` para os `Vec` grandes (115 KB) irem para lá.
- [ ] **Tabela de partições própria** (flash de 16 MB 🟡): nvs 24 KB · phy 4 KB · app `factory` ~3 MB · partição de dados `assets` ~9 MB. Cabe **um** bicho (8,1 MB raposa / 8,6 MB coelhinha), não os dois.
- [ ] Gravar o `.pack` na partição `assets` (`espflash write-bin <offset>`) e **mapear a flash na memória** (`esp_partition_mmap`) para virar `&[u8]`: o `Pack::parse` e o `Sprites::parse` funcionam **sem mudar**, e nada disso ocupa RAM. (Plano B: `include_bytes!`, mais simples, mas regravar 8 MB a cada build.)
- [ ] SPI mais rápido: 40 MHz, DMA, buffer maior que 512 B no `SpiInterface`. Medir tempo de `Scene::draw` (fundo cheio e só a região).
- [ ] **Qual bicho vai em qual relógio**: feature do Cargo `mostra-raposa` / `mostra-coelhinha` (escolhe o arquivo gravado e os tópicos).
- [ ] Compilar o firmware em **release** (o `[profile.dev]` está em `opt-level = "z"`: a descompressão fica lenta).
- Pronto quando: animação rodando no relógio, ≥ 2 fps constantes e troca de estado em < 300 ms. Anotar os números reais.
- Risco: descompressão lenta no Xtensa → plano B: sprites com RLE em vez de zlib, ou pré-descomprimir o próximo quadro.

### Fase C — Entradas: I2C, toque, botão, energia, vibração (Seção 5) (~8 h)
- [ ] **Scan de I2C nos dois barramentos**: principal SDA 10 / SCL 11; **toque separado** SDA 39 / SCL 40, INT 16. Fonte: `pins_arduino.h` do LilyGoLib. 🟡 esse arquivo cita BHI260 e PCF85063; a sua revisão pode ter BMA423 e PCF8563. O scan manda no que vale.
- [ ] **AXP2101** (energia): ler bateria (%) e carga; ligar os trilhos que o toque/haptic precisam 🟡; **limitar a corrente de carga a 125 mA** (aviso da LilyGO); ler a tecla física pelo IRQ (PMU_INT = GPIO 21).
- [ ] **Toque** (FocalTech, em 0x38 🟡): ler pontos a cada INT (GPIO 16). Traduzir para `Press/Release/Move{x,y}` com carimbo de tempo.
- [ ] **Haptic** (DRV2605L 🟡): tocar 2–3 efeitos (carinho recebido, beijo, aviso).
- [ ] Erros de hardware viram `Result` com tipo próprio (Rust da seção): nada de `unwrap` em driver.
- Pronto quando: logo no terminal aparecem toque (x,y), botão e % de bateria, e o relógio vibra por comando.
- Risco: toque sem resposta quase sempre é trilho do AXP2101 desligado. Checar isso antes de culpar o driver.

### Fase D — `app`: gestos, páginas, prioridades (PC primeiro) (~8 h)
Crate novo, **puro**, com testes. É o coração da interface.
- [ ] **Reconhecedor de gestos**: de `Press/Release` com tempo para `Tap`, `DoubleTap` (janela ~350 ms), `LongPress` (~600 ms), `Swipe(esq|dir)` (deslocamento mínimo). Testes com sequências de eventos e tempos.
- [ ] **Máquina de estados** da interface (`enum`), seguindo `DIAGRAMA-ESTADOS.md`:
  `AoVivo{ página: Bichinho | Eu, camada: Base | Interação(g) | Recebido(g) | Especial(e) }`.
- [ ] **Prioridades** (P1 recebido › P2 gesto meu › P3 especial › P4 base › P5 fundo) e a regra de status 💗 > 🔥 > ⚡ já usada na arte.
- [ ] **Limite de carinho**: 10/min (já no núcleo) e feedback quando estourar. ❓ o bicho dormindo (⚡1) acorda no carinho ou só reage dormindo?
- [ ] `simulator` passa a usar o `app`: **mouse = toque, teclas = botão físico**, setas = swipe, para testar tudo no PC.
- Pronto quando: dá para usar o bichinho inteiro no simulador, só com o mouse.

### Fase E — `ui`: overlays e a segunda tela (~8 h)
- [ ] **Camada de overlays** desenhada **dentro do buffer da região** (um `DrawTarget` sobre o `region_buf`), para as partículas não serem apagadas a cada fase: corações subindo (💗), "Zzz" (⚡1), brilho (🔥), balãozinho "…".
- [ ] FPS adaptativo: ~2,5 fps parado, ~15 fps só enquanto há overlay/interação (poupa bateria).
- [ ] **Página "eu"**: barras verticais de ⚡ e 🔥 que o dedo arrasta (pontos 0–100, com marcas dos 5 níveis), 💗 em barra só de leitura, ícones da fase A, bateria no canto.
- [ ] Arrastar chama `set_energy` / `set_fire` do núcleo e dispara `PublishState` (com *debounce* ~1 s, para não publicar a cada pixel).
- [ ] Transição de página: troca instantânea com `Scene::invalidate()`; deslize animado fica como extra.
- [ ] Prévia de "como meu bicho aparece lá": ❓ opcional (precisa de miniaturas 60×60 do **meu** bicho: 125 × ~4 KB).
- Pronto quando: no simulador, arrastar a barra muda o estado e o decaimento continua dali.

### Fase F — Persistência e tempo (liga com a Seção 7) (~4 h)
- [ ] **Salvar o estado em NVS**: reaproveitar `StateMessage` (já versionada, JSON) como formato do disco; gravar ao mudar (com *debounce*) e antes de dormir.
- [ ] **Fonte do tempo** (❓ aberto no `IDEIAS.md`): o `Instant` não conta o sono. Proposta: horário real (`SystemTime`, Unix) mantido pelo **RTC do relógio** (acertado pelo NTP); na volta do sono, `message::instant_of` reconstrói o `Instant`. Testar com "dormir 10 min e conferir o decaimento".
- [ ] Reinício limpo: sem NVS válido, cria o bichinho com 50/50/50.
- Pronto quando: religar o relógio mostra o estado esperado (decaído pelo tempo desligado).

### Fase G — Rede: Wi-Fi, NTP, MQTT com TLS (Seção 6) (~10 h)
- [x] Wi-Fi com credenciais **fora do git**: digitado no relógio (NVS) ou `config.toml` ignorado pelo git. Uma rede por vez (trocar é pela tela de ajustes).
- [ ] **NTP** (SNTP) → RTC. Sem rede, segue com o relógio atual.
- [ ] **MQTT/TLS** com `EspMqttClient`: pacote de certificados do ESP-IDF (`CONFIG_MBEDTLS_CERTIFICATE_BUNDLE`), usuário/senha por amuleto, `client_id` **fixo** (sessão persistente).
  - tópicos do `IDEIAS.md`: `…/<bicho>/estado` (retido), `…/carinho` (QoS 1), `…/online` (retido + **Last Will**).
  - ao conectar: assina, recebe o estado retido do outro e a fila de carinhos; publica o próprio.
- [ ] Arquitetura em Rust: **thread** do MQTT → **canal** (`mpsc`) → laço principal, que vira `Event::PeerState` / `PetReceived`. `Arc<Mutex<_>>` só onde precisar.
- [ ] Estado do **outro** vira pontos com `instant_of` e continua decaindo localmente: o bicho do outro envelhece sem mensagens.
- [ ] Mensagem de versão desconhecida: **ignora e registra** (já tem teste), nunca derruba.
- [ ] **Carinho repetido** (QoS 1 = "pelo menos uma vez"): ❓ adicionar `id` único em `PetMessage` e lembrar os últimos N vistos (muda o núcleo e os testes).
- [ ] Fila local de carinhos sem rede, enviada ao reconectar.
- [ ] **Broker para teste**: o outro lado é um `mosquitto_pub/sub` no PC (o `CAPSTONE.md` permite). Broker na nuvem (plano grátis) 🟡 ou um Mosquitto seu.
- Pronto quando: `mosquitto_pub` muda o 💗 do outro e o bicho no relógio muda de rosto em segundos; um toque no relógio aparece no `mosquitto_sub`.

### Fase H — Sono profundo e Modo C (Seção 7) (~8 h)
- [ ] Ciclo (do `IDEIAS.md`): **dormindo** → timer (10/20/30 min) → **sincroniza** (Wi-Fi 1–3 s, publica, recebe, vibra se chegou carinho) → dorme. Botão/toque duplo → **ao vivo** até a tela apagar (~20–30 s sem toque).
- [ ] Antes de dormir: salvar estado, apagar a tela (comando de sleep do ST7789) e **segurar o backlight apagado** (`gpio_hold`), fechar MQTT com *disconnect* limpo (para o Last Will só disparar se cair de verdade; no sono publica "dormindo" retido).
- [ ] **Fontes de despertar**: timer; botão (PMU_INT, GPIO 21); toque duplo 🟡 (INT do toque, GPIO 16: acorda no 1º toque e confirma o 2º dentro de ~600 ms; se o chip de toque não ficar vivo no sono, fica só botão).
- [ ] Memória RTC: motivo do despertar, hora da última sincronização, contador de falhas de rede.
- [ ] **Medir consumo** (medidor USB/multímetro em série): tela acesa, sincronizando, dormindo. Calcular autonomia com 470 mAh. Anotar em `NOTES.md`.
- Pronto quando: um dia inteiro no bolso sem plugar, e a tabela com os 3 números medidos.
- Risco: o relógio plugado na USB não dorme igual (o USB mantém o chip acordado em alguns casos). Medir com bateria.

### Fase I — Integração e polimento (~6 h)
- [ ] **Carinho recebido** (P1): vibra + animação "recebi" (♥ caindo / gesto que atravessa a borda). Gesto enviado sai pela borda e chega pela do outro (mensagem leva o tipo).
- [ ] **Juntos** (ambos online e com tela acesa → bichinhos acenam) usando o tópico `online`.
- [ ] **"📶 cadê você?"** se faz muito tempo sem sincronizar (❓ quanto: 2× o intervalo de sono?).
- [ ] **Modo noite** pelo horário do RTC: brilho baixo (PWM do backlight com LEDC) e fundo escuro.
- [ ] Bateria baixa: ícone e parar de sincronizar abaixo de X %.
- [ ] Robustez: *watchdog*, `panic` → reinicia e volta ao último estado salvo; log útil no terminal.
- [ ] Revisar prioridades visuais com os dois relógios lado a lado.

### Fase J — Prova final (~4 h)
- [ ] Checklist do `CAPSTONE.md` ponto a ponto, com evidência (log, foto, medida).
- [ ] Demonstração de ponta a ponta com **dois relógios** (ou 1 + PC).
- [ ] Teste de campo: 24 h no bolso; olhar bateria e sincronizações perdidas.
- [ ] Atualizar `COURSE.md` (seções 4–8) e rodar `professor:done` em cada uma.

## 3. Ordem e corte (se o prazo apertar)

Caminho crítico: **B → C → D → E → F → G → H**. A fase A pode andar em paralelo com a B.
D e E rodam no PC, então avançam mesmo sem o relógio na mão.

| Marco | Fases | O que você já tem | Horas acumuladas |
|---|---|---|---|
| **M1 · Bichinho local** | A, B, C, D, E, F | animado, toque, segunda tela, decai e salva, sem rede | ~36 h |
| **M2 · Conectado** | + G | carinho e estado pela internet (Wi-Fi ligado direto) | ~46 h |
| **M3 · Amuleto** | + H, I, J | sono profundo, Modo C, polimento, prova final | ~64 h |

**Corte, do mais barato de perder ao mais caro:** prévia do meu bicho · transição deslizante · Juntos · modo noite · toque duplo como despertar ·
reações extras (fica só cafuné) · ... **Não cortar:** gestos, segunda tela, persistência, MQTT/TLS.
Se ficar só M1, já é um brinquedo bonito; M2 é o primeiro "amuleto"; M3 é o que o capstone pede.

## 4. Riscos

| Risco | Efeito | Mitigação |
|---|---|---|
| PSRAM com modo errado | não dá boot | copiar a configuração do wiki da LilyGO; testar sozinha antes de tudo |
| Revisão do relógio com chips diferentes (BHI260/PCF85063 vs BMA423/PCF8563) | drivers não respondem | scan de I2C na Fase C antes de escolher driver |
| Toque morto | sem entrada | verificar trilhos do AXP2101 primeiro |
| Descompressão lenta | animação engasga | release, `opt-level` das dependências, RLE ou pré-descompressão |
| 8 MB de arte regravados a cada build | iteração lenta | partição `assets` separada (grava uma vez) |
| TLS: certificado/hora errada | MQTT não conecta | NTP antes do TLS; ver hora do sistema nos logs |
| USB mascara o consumo de sono | número enganoso | medir na bateria |
| Toque duplo não acorda do sono | requisito parcial | acordar só por botão + timer; toque duplo só com a tela acesa |
| Segredos no git | vazamento de senha/broker | arquivo local no `.gitignore`; nunca em `README`/logs |

## 5. Decisões em aberto (❓), em ordem de urgência
1. ✅ **Quem escreve o quê: o Professor escreve tudo (2026-12-13).** Ficou registrado no `COURSE.md`. O `CAPSTONE.md` diz "inteiramente sozinho", e as seções 1–4 tiveram 5 exceções registradas no `COURSE.md`. Se este plano for implementado por mim, o `professor:capstone-review` vai avaliar com isso à vista. Proposta: eu faço arte, `app`, `ui` e as partes do PC; você escreve os drivers (Fase C) e a rede (G, H) e eu explico/reviso. ❓
2. ✅ Bicho dormindo (⚡1) **reage dormindo** ao carinho (decidido 2026-12-10): sorri, sobe um ♥, não acorda. Sem arte nova: usa o rosto de 💗 alto do próprio sprite de ⚡1 por alguns segundos + overlay.
3. 💗 baixo com 🔥 alto: o efeito de 🔥 aparece? (já renderizado como "não")
4. Broker: **na nuvem** ✅ (decidido). Qual: ❓ recomendação abaixo (HiveMQ Cloud Serverless). Fica configurável (host, porta 8883, usuário, senha), então trocar depois custa pouco.
5. Quais reações e gestos entram na v1 (cafuné, abraço, beijo, tonto).
6. ✅ Tempo de tela acesa é ajuste (10/25/60 s). Intervalo de sono: **não** é ajuste, constante do firmware (10, 20 ou 30 min), a decidir medindo o consumo na Fase H.
7. `id` em `PetMessage` para tirar duplicatas (mexe no núcleo e nos testes).

## 5b. Escolha do broker (pesquisa de 2026-12-10)
| | HiveMQ Cloud Serverless | EMQX Cloud Serverless |
|---|---|---|
| Grátis | 100 conexões, 10 GB/mês, TLS, usuário/senha com regras por tópico | 1 milhão de minutos de sessão, 1 GB/mês, 1000 conexões |
| Nosso uso | 2 relógios: sobra muito | 1 cliente conectado o mês inteiro ≈ 43 200 min: 2 relógios ≈ 86 400 de 1 000 000 |
| Ao estourar | não para por completo (10 GB) | **para** até o mês virar (gasto limite 0) |
| Ponto fraco | sem SLA; retenção de mensagens retidas grátis não confirmada (relato de comunidade: ~3 dias) | contador de uso atrasa ~1 h |

Recomendo **HiveMQ Cloud Serverless**: o grátis cobre folgado, não corta o serviço se passar do limite e é MQTT padrão (o código não muda se um dia você trocar).
**Confirmar ao criar a conta** (não achei nas fontes): (1) sessão persistente com fila QoS 1 enquanto o relógio dorme horas, (2) por quanto tempo uma mensagem retida sobrevive, (3) que o certificado do broker é de uma CA que o pacote do ESP-IDF já conhece.
Fontes: [HiveMQ Cloud — preços e limites](https://www.hivemq.com/pricing/fully-managed/), [FAQ HiveMQ Cloud](https://community.hivemq.com/t/frequently-asked-questions-hivemq-cloud/514), [EMQX Cloud — quotas](https://docs.emqx.com/en/cloud/latest/create/restriction.md), [EMQX Cloud — FAQ de deploy](https://docs.emqx.com/en/cloud/latest/faq/deploy.html).

## 6. Primeiro dia (para começar já)
✅ Os relógios chegaram (2026-12-10).
1. Relógio na mão? Gravar o `firmware` atual e confirmar a tela. Rodar o **scan de I2C** (Fase C, só isso).
2. Ligar a PSRAM e criar a partição `assets` (Fase B).
3. Gravar `fox_bg.pack` + `fox_sprites.pack` (ou o do bicho certo) e ver a `Scene` animada.
Se o relógio ainda não chegou: Fases A, D e E no PC.
