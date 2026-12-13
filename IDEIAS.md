# 🐰🦊 Amuleto Tamagotchi — ideias e decisões

> Rascunho de design. ✅ = decidido, ❓ = ainda em aberto.

## Conceito

Dois amuletos (LilyGO T-Watch S3), um casal:

- **Coelhinha** = eu. **Raposa** = minha namorada.
- O meu amuleto **mostra a raposa** (o estado dela). O dela **mostra a coelhinha** (o meu estado).
- Cada um controla os próprios status; o outro vê esses status como o humor do bichinho.
- ✅ Formato: **chaveiro/colar** — o relógio sai da pulseira e vai para um case (ex.: impresso em 3D) com argola.

## Hardware (T-Watch S3) — o que importa para o design

| Peça | Uso no projeto |
|---|---|
| ESP32-S3 (Wi-Fi + BLE) | Cérebro + comunicação via internet |
| Tela 1.54" 240×240 touch | Uma tela física → as "duas telas" são **páginas** (swipe) |
| Motor de vibração (haptic) | Avisar quando o outro te faz carinho |
| Acelerômetro BMA423 | Gestos (chacoalhar, pegar na mão). No chaveiro, cuidado: ele balança o tempo todo no bolso |
| RTC | Horário para decaimento e modo noite |
| LoRa SX1262 | Só alcance de poucos km — **não serve** para longa distância |
| Alto-falante + microfone | Sons fofos (opcional) |
| Bateria 470 mAh | Wi-Fi gasta muito → ver seção "Bateria vs. tempo real" |

## Comunicação (proposta, a validar)

Os dois estarão longe, então é **pela internet**, via um "carteiro" no meio (broker MQTT):

```
Amuleto 🐰 ──Wi-Fi──▶ broker MQTT (nuvem) ◀──Wi-Fi── Amuleto 🦊
```

- **MQTT**: protocolo leve de mensagens. Cada aparelho *publica* em "tópicos" e *assina* os tópicos do outro. O broker guarda e entrega.
- **Broker**: serviço na nuvem com plano gratuito (ex.: HiveMQ Cloud, EMQX) ou um Mosquitto num Raspberry Pi / servidor de vocês. Sempre com TLS + usuário/senha por amuleto.

### Tópicos

| Tópico | Quem publica | Conteúdo | Tipo |
|---|---|---|---|
| `amuleto/<par>/raposa/estado` | raposa | ⚡ 🔥 💗 + horário | **retido** (o broker guarda o último) |
| `amuleto/<par>/coelha/estado` | coelha | idem | retido |
| `amuleto/<par>/raposa/carinho` | **coelha** | "+N carinhos", tipo do gesto, horário | **fila** (QoS 1, sessão persistente: espera a raposa acordar) |
| `amuleto/<par>/coelha/carinho` | **raposa** | idem | fila |
| `amuleto/<par>/<bicho>/online` | cada um | "olhando agora" / "dormindo" | retido + "testamento" (Last Will) se cair |

### Regras
- **Cada amuleto é dono do próprio estado.** O 💗 da raposa vive no amuleto da raposa; a coelha só manda *eventos* de carinho, e a raposa soma e republica.
- **Decaimento sem rede:** o estado vai como "valor + horário". Quem recebe calcula sozinho quanto já caiu → não precisa mandar mensagem a cada minuto.
- **Resposta imediata local:** quando faço carinho, meu amuleto já mostra o 💗 dela subindo (otimista); a confirmação chega quando ela sincronizar.
- **Formato:** binário compacto (serde + postcard) ou JSON pequeno. Incluir número de versão.

### Ciclo do modo C
1. Dorme (sono profundo). Acorda pelo timer (10/20/30 min), botão ou toque duplo.
2. Liga Wi-Fi (~1–3 s), acerta o relógio (NTP) de vez em quando.
3. Conecta no broker → recebe o estado retido do outro + carinhos que estavam na fila.
4. Publica o próprio estado. Se chegou carinho: vibra + animação.
5. Acordou pelo timer → volta a dormir em segundos. Acordou por você → tela acesa e conexão ao vivo até a tela apagar.
6. Os dois com a tela acesa ao mesmo tempo → aparecem "online" → momento especial (os bichinhos acenam).

