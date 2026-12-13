# 🏗️ Projeto final: Amuleto mínimo de ponta a ponta
**Estudo**: Amuleto Tamagotchi em Rust · **Nível**: Intermediário
**Tempo estimado**: 2–3 dias

---

## 📋 Descrição
Um amuleto funcionando de verdade: mostra o bichinho do outro na tela, reage ao estado que chega pela internet, deixa você fazer carinho e economiza bateria dormindo entre as sincronizações. É a prova de que você domina o caminho completo, do estado do bichinho até o pacote no broker.

---

## 🎯 O que você está provando
- Estado com decaimento calculado localmente, em Rust testável
- Mensagens versionadas entre dispositivos (`serde`)
- Desenho e entrada de toque/botão no hardware
- MQTT com TLS: estado retido, fila de carinho (QoS 1) e Last Will
- Sono profundo com estado preservado e o ciclo do Modo C

---

## 🗂️ Escopo

### O que construir
Firmware para o T-Watch S3 que, por conta própria:
- guarda ⚡🔥💗 com decaimento por "valor + horário" e mostra o bichinho do outro conforme o estado dele;
- publica o próprio estado e recebe o do outro por MQTT com TLS;
- envia carinho com toque e mostra o carinho recebido (vibra + animação);
- dorme entre os despertares e acorda por timer, botão e toque duplo.

O outro lado pode ser um segundo amuleto, ou um cliente MQTT no PC fazendo o papel dele.

### Requisitos obrigatórios
- [ ] O estado decai sem rede e o cálculo tem testes automatizados
- [ ] As mensagens têm número de versão e rejeitam versão desconhecida sem travar
- [ ] O bichinho do outro muda de aparência conforme ⚡🔥💗 recebidos
- [ ] Um toque envia carinho e o outro lado o recebe, mesmo se estava dormindo (QoS 1 + sessão persistente)
- [ ] A conexão ao broker usa TLS e credenciais próprias do amuleto
- [ ] O amuleto aparece como online/dormindo (Last Will quando cai)
- [ ] O ciclo de sono funciona e você mediu o consumo de pelo menos um modo

### Desafios extras (opcionais)
- [ ] As duas páginas (bichinho e "eu") com swipe
- [ ] Gesto que atravessa (por exemplo o beijo → marca de batom)
- [ ] Modo de configuração do Wi-Fi pelo celular

---

## ⚠️ Regras
- Construa **inteiramente sozinho** — nenhuma IA escreve código ou configuração para você
- Documentação, RFCs, man pages e fóruns estão liberados
- `professor:discuss` só para conceitos
- Sem dicas e sem `professor:stuck` durante o projeto final

---

## ✅ Pronto quando
- [ ] Todos os requisitos obrigatórios funcionam
- [ ] Você consegue demonstrar de ponta a ponta
- [ ] Você consegue explicar cada parte se perguntado

Quando terminar → `professor:capstone-review`
