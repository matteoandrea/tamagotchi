# 🗺️ Diagrama de estados do amuleto

> Gerado em 2026-12-10 a partir de `IDEIAS.md` e do crate `tamagotchi/`.
> ✅ = já decidido/implementado · 🟡 = proposta minha, **ainda não decidida** (confirmar) · ❓ = em aberto no `IDEIAS.md`.
> Mermaid renderiza no GitHub, VS Code (extensão Markdown Preview Mermaid) e Obsidian.

---

## 1. Os três status (níveis) ✅

Pontos 0–100 no núcleo; nível 1–5 é só visual (faixas de 20). Começa em 50 → nível 3.

```mermaid
stateDiagram-v2
    direction LR
    [*] --> N3 : criado (50 pts)
    N5 : Nível 5 (80–100)
    N4 : Nível 4 (60–79)
    N3 : Nível 3 (40–59) normal
    N2 : Nível 2 (20–39)
    N1 : Nível 1 (0–19)
    N5 --> N4 : decai
    N4 --> N3 : decai
    N3 --> N2 : decai
    N2 --> N1 : decai
    N1 --> N1 : mínimo
    N1 --> N2 : sobe
    N2 --> N3 : sobe
    N3 --> N4 : sobe
    N4 --> N5 : sobe
```

| Status | Quem sobe | Como | 1 nível cai a cada |
|---|---|---|---|
| ⚡ energia | eu (página "eu") | `set_energy` | 8 h |
| 🔥 fogo | eu (página "eu") | `set_fire` | 2,5 h |
| 💗 amor | **só o outro** | `pet` (+2 pts, máx. 10/min) | 6 h |

Regras: `set` recomeça o decaimento do zero; `pet` (`add`) preserva a fração já decorrida.
O decaimento é calculado de `points_at(now)`, sem timer e sem rede.

---

## 2. Ciclo de vida do aparelho (Modo C) ✅ (desenho) · números a medir

```mermaid
stateDiagram-v2
    [*] --> Dormindo
    Dormindo --> Sincronizando : timer (10/20/30 min)
    Dormindo --> AoVivo : botão ou toque duplo
    Sincronizando --> Dormindo : estado trocado, tela continua apagada
    Sincronizando --> AoVivo : chegou carinho (vibra) 🟡
    AoVivo --> Dormindo : tela apaga (timeout)
    AoVivo --> AoVivo : toque, swipe, carinho em tempo real

    state Sincronizando {
        [*] --> WiFi
        WiFi --> NTP : de vez em quando
        WiFi --> Broker
        NTP --> Broker
        Broker --> Receber : estado retido do outro + fila de carinhos
        Receber --> Publicar : próprio estado
        Publicar --> [*]
    }
    note right of Dormindo
        Nada roda. O valor dos status é
        recalculado ao acordar com `now`.
    end note
    note right of AoVivo
        Tela acesa + conexão ao vivo.
        Os dois AoVivo ao mesmo tempo
        => momento "Juntos".
    end note
```

Sem Wi-Fi: Sincronizando falha → carinhos ficam na fila local → volta a Dormindo (tenta no próximo timer). 🟡

---

## 3. Interface (só existe em AoVivo)

✅ **Implementado (2026-12-13)** — gestos na página do bichinho: toque = cafuné · toque duplo = beijo · segurar (600 ms) = abraço ·
arrastar p/ esquerda = página "Eu" · tecla curta = liga/desliga a tela · tela apaga em 25 s. Na página "Eu": arrastar ⚡/🔥 ajusta
(publica 0,9 s depois de parar); 💗 é só leitura (vibra "negado"). Carinho recebido: acende a tela, volta ao bichinho, vibra, mostra o aviso.

```mermaid
stateDiagram-v2
    [*] --> PaginaBichinho
    PaginaBichinho --> PaginaEu : swipe →
    PaginaEu --> PaginaBichinho : swipe ←

    state PaginaBichinho {
        [*] --> Base
        Base --> Interacao : toque / segurar / toque duplo / chacoalhar
        Interacao --> Base : fim da animação
        Base --> Recebido : carinho chegou (vibra)
        Recebido --> Base : fim da animação
        Base --> Especial : condição especial
        Especial --> Base : condição some
    }
    note right of PaginaEu
        ⚡ 🔥 barras (deslizar ajusta)
        💗 só leitura
        prévia de como o meu bicho aparece lá
    end note
```

---

## 4. Comportamento visual do bichinho: camadas e prioridades

O bicho mostrado é **o do outro**, desenhado com o estado **dele**. Quatro camadas independentes (evita 5×5×5 animações):