### Wi-Fi
- Começo: rede(s) gravadas no firmware (casa + hotspot do celular).
- ✅ Feito (2026-12-13), **sem modo celular**: a rede se escolhe e a senha se digita **no próprio relógio** (Ajustes → Wi-Fi: busca de redes + teclado na tela). A rede digitada fica na flash (NVS) e vale mais que a do `config.toml`. O broker (host/usuário/senha longos) continua só no `config.toml`.
- Sem Wi-Fi: continua funcionando sozinho (decaimento, interações ficam na fila local e saem quando conectar).

## Bateria vs. tempo real ✅ Modo C (híbrido) — detalhes a medir

Números são **estimativas** — medir no aparelho antes de decidir.

| Modo | Como funciona | Bateria (470 mAh) | Atraso do carinho |
|---|---|---|---|
| A. Sempre conectado | Wi-Fi ligado em modo economia, tela apagada | ~horas a 1 dia | Instantâneo |
| B. Acorda periodicamente | Dorme; a cada N min liga Wi-Fi, troca estado, dorme | ~vários dias | Até N min |
| C. Híbrido (candidato) | Igual ao B, mas quando você **pega o amuleto** (botão / toque) ele conecta e fica ao vivo enquanto a tela estiver acesa | ~dias | Instantâneo se os dois estão olhando; senão até N min |

- No C, o carinho que você manda sai na hora para o servidor (fica guardado lá); o outro recebe no próximo despertar dele.
- ✅ N **não** é ajuste na tela do relógio (decidido 2026-12-13): vira uma constante do firmware, escolhida medindo o consumo na Fase H (10, 20 ou 30 min).
- ✅ Acordam a tela: botão físico **e** toque duplo (movimento não, por causa do chaveiro no bolso).
- Possível tarefa de estudo: medir o consumo real de cada modo.

## Os status ✅

Sem nomes — só os símbolos: **⚡ 🔥 💗**

Escala 1–5. **3 = normal**, 4–5 = "além do normal", 1–2 = baixo.
Internamente 0–100 (decai suave), a tela mostra o nível 1–5.

| Símbolo | Quem sobe | Decai? |
|---|---|---|
| ⚡ | Eu (página 2) | ✅ Sim |
| 🔥 | Eu (página 2) | ✅ Sim |
| 💗 | **Só o outro**, interagindo com o bichinho | ✅ Sim |

- ✅ 💗 só sobe com interação: quando faço cafuné na raposa, o 💗 *dela* sobe e o amuleto dela vibra. Se ninguém cuida, o bicho fica tristinho.

### Ritmos ✅ (valores iniciais, ajustar testando)

