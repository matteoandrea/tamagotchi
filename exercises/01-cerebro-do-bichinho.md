# Exercício 1 — O cérebro do bichinho

O código vive no crate **`tamagotchi/`** (na raiz do projeto), sem dependências externas. Este arquivo é o enunciado e o registro do que foi decidido.

> **Nota (2026-11-28):** por pedido do aluno, os testes e a implementação desta seção foram escritos pelo Professor, em exceção à regra de não resolver exercícios. O que sobra para o aluno está em "O que falta para fechar a seção", no fim deste arquivo.

## O que o bichinho guarda
Três status, com os símbolos ⚡ (energia), 🔥 (fogo) e 💗 (carinho):

- Cada um vale de **0 a 100 pontos**. Só pontos: **não existe "nível" na lógica**. O nível 1–5 que aparece na tela é um detalhe visual, calculado a partir dos pontos (faixas de 20), e fica fora deste crate por enquanto.
- Quando o bichinho nasce, os três valem **50 pontos**.

## Decaimento
Cada status perde **20 pontos** a cada período, sem passar de 0, de forma linear e em pontos inteiros:

| Status | Perde 20 pontos a cada | Ou seja, 1 ponto a cada |
|---|---|---|
| 💗 | 6 h | 1 080 s (18 min) |
| ⚡ | 8 h | 1 440 s (24 min) |
| 🔥 | 2,5 h | 450 s (7,5 min) |

Não existe timer rodando. Cada status guarda **os pontos e o instante em que valiam** (`points` e `latest_update`), e o valor "de agora" é calculado a partir do tempo decorrido (`points_at(now)`).

## Quem muda o quê
- ⚡, 🔥 e 💗 podem ser **ajustados** (`set_energy`, `set_fire`, `set_love`). Ajustar leva o valor ao número pedido (no máximo 100) e **recomeça o decaimento** daquele status.
- 💗 também sobe com **carinho** (`pet`): +2 pontos em cima do valor já decaído, sem zerar o decaimento. O carinho **não pode** perder a fração de ponto que ainda não completou.
- Há um **limite de carinhos por minuto** (`PET_LIMIT_PER_MINUTE`, hoje 10); acima dele o carinho é recusado e não soma nada.

## Decisão de design: o tempo entra por parâmetro
Todas as operações recebem `now: Instant`; o `Tamagotchi` nunca lê o relógio. Motivos: testes sem `sleep`, um único instante por operação, funções previsíveis, e a fonte do tempo (RTC, rede) fica para o firmware, que no ESP32 em sono profundo não pode usar `Instant` puro. Alternativas consideradas e descartadas: relógio injetado (`trait Clock`), mock global de `Instant` e esperar de verdade. Uma camada fina na borda do programa vai ler o relógio e chamar o `Tamagotchi` (será criada na seção 3).

## Estrutura entregue
```
tamagotchi/
├── src/
│   ├── lib.rs          reexporta a API pública
│   ├── status.rs       Status: points, latest_update, points_at, set, add
│   └── tamagotchi.rs   Tamagotchi: new, set_*, pet, PET_LIMIT_PER_MINUTE
└── tests/
    ├── common/mod.rs   constantes de tempo (com a tabela acima) e `at`
    ├── creation.rs     nascimento e ajuste de pontos
    ├── decay.rs        decaimento, piso, leitura sem efeito, relógio voltando
    └── petting.rs      carinho, teto, limite por minuto, fração de decaimento
```
Rode com `cargo test` dentro de `tamagotchi/`. Hoje são 31 testes passando.

## O que falta para fechar a seção
1. **Escreva pelo menos 3 testes seus**, de casos que não estão cobertos. Ideias: `set_*` com valor acima de 100 em vez de só `set_energy`; carinho depois de o 💗 chegar a 0; carinhos nos limites exatos da janela de 60 s; o que acontece com `pet` se o relógio voltar.
2. **Responda, em comentários no código ou no `professor:done`:**
   - Por que `points_at` usa `&self` e `set`/`add` usam `&mut self`?
   - O que o `add` faz de diferente do `set`, e que erro aparecia quando o carinho usava `set`?
   - Por que o tempo entra por parâmetro e não é lido por dentro?
   - O que acontece com o decaimento se o relógio voltar para trás, e onde no código isso é tratado?
3. Quando terminar → `professor:review` e depois `professor:done`.

## Não precisa (ainda)
Rede, tela, serialização, threads, nem a escolha da fonte do tempo no firmware.