| Camada | Controlada por | Níveis 1 → 5 |
|---|---|---|
| Corpo / pose | ⚡ | dormindo → bocejando → idle → saltitante → zoomies |
| Rosto | 💗 | choroso → suspirando → neutro → sorrindo → olhos de coração |
| Efeitos | 🔥 | nada (1–3) → olhar+chamas (4) → holofote+beijo (5) |
| Fundo | 🔥 💗 ⚡ + hora | ambiente da raposa / café-livraria da coelhinha; modo noite |

### Prioridade quando duas coisas querem a tela 🟡

Do mais forte (interrompe os de baixo) ao mais fraco:

```
 P1  Carinho RECEBIDO ........ vibra + "recebi!"            (evento vindo da rede)
 P2  Interação LOCAL ......... cafuné, abraço, beijo, tonto (gesto meu no bicho)
 P3  Momento ESPECIAL ........ Juntos (💗5 nos dois), 📶 "cadê você?", aniversário
 P4  Estado BASE ............. corpo(⚡) + rosto(💗) + efeitos(🔥) juntos
 P5  Fundo ................... ambiente por nível + dia/noite
```

- P1–P3 são **temporárias**: tocam, terminam, e volta o estado base.
- Enquanto P1/P2 tocam, o resto fica congelado (não acumula fila de animações; carinhos extras só somam pontos). 🟡
- Dentro do P4, **as camadas se somam** ✅ (decidido em 2026-12-10): cada status manda na sua camada e o resultado é a combinação.
  - ⚡ → pose do corpo · 🔥 → efeitos por cima · 💗 → rosto e clima.
  - Exemplos: ⚡1 + 🔥4–5 = **dormindo, mas "meio quente"** (corado, ondas de calor, chaminhas, luz vinho). ⚡1 + 💗5 = dormindo sorrindo, com corações em volta. ⚡1 + 🔥5 + 💗5 = dormindo, corado, sorrindo, corações e calor.
  - **Prioridade entre status** ✅: **💗 > 🔥 > ⚡**, usada só quando duas camadas disputam a mesma coisa na tela (ex.: o rosto, o brilho do fundo, o que fica por cima).
  - ✅ **⚡1 = o bicho fica paradinho dormindo** (olhos fechados, corpo sem se mexer; no máximo respiração lenta e "Zzz"). Nada de olhos de coração, olhar de pálpebra baixa, piscadinha, beijo ou rebolado.
  - O 🔥 e o 💗 só entram com o que **não mexe o corpo nem abre os olhos**: bochecha corada, ondas de calor, chaminhas, luz vinho/rosa (🔥) e sorriso, corações flutuando em volta (💗).
  - Tudo o mais é bloqueado enquanto ⚡1.
  - ✅ **Carinho com ⚡1 (decidido em 2026-12-10): ele reage dormindo.** Não acorda e não muda de pose: troca por alguns segundos para o rosto sorrindo de 💗 alto (sprite que já existe) e sobe um ♥ (overlay). O gesto continua contando como carinho (+2 no 💗) e vibra no outro lado.
  - 💗 1 (rosto triste) com 🔥 4–5: os efeitos aparecem ou ficam escondidos? ❓
- Modo noite 🟡: só afeta o fundo e o brilho; não muda o estado nem os pontos.

### Prioridade das ações do sistema 🟡

```
 1. Usuário (botão/toque) .... acorda e vira AoVivo na hora, cancela dormir
 2. Carinho local ............ aparece já (otimista), vai pra fila de envio
 3. Receber carinho .......... soma no 💗 do dono, depois republica o estado
 4. Sincronizar por timer .... só quando não está AoVivo; volta a dormir em segundos
```

---

## 5. O que ainda está em aberto ❓

1. Com 💗 baixo (1–2) e 🔥 4–5: os efeitos de 🔥 aparecem com rosto triste, ou ficam escondidos?
1b. ~~Dormindo com 💗5: olhos?~~ ✅ resolvido: olhos fechados, paradinho.
1c. ~~Dormindo, acorda com carinho?~~ ✅ resolvido: reage dormindo (sorri, sobe um ♥), sem acordar.
2. Qual variante (A, B, C…) de cada nível vale (próximo passo do `IDEIAS.md`).
3. Coelhinha: ambiente versão 1 ou 3 (ou alternar).
4. Carinho repetido com QoS 1 (id único por mensagem) — seção 6.
5. Fonte do tempo em sono profundo (RTC vs rede) — seção 7.