- 💗: perde 1 nível a cada ~6 h, mínimo 1.
- ⚡: perde 1 nível a cada ~8 h, mínimo 1.
- 🔥: perde 1 nível a cada ~2–3 h, mínimo 1.
- Interação: cada toque = +2 pontos (de 100) → ~10 carinhos = 1 nível. Limite por minuto para não "farmar" com spam.
- ✅ O decaimento é calculado em quem? **Em cada amuleto**: ele guarda "pontos + horário da última mudança" e calcula o valor de agora a partir do tempo decorrido → não precisa de rede para decair. Implementado e testado no crate `tamagotchi/` (seção 1 do estudo).
- ✅ **Só pontos (0–100) na lógica.** O nível 1–5 é só visual, derivado dos pontos em faixas de 20, e vive fora do núcleo.
- ✅ **O tempo entra por parâmetro** (`now`) em todas as operações; o núcleo nunca lê o relógio. Quem lê o relógio é uma camada fina na borda do programa (a criar na seção 3). Alternativas descartadas: `trait Clock` injetado, mock global de `Instant`, esperar de verdade nos testes.
- ❓ No ESP32 em sono profundo, `Instant` não conta o tempo dormindo. A fonte do tempo no firmware (RTC, horário da rede, timestamp) será decidida na seção 7; como o tempo é parâmetro, a troca não mexe na lógica.
- ✅ Carinho soma 2 pontos **sem zerar o decaimento**: o relógio avança só pelo tempo dos pontos inteiros já descontados, para não perder a fração (`Status::add`). Ajustar um valor (`set`) recomeça o decaimento do zero.
- ✅ **Mensagens (seção 2, `src/message.rs`)**: JSON com `serde`, `version` em toda mensagem (lida antes do resto, para uma versão futura dar "versão desconhecida" e não "campo faltando"). Formato `postcard` continua em aberto (extra do exercício).
- ✅ **Horário nas mensagens = `SystemTime`** (zero compartilhado: Unix epoch, UTC). O `Instant` não viaja: conta a partir de um ponto interno do aparelho. **O núcleo continua com `Instant`** e a conversão mora na borda (`message::instant_of`: idade = agora − horário da mensagem; `Instant` = agora − idade). Alternativa descartada: trocar o `Instant` do núcleo por horário de calendário (reescreveria o núcleo e 31 testes).
- ✅ **Um horário por status** em `StateMessage`, já que cada status tem o próprio `latest_update`.
- ✅ **Mensagem do futuro** (relógio do outro adiantado): idade 0, aceita como "de agora". Recusar perderia o estado inteiro por erro de relógio.
- ✅ **Carinho = evento** (`PetMessage`: quantidade 1..=limite por minuto, `Gesture` enum, horário). Quem soma no 💗 é o dono do bichinho.
- ❓ **Carinho repetido (QoS 1 = "pelo menos uma vez")**: ideia é um identificador único por mensagem + o receptor lembrar os últimos vistos. Decidir na seção 6.
- ❓ `instant_of` devolve `None` se o `Instant` não puder voltar tanto no tempo. Não verificado no ESP32: conferir na seção 3.

## As duas páginas

1. **Página do bichinho** (padrão): o bicho do outro, animado conforme os status dele. ⚡ 🔥 💗 pequenos no canto. Tocar/esfregar = carinho.
2. **Página "eu"**: ⚡ e 🔥 como barras verticais, deslizar para ajustar; 💗 aparece só para ver (não dá para mexer). Mini prévia de como o *meu* bicho está aparecendo lá do outro lado.

Navegação: swipe horizontal. Botão físico acorda a tela.

## Animações 🎨

### Arte
- Pixel art 64×64 ampliada 3× (= 192 px, cabe em 240×240).
- Paleta pequena e pastel (ex.: 16 cores). Ferramenta: Aseprite (exporta sprite sheet).
- A coelhinha e a raposa usam o **mesmo esqueleto de poses** → desenha a pose uma vez, adapta para o outro bicho.

### Camadas (evita explosão de combinações)
Em vez de 5×5×5 = 125 animações, combinar camadas:

| Camada | Controlada por | Exemplos |
|---|---|---|
| Corpo / pose | ⚡ | dormindo → sentado → em pé → pulando |
| Rosto / expressão | 💗 | tristinho → neutro → sorrindo → olhos de coração |
| Efeitos por cima | 🔥 | nada → bochechas coradas → coraçõezinhos flutuando |
| Fundo | Horário (RTC) | dia / pôr do sol / noite com estrelas |

### Por status

**⚡**
1. Dormindo enrolado, "Zzz" subindo, respiração lenta
2. Sentado bocejando, olhos semicerrados, cabeça caindo
3. Idle: respira, pisca, mexe as orelhas / rabo balançando
4. Saltitante, pulinhos no lugar
5. Zoomies: corre em círculos pela tela 💨

**💗**
1. Encolhido, lagriminha, abraçando um travesseiro / foto do outro
2. Olhando para o lado, suspirando (balãozinho "…")
3. Neutro, tranquilo
4. Sorrindo, bochechinha rosada
5. Radiante, olhos de coração, corações explodindo em volta

**🔥** (sexy, mas ainda fofo)
1–3. Nada especial
4. Olhar de pálpebra baixa com cílio e sobrancelha arqueada, sorriso de canto, rebolado lento, rabo balançando devagar, chaminhas nos cantos, ondas de calor subindo da cabeça
5. Tudo do 4 + luz de holofote vinho/rosa, piscadinha, biquinho que solta um beijo 💋 voando na direção da tela, mais chamas e corações pulsando

