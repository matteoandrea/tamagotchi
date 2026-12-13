# 🧠 Revisão espaçada: Amuleto Tamagotchi em Rust

Intervalos: 1d → 2d → 4d → 8d → 16d → 30d · Status: novo → aprendendo → revisando → dominado

---

## Seção 1: O cérebro do bichinho

### Card 1.1 — Conceitual
**Pergunta**: O que `&self` promete a quem chama um método, e o que `&mut self` exige? Por que `points_at` é `&self` e `pet` é `&mut self`?
**Resposta**: `&self` promete que o objeto não muda e permite várias leituras ao mesmo tempo; `&mut self` exige acesso exclusivo (nenhuma outra referência) porque o método altera o estado. `points_at` só calcula o valor de agora; `pet` altera pontos e `latest_update`.
**Intervalo**: 1d · **Última revisão**: — · **Próxima revisão**: 2026-12-01 · **Status**: novo

### Card 1.2 — Aplicação
**Pergunta**: O 💗 perde 1 ponto a cada 18 min e alguém faz carinho (+2) a cada 10 min. Se o carinho zerasse o relógio (`latest_update = now`), o que aconteceria? O que o `add` faz de diferente?
**Resposta**: Com o relógio zerado a cada carinho, nunca se completam 18 min, então o decaimento nunca é descontado e o 💗 só sobe. O `add` desconta os pontos inteiros já perdidos e avança `latest_update` só pelo tempo desses pontos, preservando a fração que ainda não completou.
**Intervalo**: 1d · **Última revisão**: — · **Próxima revisão**: 2026-12-01 · **Status**: novo

### Card 1.3 — Por quê / trade-off
**Pergunta**: Por que o bichinho guarda "valor + instante" e recebe `now` por parâmetro em vez de ter um timer ou chamar `Instant::now()`?
**Resposta**: Durante o sono profundo nada roda, então o valor atual é calculado ao acordar a partir do tempo decorrido; o `now` externo também permite que os testes "avancem 6 horas" instantaneamente e que o firmware passe o horário real. O custo: quem chama precisa fornecer o tempo.
**Intervalo**: 1d · **Última revisão**: — · **Próxima revisão**: 2026-12-01 · **Status**: novo