### Interações (no bicho do outro)
- **Toque** → cafuné: olhos fechando de prazer, um ♥ sobe
- **Segurar** → abraço: o bicho se aninha
- **Toque duplo** → beijinho: bicho manda um beijo 💋
- **Chacoalhar** (acelerômetro) → bicho fica tonto (espirais nos olhos)
- **Receber carinho** → vibra + animação de "recebi!" (cartinha chegando / ♥ caindo do céu)

### Momentos especiais (ideias)
- Os dois com 💗 5 → animação "juntos": a raposa e a coelhinha lado a lado.
- Muito tempo sem sincronizar → bichinho com placa "📶 cadê você?".
- Data comemorativa (aniversário de namoro no RTC) → chapeuzinho de festa 🎉.
- Modo noite: pijama/touquinha, brilho baixo.

## Rust: ✅ `esp-idf` (std)

| | `esp-idf-*` (std) | `esp-hal` (no_std) |
|---|---|---|
| O que é | Rust por cima do framework oficial em C da Espressif (ESP-IDF + FreeRTOS) | Rust puro, direto no hardware |
| Biblioteca padrão | Tem `std`: threads, `String`, `Vec`, rede, tempo | Sem `std`; `alloc` opcional; async com Embassy |
| Wi-Fi / MQTT / TLS | Prontos e muito testados | Existem (`esp-radio`, crates de MQTT), mas montar MQTT com TLS dá mais trabalho |
| Sono / economia | Maduro, muita documentação | Possível, mais manual |
| Build | Mais lento, baixa e compila o ESP-IDF em C | Rápido, só Rust |
| Futuro | Mantido pela comunidade | Foco oficial da Espressif (versão 1.0 estável) |
| Aprendizado | Parece Rust "normal" | Ensina mais de embarcado de verdade |

Os drivers da tela (`mipidsi`) e os gráficos (`embedded-graphics`) funcionam nos dois.

## Perguntas em aberto ❓

1. Design dos bichinhos (10 opções): https://claude.ai/artifact/VfuzT6ftL28Mgf5foKcrZH — e quais animações de cada estado.
2. Estilo de arte: inclinação pelo **adesivo** (prévia dos 8 estilos: https://claude.ai/artifact/L91YXGcPBdcRtpKJW9TMKv).
3. Sprites desenhados à mão ou bichinho desenhado por código com formas?

## Compra ✅ (sugestão)

- 2 unidades. Variante **868 MHz** (K214 Silver / K215 Gun Color) — faixa de rádio LoRa da União Europeia. O LoRa não é usado no projeto, então a frequência só importa para ficar dentro da lei.
- Silver ou Gun Color é só a cor do corpo — dá para pegar uma de cada (uma para cada bichinho).
- O relógio não tem sistema/loja de apps: o nosso firmware Rust substitui o de fábrica e é o único programa rodando. Dá para regravar o firmware de fábrica da LilyGO quando quiser.
- Atenção: a corrente de carga da bateria é configurada no chip de energia (AXP2101); a LilyGO usa 125 mA e avisa para não aumentar.

## Referências visuais e ideia de "gesto que atravessa" 💡

Referências que gostamos (só inspiração de estilo; personagens próprios):
- Doodle de contorno preto grosso, branco + uma cor de destaque (rosa), poses exageradas.
- Tatuagens de casal que se completam (gato servindo vinho → outro recebe na taça; dragões soprando fogo um para o outro), preto + vermelho.
- Coelha branca fofa + bichinho-sombra preto de olhos vermelhos e rabo de diabinho, fundo vermelho.

**Mecânica nova:** cada gesto de carinho tem uma animação que **sai** pela borda da tela de quem manda e **chega** pela borda da tela de quem recebe (vinho servido → taça enche; fogo soprado → pétalas chegam; beijo → marca de batom). Encaixa direto no tópico `carinho` da comunicação: a mensagem leva o *tipo* de gesto.

Designs (20 opções, incluindo estes): https://claude.ai/artifact/VfuzT6ftL28Mgf5foKcrZH

## Direções de arte — rodada 2 (10 profissionais + 3 mantidos)

Página: https://claude.ai/artifact/VfuzT6ftL28Mgf5foKcrZH

- A Mascote vetorial · B Kawaii de papelaria · C Livro ilustrado · D Cartoon anos 30 · E Tatuagem old school
- F Monolinha com cor deslocada · G Anime chibi · H Anjinha e diabinho · I Cartas de tarô (O Sol / A Lua) · J Art toy de vinil
- Mantidos da rodada 1: 17 Doodle de tinta grossa · 02 Chibi · 04 Pelúcia

✅ **Direção escolhida: H revisado** (estilo adesivo; fundo rosa claro com corações e estrelinhas, renda preta em cima e embaixo)
- 🐰 Coelhinha: branca, brilho de coração nos olhos, gargantilha preta com coração, **laço vermelho** na orelha, **rabinho em pompom redondo e felpudo, branco, espiando atrás do corpo, com um balanço curtinho** (✅ decidido em 2026-11-28; a pluma comprida rosa e azul foi descartada por causa do formato).
- 🦊 Raposa: **laranja**, estética **vampira**: capa preta de forro vermelho com gola alta, olhos vermelhos de pálpebra baixa, duas presinhas, broche de rubi, morceguinho.
- Paleta: laranja, preto, branco, vermelho, rosa, azul (cores chapadas).

✅ Bancada de teste das animações (dois amuletos, todos os estados, interações, gestos entre telas, "Juntos"): https://claude.ai/artifact/EKuJwqxpvLjGQacnQgsToP
- Versão 2: rabo da coelhinha trocado pelo pompom (`PUFF`/`bunnyTail`, animação `.pom`). Conferir nas poses em que o boneco gira ou achata (dormir de lado, derreter, perseguir o rabo), porque o pompom fica fora do corpo.

❓ Próximo: escolher quais variantes (A, B, C…) de cada nível ficam.

## Ambientes (fundo de cada bichinho) — 2026-12-08

Página com as cenas aprovadas: https://claude.ai/artifact/PoCiSrEccWXKcc5E5r8AVC (esboços em vetor, tela 240×240; sliders de ⚡ 🔥 💗 de 1 a 5)

✅ **Raposa: "Clareira ao luar"**
- Pinheiros em camadas sob céu roxo→rosa, lua em fases, lápides e cogumelos.
- ⚡ fase da lua · 🔥 **lanternas no chão** que acendem uma a uma (5 no máximo, em arco ao redor dela; apagadas ficam visíveis, lilás) · 💗 **corações com asas de morcego** no céu (um por nível), corações caindo como pétalas e hera de coração nos troncos.
- 💗 alto deixa o clima mais sensual: rosas e pétalas (nível 2+), cortinas de veludo nos troncos e lua rosada (3+), coroa de rosas em forma de coração atrás dela (3+, mais cheia em 4–5).
- Descartadas: casais de morcegos, velas com chama fantasma, bosque de cogumelos, floresta de lanternas, cerejeiras.

✅ **Coelhinha: café-livraria dentro da floresta, estilo toca aconchegante** (madeira escura entalhada, luz âmbar, floresta vista pela janela, tapete persa; referência: nicho redondo de hobbit/dark academia)
- **Versão 1, "Nicho redondo entalhado":** portal redondo com janelas góticas e estante curva, **lareira de tijolos** ao lado (o fogo cresce com o 🔥: brasa → 3 chamas → fogueira).
- **Versão 3, "Biblioteca da árvore":** sala escura, janela gótica alta, lareira e árvore retorcida que vira estante com luzinhas.
- ⚡ chuva cinza → dourado e luminárias acesas · 🔥 lareira, janelas e vapor · 💗 hera de coração, folhas, e o clima romântico: velas e pétalas (nível 2+), almofada de coração e luz rosada (3+); só na versão 1: cortina de veludo (3+) e coração de neon (4+).
- Descartadas: arco-íris/groovy anos 70, casa na árvore, cabana, estufa, cogumelo-café, casa de bruxa.

❓ Falta escolher entre as versões 1 e 3 da coelhinha (ou alternar as duas) e, na hora de ir para o relógio, separar em camadas: fundo por nível, bichinho e efeitos (chamas, vapor, pétalas, morcegos). Ver "Camadas" acima.
